//! Comandos de segurança centralizados (Fase 4).
//!
//! Expõe operações de bloqueio, desbloqueio com re-autenticação, limpeza de
//! clipboard e status de segurança para o Security Center.

use serde::Serialize;
use sha2::{Digest, Sha256};
use tauri::{Emitter, State};
use tauri_plugin_clipboard_manager::ClipboardExt;
use zeroize::Zeroizing;

use crate::secret_manager::{ClipboardSecretRegistry, SecretManager, SessionEventType};
use crate::state::AppState;
use crate::vault;

/// Resultado do status de segurança.
#[derive(Debug, Clone, Serialize)]
pub struct SecurityStatus {
    pub auto_lock_minutes: u64,
    pub clipboard_clear_seconds: u64,
    pub clipboard_last_cleared_ms: Option<u64>,
    pub vaults_locked: usize,
    pub vaults_open: usize,
    pub core_dumps_disabled: bool,
    pub zeroize_on_lock: bool,
}

/// Evento recente de sessão (sem segredos).
#[derive(Debug, Clone, Serialize)]
pub struct SessionEventDto {
    pub vault_id: String,
    pub event: String,
    pub timestamp_ms: u64,
}

/// Bloqueia todos os cofres abertos, zeroizando material de chave e limpando
/// clipboard.
#[tauri::command]
pub async fn secret_lock_all(
    state: State<'_, AppState>,
    secret_mgr: State<'_, SecretManager>,
    clipboard_registry: State<'_, ClipboardSecretRegistry>,
    app: tauri::AppHandle,
) -> Result<(), String> {
    let vault_ids = state.list_open_vault_ids();
    for vid in &vault_ids {
        let _ = state.with_session_by_id(vid, |session| {
            SecretManager::cleanup_on_lock(session);
            secret_mgr.record_event(vid, SessionEventType::Locked);
            Ok::<(), String>(())
        });
        clipboard_registry.remove(vid);
    }
    clipboard_registry.clear_all();
    // Notifica o frontend de que todos os cofres foram bloqueados.
    let _ = app.emit("kpx:security:all-locked", ());
    Ok(())
}

/// Desbloqueia um cofre exigindo senha mestra (ou arquivo-chave) fornecida pelo
/// usuário. Nunca reutiliza material de chave que esteve em memória.
#[tauri::command]
pub async fn secret_unlock_vault(
    state: State<'_, AppState>,
    vault_id: String,
    password: String,
    keyfile_bytes: Option<Vec<u8>>,
) -> Result<(), String> {
    // Obter caminho da sessão + arquivo-chave lembrado (o material de chave é
    // zeroizado no bloqueio; só o caminho não sensível é preservado).
    let (path, remembered) = state
        .with_session_by_id_ref(&vault_id, |s| Ok((s.path.clone(), s.keyfile_path.clone())))
        .map_err(|e| format!("Sessão não encontrada: {}", e))?;

    // Material de chave do zero: bytes informados agora têm prioridade sobre
    // o arquivo-chave lembrado do cofre.
    let (keyfile, resolved) = match keyfile_bytes {
        Some(bytes) => (Some(Zeroizing::new(bytes)), remembered),
        None => match remembered {
            Some(path) => {
                let bytes = crate::state::read_keyfile(&path)?;
                (Some(Zeroizing::new(bytes)), Some(path))
            }
            None => (None, None),
        },
    };
    let material = crate::state::KeyMaterial {
        password: Zeroizing::new(password),
        keyfile,
    };
    // Validar o material (arquivo-chave, senha vazia, etc.).
    material.to_database_key()?;

    let db = vault::open_database_at(&path, &material)?;

    // Armazenar na sessão.
    state.with_session_by_id(&vault_id, |s| {
        s.set_key_material(material, resolved);
        s.db = Some(db);
        s.dirty = false;
        Ok::<(), String>(())
    })?;

    Ok(())
}

