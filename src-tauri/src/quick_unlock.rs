//! Desbloqueio rápido por PIN (opt-in, desligado por padrão).
//!
//! O material de chave da sessão (senha mestra + arquivo-chave) é cifrado
//! com XChaCha20-Poly1305 sob chave derivada do PIN via Argon2id e o blob
//! resultante é guardado no cofre de chaves do sistema operacional
//! (Secret Service/libsecret no Linux, via crate `keyring`). A senha mestra
//! em claro nunca é persistida. Revogar = apagar o item do keyring.
//!
//! Limite de tentativas falhas por sessão bloqueada: 5 — depois disso só a
//! senha mestra desbloqueia (e zera o contador).

use base64::{engine::general_purpose::STANDARD as BASE64, Engine};
use chacha20poly1305::{
    aead::{Aead, KeyInit},
    XChaCha20Poly1305, XNonce,
};
use serde::{Deserialize, Serialize};
use zeroize::Zeroizing;

use crate::dto::VaultInfo;
use crate::state::{load_settings, read_keyfile, store_settings, AppState};
use crate::vault::{self, fingerprint_bytes};

const SERVICE: &str = "com.keypassxd.app";
const MAX_FAILURES: u32 = 5;
const MIN_PIN_LEN: usize = 8;

fn validate_pin(pin: &str) -> Result<(), String> {
    if pin.chars().count() < MIN_PIN_LEN {
        return Err(format!(
            "Use um PIN de pelo menos {MIN_PIN_LEN} caracteres."
        ));
    }
    if pin.chars().all(|c| c.is_ascii_digit()) {
        return Err(
            "Não use só números: um PIN de 8 dígitos é quebrável por força bruta \
             se o item do keyring vazar. Misture letras ou símbolos."
                .to_string(),
        );
    }
    Ok(())
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct QuickBlob {
    v: u8,
    salt: String,
    nonce: String,
    ct: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct KeyPlain {
    password: String,
    keyfile_b64: Option<String>,
}

fn account_for(path: &str) -> String {
    fingerprint_bytes(path.as_bytes())
}

fn keyring_entry(path: &str) -> Result<keyring::Entry, String> {
    keyring::Entry::new(SERVICE, &account_for(path))
        .map_err(|_| "Não foi possível acessar o cofre de chaves do sistema.".to_string())
}

fn derive_key(pin: &str, salt: &[u8]) -> Result<Zeroizing<[u8; 32]>, String> {
    use argon2::{Algorithm, Argon2, Params, Version};
    // OWASP (2ª recomendação): m=19 MiB, t=2, p=1 — custo ~centenas de ms.
    let params = Params::new(19 * 1024, 2, 1, Some(32))
        .map_err(|_| "Parâmetros de KDF inválidos.".to_string())?;
    let ctx = Argon2::new(Algorithm::Argon2id, Version::V0x13, params);
    let mut out = Zeroizing::new([0u8; 32]);
    ctx.hash_password_into(pin.as_bytes(), salt, &mut *out)
        .map_err(|_| "Falha ao derivar a chave do PIN.".to_string())?;
    Ok(out)
}

fn decrypt_blob(pin: &str, blob: &QuickBlob) -> Result<KeyPlain, String> {
    let salt = BASE64.decode(&blob.salt).map_err(|_| {
        "PIN rápido corrompido. Configure novamente ou use a senha mestra.".to_string()
    })?;
    let nonce = BASE64.decode(&blob.nonce).map_err(|_| {
        "PIN rápido corrompido. Configure novamente ou use a senha mestra.".to_string()
    })?;
    let ct = BASE64.decode(&blob.ct).map_err(|_| {
        "PIN rápido corrompido. Configure novamente ou use a senha mestra.".to_string()
    })?;
    if blob.v != 1 || salt.len() != 16 || nonce.len() != 24 {
        return Err("PIN rápido em formato não suportado. Use a senha mestra.".to_string());
    }
    let mut key = derive_key(pin, &salt)?;
    let cipher = XChaCha20Poly1305::new_from_slice(&*key)
        .map_err(|_| "Falha ao derivar a chave do PIN.".to_string())?;
    key.fill(0);
    let plain_bytes = cipher
        .decrypt(XNonce::from_slice(&nonce), ct.as_slice())
        .map_err(|_| "PIN_UNLOCK_FAILED".to_string())?;
    let mut plain_bytes = Zeroizing::new(plain_bytes);
    let plain: KeyPlain = serde_json::from_slice(&plain_bytes).map_err(|_| {
        "PIN rápido corrompido. Configure novamente ou use a senha mestra.".to_string()
    })?;
    plain_bytes.fill(0);
    Ok(plain)
}

fn set_flag(app: &tauri::AppHandle, enabled: bool) {
    let mut settings = load_settings(app);
    settings.quick_unlock_enabled = enabled;
    let _ = store_settings(app, &settings);
}

#[tauri::command]
pub fn quick_unlock_status(state: tauri::State<'_, AppState>) -> bool {
    // Pega só o caminho sob o lock; o acesso ao keyring (pode ser lento ou
    // interativo) fica fora dele.
    let path = {
        let sessions = match state.sessions.lock() {
            Ok(g) => g,
            Err(_) => return false,
        };
        let active_id = match state.active_vault_id.lock() {
            Ok(g) => g,
            Err(_) => return false,
        };
        let id = match active_id.as_ref() {
            Some(i) => i,
            None => return false,
        };
        match sessions.get(id) {
            Some(session) => session.path.to_string_lossy().to_string(),
            None => return false,
        }
    };
    match keyring_entry(&path) {
        Ok(entry) => entry.get_password().is_ok(),
        Err(_) => false,
    }
}

#[tauri::command]
pub fn quick_unlock_set(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
    pin: String,
) -> Result<bool, String> {
    validate_pin(&pin)?;
    let (path_string, plain) = state.with_session(|session| {
        if session.is_locked() {
            return Err(
                "Desbloqueie com a senha mestra antes de configurar o PIN rápido.".to_string(),
            );
        }
        Ok((
            session.path.to_string_lossy().to_string(),
            KeyPlain {
                password: session.key.password.to_string(),
                keyfile_b64: session
                    .key
                    .keyfile
                    .as_ref()
                    .map(|bytes| BASE64.encode(&**bytes)),
            },
        ))
    })?;

    let mut salt = [0u8; 16];
    let mut nonce = [0u8; 24];
    getrandom::fill(&mut salt).map_err(|_| "Falha de entropia do sistema.".to_string())?;
    getrandom::fill(&mut nonce).map_err(|_| "Falha de entropia do sistema.".to_string())?;
    let mut key = derive_key(&pin, &salt)?;
    let cipher = XChaCha20Poly1305::new_from_slice(&*key)
        .map_err(|_| "Falha ao derivar a chave do PIN.".to_string())?;
    key.fill(0);
    let mut plain_bytes = Zeroizing::new(
        serde_json::to_vec(&plain)
            .map_err(|_| "Falha ao preparar o desbloqueio rápido.".to_string())?,
    );
    let ct = cipher
        .encrypt(XNonce::from_slice(&nonce), &plain_bytes[..])
        .map_err(|_| "Falha ao cifrar o desbloqueio rápido.".to_string())?;
    plain_bytes.fill(0);
    let blob = QuickBlob {
        v: 1,
        salt: BASE64.encode(salt),
        nonce: BASE64.encode(nonce),
        ct: BASE64.encode(ct),
    };
    let blob_json = serde_json::to_string(&blob)
        .map_err(|_| "Falha ao preparar o desbloqueio rápido.".to_string())?;
    keyring_entry(&path_string)?
        .set_password(&blob_json)
        .map_err(|_| {
            "Não foi possível salvar no cofre de chaves do sistema. \
         Verifique se o Secret Service (gnome-keyring/KWallet) está ativo."
                .to_string()
        })?;
    set_flag(&app, true);
    Ok(true)
}

/// Apaga o item do keyring para o cofre em `path` (best-effort, sem Tauri).
/// Usado ao trocar as credenciais: o blob antigo não serve mais.
pub fn delete_quick_unlock_entry(path: &str) -> bool {
    match keyring_entry(path) {
        Ok(entry) => entry.delete_credential().is_ok(),
        Err(_) => false,
    }
}

#[tauri::command]
pub fn quick_unlock_remove(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
) -> Result<bool, String> {
    let path_string =
        state.with_session(|session| Ok(session.path.to_string_lossy().to_string()))?;
    if let Ok(entry) = keyring_entry(&path_string) {
        let _ = entry.delete_credential();
    }
    set_flag(&app, false);
    Ok(false)
}

#[tauri::command]
pub fn quick_unlock_unlock(
    state: tauri::State<'_, AppState>,
    pin: String,
) -> Result<VaultInfo, String> {
    // Lê o blob fora do lock da sessão (keyring pode ser lento/interativo).
    let (path_string, blob_json) = {
        let sessions = state
            .sessions
            .lock()
            .map_err(|_| "Erro interno de estado.".to_string())?;
        let active_id = state
            .active_vault_id
            .lock()
            .map_err(|_| "Erro interno de estado.".to_string())?;
        let id = active_id
            .as_ref()
            .ok_or_else(|| "Nenhum cofre aberto.".to_string())?;
        let session = sessions
            .get(id)
            .ok_or_else(|| "Cofre ativo não encontrado.".to_string())?;
        if !session.is_locked() {
            return Ok(vault::vault_info_of(session));
        }
        if session.quick_failures >= MAX_FAILURES {
            return Err("Desbloqueio rápido bloqueado após várias tentativas. \
                 Desbloqueie com a senha mestra."
                .to_string());
        }
        let path = session.path.to_string_lossy().to_string();
        let blob = keyring_entry(&path)?
            .get_password()
            .map_err(|_| "Desbloqueio rápido não configurado para este cofre.".to_string())?;
        (path, blob)
    };
    let _ = path_string;
    let blob: QuickBlob = serde_json::from_str(&blob_json).map_err(|_| {
        "PIN rápido corrompido. Configure novamente ou use a senha mestra.".to_string()
    })?;

    state.with_session(|session| {
        if session.quick_failures >= MAX_FAILURES {
            return Err("Desbloqueio rápido bloqueado após várias tentativas. \
                 Desbloqueie com a senha mestra."
                .to_string());
        }
        let plain = match decrypt_blob(&pin, &blob) {
            Ok(p) => p,
            Err(e) if e == "PIN_UNLOCK_FAILED" => {
                session.quick_failures += 1;
                let left = MAX_FAILURES.saturating_sub(session.quick_failures);
                return Err(format!(
                    "PIN incorreto. {left} tentativas restantes antes de exigir a senha mestra."
                ));
            }
            Err(e) => return Err(e),
        };
        let keyfile_bytes = match &plain.keyfile_b64 {
            Some(b64) => Some(
                BASE64
                    .decode(b64)
                    .map_err(|_| "PIN rápido corrompido. Use a senha mestra.".to_string())?,
            ),
            // Blob sem arquivo-chave: usa o caminho lembrado do cofre (o
            // material da sessão é zeroizado no bloqueio, só o caminho fica).
            None => match &session.keyfile_path {
                Some(path) => Some(read_keyfile(path).map_err(|_| {
                    format!(
                        "Não foi possível ler o arquivo-chave de \"{}\". \
                         Use a senha mestra e selecione o arquivo.",
                        path.display()
                    )
                })?),
                None => None,
            },
        };
        let material = vault::build_key_material(&plain.password, keyfile_bytes)?;
        let db = vault::open_database_at(&session.path, &material)?;
        let remembered = session.keyfile_path.clone();
        session.set_key_material(material, remembered);
        session.db = Some(db);
        session.file_fingerprint = vault::file_fingerprint(&session.path);
        session.dirty = false;
        session.quick_failures = 0;
        Ok(vault::vault_info_of(session))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pin_rules() {
        assert!(validate_pin("abc").is_err());
        assert!(
            validate_pin("12345678").is_err(),
            "só números é fraco demais"
        );
        assert!(validate_pin("371947-alfa").is_ok());
        assert!(validate_pin("uleåbæ-998").is_ok());
    }

    #[test]
    fn blob_roundtrip_and_wrong_pin() {
        // Monta um blob como quick_unlock_set faria e confere a leitura.
        let mut salt = [3u8; 16];
        let mut nonce = [9u8; 24];
        getrandom::fill(&mut salt).expect("entropia");
        getrandom::fill(&mut nonce).expect("entropia");
        let plain = KeyPlain {
            password: "correta-123".to_string(),
            keyfile_b64: None,
        };
        let mut key = derive_key("371947-alfa", &salt).expect("derivar");
        let cipher = XChaCha20Poly1305::new_from_slice(&*key).expect("cipher");
        key.fill(0);
        let ct = cipher
            .encrypt(
                XNonce::from_slice(&nonce),
                serde_json::to_vec(&plain).expect("json").as_slice(),
            )
            .expect("cifrar");
        let blob = QuickBlob {
            v: 1,
            salt: BASE64.encode(salt),
            nonce: BASE64.encode(nonce),
            ct: BASE64.encode(ct),
        };
        let decoded = decrypt_blob("371947-alfa", &blob).expect("decifrar com PIN certo");
        assert_eq!(decoded.password, "correta-123");
        assert_eq!(
            decrypt_blob("pin-errado-9", &blob).expect_err("PIN errado"),
            "PIN_UNLOCK_FAILED"
        );
    }
}