/// Limpa a área de transferência para um cofre específico.
/// Só limpa se o conteúdo atual ainda corresponder ao hash registrado
/// (evita apagar conteúdo que o usuário substituiu entre-temps).
#[tauri::command]
pub async fn secret_cleanup_clipboard(
    app: tauri::AppHandle,
    clipboard_registry: State<'_, ClipboardSecretRegistry>,
    vault_id: String,
) -> Result<(), String> {
    let expected = clipboard_registry.get(&vault_id);
    let Some(expected) = expected else {
        // Nenhum registro para este cofre: nada a limpar.
        return Ok(());
    };
    clipboard_registry.remove(&vault_id);
    if let Ok(current) = app.clipboard().read_text() {
        if fingerprint(&current) == expected {
            let _ = app.clipboard().clear();
        }
    }
    Ok(())
}

/// Retorna o status de segurança geral para o Security Center.
#[tauri::command]
pub async fn secret_security_status(state: State<'_, AppState>) -> Result<SecurityStatus, String> {
    let sessions = state
        .sessions
        .lock()
        .map_err(|_| "Erro de estado.".to_string())?;
    let locked = sessions.values().filter(|s| s.is_locked()).count();
    let open = sessions.values().filter(|s| !s.is_locked()).count();
    drop(sessions);

    Ok(SecurityStatus {
        auto_lock_minutes: 0, // preenchido pelo frontend via settings_get
        clipboard_clear_seconds: 0,
        clipboard_last_cleared_ms: None,
        vaults_locked: locked,
        vaults_open: open,
        core_dumps_disabled: true, // sempre tentado em lib.rs
        zeroize_on_lock: true,
    })
}

/// Retorna os últimos eventos de sessão (sem segredos).
#[tauri::command]
pub async fn secret_recent_events(
    secret_mgr: State<'_, SecretManager>,
    limit: Option<usize>,
) -> Result<Vec<SessionEventDto>, String> {
    let limit = limit.unwrap_or(50);
    let events = secret_mgr.recent_events(limit);
    Ok(events
        .into_iter()
        .map(|e| SessionEventDto {
            vault_id: e.vault_id,
            event: match e.event {
                SessionEventType::Unlocked => "unlocked".to_string(),
                SessionEventType::Locked => "locked".to_string(),
                SessionEventType::Closed => "closed".to_string(),
                SessionEventType::AutoLocked => "auto-locked".to_string(),
                SessionEventType::SecretAccessed => "secret-accessed".to_string(),
            },
            timestamp_ms: e.timestamp_ms,
        })
        .collect())
}

/// Status do bloqueio automático (se há cofre desbloqueado).
#[tauri::command]
pub async fn secret_auto_lock_status(state: State<'_, AppState>) -> Result<bool, String> {
    let sessions = state
        .sessions
        .lock()
        .map_err(|_| "Erro de estado.".to_string())?;
    let any_unlocked = sessions.values().any(|s| !s.is_locked());
    drop(sessions);
    Ok(any_unlocked)
}

/// Fingerprint SHA-256 de um texto (para comparação de clipboard sem reter texto claro).
fn fingerprint(text: &str) -> [u8; 32] {
    Sha256::digest(text.as_bytes()).into()
}

/// Comando para registrar que um segredo foi copiado (chamado pelo frontend após copy_secret).
/// Armazena apenas o hash para permitir limpeza condicional posterior.
#[tauri::command]
pub async fn secret_record_clipboard_copy(
    clipboard_registry: State<'_, ClipboardSecretRegistry>,
    vault_id: String,
    text: String,
) -> Result<(), String> {
    let hash = fingerprint(&text);
    clipboard_registry.record(&vault_id, hash);
    Ok(())
}

/// Delay padrão para limpeza de clipboard (15 segundos).
#[tauri::command]
pub async fn secret_clipboard_default_clear_secs() -> Result<u64, String> {
    Ok(15)
}
