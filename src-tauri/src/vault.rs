//! Cofres KDBX: criação, abertura, bloqueio, gravação atômica e troca de
//! credenciais. Toda a criptografia é feita pela crate `keepass`
//! (Argon2d/Argon2id/AES-KDF, AES-256/ChaCha20/Twofish, ChaCha20/Salsa20
//! interno) — nenhum algoritmo criptográfico é implementado aqui.

use std::fs::{File, OpenOptions};
use std::io::{Cursor, Write};
use std::path::{Path, PathBuf};

use chrono::NaiveDateTime;
use keepass::config::{
    CompressionConfig, DatabaseConfig, DatabaseVersion, KdfConfig, OuterCipherConfig,
};
use keepass::db::DatabaseOpenError;
use keepass::{Database, CURRENT_TARGET_DATABASE_VERSION};
use sha2::{Digest, Sha256};
use tauri::Manager;
use zeroize::Zeroizing;

use crate::dto::VaultInfo;
use crate::generator::evaluate_strength;
use crate::reports;
use crate::state::{
    load_settings, read_keyfile, store_settings, AppState, KeyMaterial, VaultSession,
};

pub fn version_label(version: &DatabaseVersion) -> String {
    match version {
        DatabaseVersion::KDB4(minor) => format!("KDBX 4.{}", minor),
        DatabaseVersion::KDB3(minor) => format!("KDBX 3.{}", minor),
        DatabaseVersion::KDB(_) => "KDB (legado)".to_string(),
        DatabaseVersion::KDB2(_) => "KDBX 2 (não suportado)".to_string(),
    }
}

fn map_open_error(err: &DatabaseOpenError) -> String {
    match err {
        DatabaseOpenError::Key(_) | DatabaseOpenError::Cryptography(_) => {
            "Senha incorreta ou arquivo-chave inválido. Verifique as credenciais e tente novamente."
                .to_string()
        }
        DatabaseOpenError::Io(_) => "Não foi possível ler o arquivo do cofre.".to_string(),
        DatabaseOpenError::VersionParse(_) | DatabaseOpenError::Format(_) => {
            "Arquivo inválido, corrompido ou em formato não suportado.".to_string()
        }
        DatabaseOpenError::UnsupportedVersion => {
            "Versão do formato KDBX não suportada por esta biblioteca.".to_string()
        }
        DatabaseOpenError::UnexpectedEof => "Arquivo truncado ou corrompido.".to_string(),
        _ => "Não foi possível abrir o cofre.".to_string(),
    }
}

/// Caminho normalizado do arquivo-chave informado pelo usuário (`None` quando
/// o campo está vazio).
fn keyfile_path_arg(value: Option<&str>) -> Option<PathBuf> {
    value
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(PathBuf::from)
}

/// Monta o material de chave da sessão (senha + arquivo-chave) validando o
/// arquivo-chave já na abertura/criação.
pub fn build_key_material(
    password: &str,
    keyfile_bytes: Option<Vec<u8>>,
) -> Result<KeyMaterial, String> {
    if password.is_empty() && keyfile_bytes.as_deref().map_or(true, |b| b.is_empty()) {
        return Err("Informe a senha mestra ou um arquivo-chave.".to_string());
    }
    let material = KeyMaterial {
        password: Zeroizing::new(password.to_string()),
        keyfile: keyfile_bytes.map(Zeroizing::new),
    };
    // Valida o arquivo-chave já na montagem (ex.: XML de chave malformado).
    material.to_database_key()?;
    Ok(material)
}

pub fn open_database_at(path: &Path, material: &KeyMaterial) -> Result<Database, String> {
    let mut file =
        File::open(path).map_err(|_| "Não foi possível abrir o arquivo do cofre.".to_string())?;
    let key = material.to_database_key()?;
    Database::open(&mut file, key).map_err(|e| map_open_error(&e))
}

/// Descarta o banco descriptografado e zeroiza a senha e o conteúdo do
/// arquivo-chave. O *caminho* do arquivo-chave é mantido (não é segredo) para
/// que o desbloqueio consiga reler os bytes do disco — ver `VaultSession`.
pub fn lock_session(session: &mut VaultSession) {
    session.key.password = Zeroizing::new(String::new());
    session.key.keyfile = None;
    session.db = None;
    session.dirty = false;
}

/// Monta o material de chave do desbloqueio a partir do que o usuário digitou
/// agora. O arquivo-chave vem, nesta ordem: do caminho escolhido na hora, ou
/// do caminho lembrado da sessão (cofres com 2º fator).
///
/// Os bytes são lidos do disco nesta chamada — nada é reaproveitado da sessão
/// bloqueada, cujo material foi zeroizado em `lock_session`.
fn prepare_unlock_material(
    password: String,
    keyfile_path: Option<String>,
    remembered: Option<PathBuf>,
) -> Result<(KeyMaterial, Option<PathBuf>), String> {
    let informed = keyfile_path
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());
    let chosen: Option<PathBuf> = informed.map(PathBuf::from).or(remembered);

    let (bytes, resolved) = match chosen {
        Some(path) => {
            let bytes = read_keyfile(&path).map_err(|_| {
                format!(
                    "Não foi possível ler o arquivo-chave de \"{}\". \
                     Selecione o arquivo correto para desbloquear o cofre.",
                    path.display()
                )
            })?;
            (Some(Zeroizing::new(bytes)), Some(path))
        }
        None => (None, None),
    };

    let material = KeyMaterial {
        password: Zeroizing::new(password),
        keyfile: bytes,
    };
    // Validar já aqui (ex.: arquivo-chave XML malformado) antes de tocar no disco.
    material.to_database_key()?;
    Ok((material, resolved))
}

/// Desbloqueia o cofre ativo com a senha mestra (e o arquivo-chave, se o
/// cofre usar). Núcleo do comando `vault_unlock`, separado do runtime Tauri
/// para ser testável.
pub fn unlock_active_session(
    state: &AppState,
    password: String,
    keyfile_path: Option<String>,
) -> Result<VaultInfo, String> {
    let (locked, path, remembered) = state.with_session(|session| {
        Ok((
            session.is_locked(),
            session.path.clone(),
            session.keyfile_path.clone(),
        ))
    })?;
    // Já desbloqueado: devolve as infos sem re-autenticar.
    if !locked {
        return state.with_session(|session| Ok(vault_info_of(session)));
    }

    // Monta o material sem segurar o lock (Argon2 é lento) e abre o arquivo.
    let (material, resolved) = prepare_unlock_material(password, keyfile_path, remembered)?;
    let db = open_database_at(&path, &material)?;

    state.with_session(|session| {
        session.set_key_material(material, resolved);
        session.db = Some(db);
        session.file_fingerprint = file_fingerprint(&session.path);
        session.dirty = false;
        session.quick_failures = 0;
        session.last_saved = file_modified_label(&session.path);
        Ok(vault_info_of(session))
    })
}

/// Variante de `unlock_active_session` para um cofre específico (multi-cofre).
pub fn unlock_session_by_id(
    state: &AppState,
    vault_id: &str,
    password: String,
    keyfile_path: Option<String>,
) -> Result<VaultInfo, String> {
    let (locked, path, remembered) = state.with_session_by_id_ref(vault_id, |session| {
        Ok((
            session.is_locked(),
            session.path.clone(),
            session.keyfile_path.clone(),
        ))
    })?;
    if !locked {
        return state.with_session_by_id_ref(vault_id, |session| Ok(vault_info_of(session)));
    }

    let (material, resolved) = prepare_unlock_material(password, keyfile_path, remembered)?;
    let db = open_database_at(&path, &material)?;

    state.with_session_by_id(vault_id, |session| {
        session.set_key_material(material, resolved);
        session.db = Some(db);
        session.file_fingerprint = file_fingerprint(&session.path);
        session.dirty = false;
        session.quick_failures = 0;
        session.last_saved = file_modified_label(&session.path);
        Ok(vault_info_of(session))
    })
}

/// Abre um banco KDBX a partir de bytes em memória (validação de backup
/// antes de qualquer escrita em disco).
pub fn open_database_from_bytes(bytes: &[u8], material: &KeyMaterial) -> Result<Database, String> {
    let key = material.to_database_key()?;
    let mut cursor = Cursor::new(bytes);
    Database::open(&mut cursor, key).map_err(|e| map_open_error(&e))
}

/// Escreve `bytes` em `path` de forma atômica (temporário no mesmo diretório,
/// fsync e rename). Uma interrupção no meio nunca corrompe o arquivo destino.
pub fn atomic_write(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let parent = path.parent().unwrap_or_else(|| Path::new("."));
    let tmp_name = format!(
        ".{}.tmp.{}",
        path.file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| "keypassxd".to_string()),
        std::process::id()
    );
    let tmp = parent.join(tmp_name);
    let result = (|| -> Result<(), String> {
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&tmp)
            .map_err(|_| "Não foi possível criar o arquivo temporário de gravação.".to_string())?;
        file.write_all(bytes)
            .map_err(|_| "Falha ao gravar o arquivo.".to_string())?;
        file.sync_all()
            .map_err(|_| "Falha ao sincronizar o arquivo em disco.".to_string())?;
        drop(file);
        std::fs::rename(&tmp, path)
            .map_err(|_| "Não foi possível concluir a gravação no destino.".to_string())?;
        Ok(())
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    result
}

/// Prefixo de erro quando o `.kdbx` mudou em disco desde a abertura. O
/// frontend (`api.js`) o converte em `Error.code === "EXTERNAL_CHANGE"` e
/// mostra só a mensagem humana; a UI de merge da fase 0.4 usará este código.
pub const EXTERNAL_CHANGE_PREFIX: &str = "EXTERNAL_CHANGE:";

/// SHA-256 (hex) de `bytes` — fingerprint do arquivo do cofre em disco.
pub fn fingerprint_bytes(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// Fingerprint do arquivo atual em `path` (`None` se ilegível/ausente).
pub fn file_fingerprint(path: &Path) -> Option<String> {
    std::fs::read(path)
        .ok()
        .map(|bytes| fingerprint_bytes(&bytes))
}

/// Recusa salvar se o arquivo em disco diverge do fingerprint da sessão
/// (alterado/removido por outro programa ou dispositivo, ou surgiu para um
/// cofre que ainda não existia). Não corrige TOCTOU entre esta checagem e o
/// `rename` — janela mínima aceita até o lock de arquivo da fase 0.4.
fn ensure_not_changed_externally(session: &VaultSession) -> Result<(), String> {
    let changed = |msg: &str| Err(format!("{EXTERNAL_CHANGE_PREFIX} {msg}"));
    match &session.file_fingerprint {
        Some(expected) => {
            if !session.path.exists() {
                return changed(
                    "O arquivo do cofre foi removido de disco enquanto estava aberto. \
                     O salvamento foi cancelado para não recriá-lo silenciosamente: \
                     feche o cofre ou restaure de um backup.",
                );
            }
            if file_fingerprint(&session.path).as_deref() != Some(expected.as_str()) {
                return changed(
                    "O arquivo do cofre foi alterado em disco desde a abertura (outro \
                     programa ou dispositivo). O salvamento foi cancelado para não \
                     sobrescrever essas alterações: feche e reabra o cofre, ou \
                     restaure de um backup.",
                );
            }
            Ok(())
        }
        None => {
            if session.path.exists() {
                return changed(
                    "Já existe um arquivo no caminho do cofre. O salvamento foi \
                     cancelado para não sobrescrevê-lo: escolha outro local.",
                );
            }
            Ok(())
        }
    }
}

/// Serializa o banco em memória para `dest` (usado em exportação KDBX).
pub fn serialize_database(
    db: &Database,
    material: &KeyMaterial,
    dest: &mut dyn std::io::Write,
) -> Result<(), String> {
    let key = material.to_database_key()?;
    db.save(dest, key)
        .map_err(|_| "Falha ao serializar o banco de dados.".to_string())
}

/// Salva a sessão no seu arquivo, atomicamente. Bancos KDBX3/KDBX4 antigos são
/// convertidos para a versão suportada na escrita (KDBX 4.x), preservando
/// cifras/KDF já configuradas no cabeçalho lido.
pub fn save_session(session: &mut VaultSession, backup_before_save: bool) -> Result<(), String> {
    // Antes de qualquer escrita (inclusive a cópia .bak): se o arquivo
    // mudou em disco, nada é tocado.
    ensure_not_changed_externally(session)?;
    let db = session.db_mut()?;
    // Upgrade de versão somente para escrita (a crate grava apenas KDBX4).
    let can_upgrade = matches!(db.config.version, DatabaseVersion::KDB4(_))
        || matches!(db.config.version, DatabaseVersion::KDB3(_));
    if can_upgrade && db.config.version != CURRENT_TARGET_DATABASE_VERSION {
        db.config.version = CURRENT_TARGET_DATABASE_VERSION;
    }

    if backup_before_save && session.path.exists() {
        if let Ok(bytes) = std::fs::read(&session.path) {
            let bak = session.path.with_extension("kdbx.bak");
            let _ = atomic_write(&bak, &bytes);
        }
    }

    let mut buffer: Vec<u8> = Vec::new();
    {
        let key = session.key.to_database_key()?;
        let db_ref = session.db.as_ref().expect("db presente");
        db_ref.save(&mut buffer, key).map_err(|_| {
            "Falha ao serializar o cofre. Nenhuma alteração foi gravada.".to_string()
        })?;
    }
    atomic_write(&session.path, &buffer)?;
    session.file_fingerprint = Some(fingerprint_bytes(&buffer));
    session.dirty = false;
    session.last_saved = Some(chrono::Local::now().format("%Y-%m-%dT%H:%M:%S").to_string());
    Ok(())
}

fn kdf_label(config: &DatabaseConfig) -> String {
    match &config.kdf_config {
        KdfConfig::Aes { rounds } => format!("AES-KDF ({rounds} rodadas)"),
        KdfConfig::Argon2 {
            iterations,
            memory,
            parallelism,
            ..
        } => format!(
            "Argon2d (m={} MiB, t={iterations}, p={parallelism})",
            memory / (1024 * 1024)
        ),
        KdfConfig::Argon2id {
            iterations,
            memory,
            parallelism,
            ..
        } => format!(
            "Argon2id (m={} MiB, t={iterations}, p={parallelism})",
            memory / (1024 * 1024)
        ),
        other => format!("{other:?}"),
    }
}

fn cipher_label(config: &DatabaseConfig) -> String {
    match &config.outer_cipher_config {
        OuterCipherConfig::AES256 => "AES-256".to_string(),
        OuterCipherConfig::ChaCha20 => "ChaCha20".to_string(),
        OuterCipherConfig::Twofish => "Twofish".to_string(),
        other => format!("{other:?}"),
    }
}

fn compression_label(config: &DatabaseConfig) -> String {
    match &config.compression_config {
        CompressionConfig::GZip => "GZip".to_string(),
        CompressionConfig::None => "Nenhuma".to_string(),
        other => format!("{other:?}"),
    }
}

pub fn vault_info_of(session: &VaultSession) -> VaultInfo {
    // A impressão digital fica na sessão (e não em `session.key`) para
    // continuar visível mesmo com o cofre bloqueado — o material de chave é
    // zeroizado no bloqueio, mas o caminho/arquivo-chave não é segredo.
    let keyfile_fingerprint = session.keyfile_fingerprint.clone();
    let keyfile_path = session
        .keyfile_path
        .as_ref()
        .map(|p| p.to_string_lossy().to_string());
    let (version, entries, groups, kdf, cipher, compression, name) = match &session.db {
        Some(db) => (
            version_label(&db.config.version),
            db.num_entries(),
            db.num_groups(),
            kdf_label(&db.config),
            cipher_label(&db.config),
            compression_label(&db.config),
            db.meta
                .database_name
                .clone()
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| {
                    session
                        .path
                        .file_stem()
                        .map(|s| s.to_string_lossy().to_string())
                        .unwrap_or_else(|| "Cofre".to_string())
                }),
        ),
        None => (
            "bloqueado".to_string(),
            0,
            0,
            String::new(),
            String::new(),
            String::new(),
            session
                .path
                .file_stem()
                .map(|s| s.to_string_lossy().to_string())
                .unwrap_or_else(|| "Cofre".to_string()),
        ),
    };
    VaultInfo {
        open: true,
        locked: session.is_locked(),
        name,
        path: session.path.to_string_lossy().to_string(),
        format_version: version,
        dirty: session.dirty,
        last_saved: session.last_saved.clone(),
        entries,
        groups,
        kdf_label: kdf,
        cipher_label: cipher,
        compression_label: compression,
        keyfile_fingerprint,
        keyfile_path,
    }
}

/// Lembra o último cofre aberto e o arquivo-chave usado com ele — neste caso
/// apenas o *caminho*, para pré-preencher a tela de abertura na próxima
/// execução. Nenhum conteúdo de segredo é persistido aqui.
fn remember_vault(app: &tauri::AppHandle, path: &Path, keyfile_path: Option<&Path>) {
    let mut settings = load_settings(app);
    settings.last_vault_path = Some(path.to_string_lossy().to_string());
    settings.last_keyfile_path = keyfile_path.map(|p| p.to_string_lossy().to_string());
    let _ = store_settings(app, &settings);
}

/// Após uma mutação: marca sujo e salva se autosave estiver ligado.
pub fn after_mutation(app: &tauri::AppHandle, state: &AppState) -> Result<(), String> {
    let settings = load_settings(app);
    state.with_session(|session| {
        session.dirty = true;
        if settings.autosave && !session.is_locked() {
            save_session(session, settings.backup_before_save)?;
        }
        Ok(())
    })
}

fn argon2_version_from(config: &DatabaseConfig) -> Option<keepass::config::KdfConfig> {
    match &config.kdf_config {
        KdfConfig::Argon2 {
            iterations,
            memory,
            parallelism,
            version,
        } => Some(KdfConfig::Argon2 {
            iterations: *iterations,
            memory: *memory,
            parallelism: *parallelism,
            version: *version,
        }),
        KdfConfig::Argon2id {
            iterations,
            memory,
            parallelism,
            version,
        } => Some(KdfConfig::Argon2id {
            iterations: *iterations,
            memory: *memory,
            parallelism: *parallelism,
            version: *version,
        }),
        _ => None,
    }
}

#[allow(clippy::too_many_arguments)]
pub fn build_config_for_new_vault(
    kdf_kind: &str,
    cipher_kind: &str,
    kdf_memory_mb: u64,
    kdf_iterations: u64,
    kdf_parallelism: u32,
    aes_rounds: u64,
) -> Result<DatabaseConfig, String> {
    let mut config = DatabaseConfig::default();
    config.outer_cipher_config = match cipher_kind {
        "chacha20" => OuterCipherConfig::ChaCha20,
        "twofish" => OuterCipherConfig::Twofish,
        _ => OuterCipherConfig::AES256,
    };
    config.compression_config = CompressionConfig::GZip;

    let memory_bytes = kdf_memory_mb.clamp(8, 4096) * 1024 * 1024;
    let iterations = kdf_iterations.clamp(1, 1000);
    let parallelism = kdf_parallelism.clamp(1, 16);

    config.kdf_config = match kdf_kind {
        "aes" => KdfConfig::Aes {
            rounds: aes_rounds.clamp(1000, 100_000_000),
        },
        "argon2d" => match argon2_version_from(&DatabaseConfig::default()) {
            Some(KdfConfig::Argon2 { version, .. }) => KdfConfig::Argon2 {
                iterations,
                memory: memory_bytes,
                parallelism,
                version,
            },
            _ => {
                return Err("Parâmetros de KDF inválidos.".to_string());
            }
        },
        _ => match argon2_version_from(&DatabaseConfig::default()) {
            Some(KdfConfig::Argon2 { version, .. }) => KdfConfig::Argon2id {
                iterations,
                memory: memory_bytes,
                parallelism,
                version,
            },
            _ => {
                return Err("Parâmetros de KDF inválidos.".to_string());
            }
        },
    };
    Ok(config)
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub fn vault_create(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
    path: String,
    name: String,
    password: String,
    keyfile_path: Option<String>,
    kdf_kind: String,
    cipher_kind: String,
    kdf_memory_mb: u64,
    kdf_iterations: u64,
    kdf_parallelism: u32,
    aes_rounds: u64,
) -> Result<VaultInfo, String> {
    let path_buf = PathBuf::from(&path);
    if path_buf.exists() {
        return Err("Já existe um arquivo neste caminho. Escolha outro nome/local.".to_string());
    }
    if name.trim().is_empty() {
        return Err("Informe um nome para o cofre.".to_string());
    }
    if password.is_empty()
        && keyfile_path
            .as_deref()
            .map_or(true, |p| p.trim().is_empty())
    {
        return Err("Informe a senha mestra ou selecione um arquivo-chave.".to_string());
    }
    let keyfile_bytes = match &keyfile_path {
        Some(p) if !p.trim().is_empty() => Some(read_keyfile(Path::new(p))?),
        _ => None,
    };
    let material = build_key_material(&password, keyfile_bytes)?;

    let config = build_config_for_new_vault(
        &kdf_kind,
        &cipher_kind,
        kdf_memory_mb,
        kdf_iterations,
        kdf_parallelism,
        aes_rounds,
    )?;
    let mut db = Database::with_config(config);
    db.meta.database_name = Some(name.trim().to_string());
    db.meta.generator = Some(format!("KeyPassXD {}", env!("CARGO_PKG_VERSION")));
    db.root_mut().name = name.trim().to_string();
    db.meta.master_key_changed = Some(NaiveDateTime::default());

    let keyfile_path = keyfile_path_arg(keyfile_path.as_deref());
    let keyfile_fingerprint = material
        .keyfile
        .as_ref()
        .map(|bytes| crate::state::keyfile_fingerprint(bytes.as_slice()));

    let vault_id = uuid::Uuid::new_v4().to_string();
    let mut session = VaultSession {
        id: vault_id.clone(),
        path: path_buf.clone(),
        key: material,
        db: Some(db),
        dirty: true,
        last_saved: None,
        file_fingerprint: None,
        quick_failures: 0,
        keyfile_path: keyfile_path.clone(),
        keyfile_fingerprint,
    };
    save_session(&mut session, false)?;
    let info = vault_info_of(&session);

    let mut guard = state
        .sessions
        .lock()
        .map_err(|_| "Erro interno de estado.".to_string())?;
    guard.insert(vault_id.clone(), session);
    drop(guard);
    state.set_active(&vault_id)?;
    remember_vault(&app, &path_buf, keyfile_path.as_deref());
    Ok(info)
}

#[tauri::command]
pub fn vault_open(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
    path: String,
    password: String,
    keyfile_path: Option<String>,
) -> Result<VaultInfo, String> {
    let path_buf = PathBuf::from(&path);
    if !path_buf.is_file() {
        return Err("O arquivo do cofre não foi encontrado.".to_string());
    }
    let keyfile_bytes = match &keyfile_path {
        Some(p) if !p.trim().is_empty() => Some(read_keyfile(Path::new(p))?),
        _ => None,
    };
    let material = build_key_material(&password, keyfile_bytes)?;
    let db = open_database_at(&path_buf, &material)?;
    let keyfile_path = keyfile_path_arg(keyfile_path.as_deref());
    let keyfile_fingerprint = material
        .keyfile
        .as_ref()
        .map(|bytes| crate::state::keyfile_fingerprint(bytes.as_slice()));
    let vault_id = uuid::Uuid::new_v4().to_string();
    let mut session = VaultSession {
        id: vault_id.clone(),
        file_fingerprint: file_fingerprint(&path_buf),
        quick_failures: 0,
        path: path_buf.clone(),
        key: material,
        db: Some(db),
        dirty: false,
        last_saved: None,
        keyfile_path: keyfile_path.clone(),
        keyfile_fingerprint,
    };
    session.last_saved = file_modified_label(&path_buf);
    let info = vault_info_of(&session);
    let mut guard = state
        .sessions
        .lock()
        .map_err(|_| "Erro interno de estado.".to_string())?;
    guard.insert(vault_id.clone(), session);
    drop(guard);
    state.set_active(&vault_id)?;
    remember_vault(&app, &path_buf, keyfile_path.as_deref());
    crate::backup::maybe_auto_backup(&app, &state);
    Ok(info)
}

fn file_modified_label(path: &Path) -> Option<String> {
    let meta = std::fs::metadata(path).ok()?;
    let modified = meta.modified().ok()?;
    let dt: chrono::DateTime<chrono::Local> = modified.into();
    Some(dt.format("%Y-%m-%dT%H:%M:%S").to_string())
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct VaultFileDto {
    pub name: String,
    pub file_name: String,
    pub path: String,
    pub modified: Option<String>,
    pub size: u64,
}

/// Cria (se necessário) e retorna `<parent>/keypassxd`. Quando `parent` é
/// `None`/vazio, usa o diretório home do usuário.
#[tauri::command]
pub fn vaults_ensure_dir(parent: Option<String>) -> Result<String, String> {
    let base = match parent.as_deref().map(str::trim) {
        Some(p) if !p.is_empty() => PathBuf::from(p),
        _ => home_dir()
            .ok_or_else(|| "Não foi possível localizar o diretório home do usuário.".to_string())?,
    };
    if !base.is_dir() {
        return Err("A pasta escolhida não existe ou não é uma pasta válida.".to_string());
    }
    let target = base.join("keypassxd");
    std::fs::create_dir_all(&target)
        .map_err(|_| "Não foi possível criar a pasta keypassxd no local escolhido.".to_string())?;
    Ok(target.to_string_lossy().to_string())
}

fn home_dir() -> Option<PathBuf> {
    std::env::var_os("HOME")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .or_else(|| {
            std::env::var_os("USERPROFILE")
                .filter(|v| !v.is_empty())
                .map(PathBuf::from)
        })
}

/// Lista arquivos `.kdbx` diretamente em `dir` (não recursivo), do mais
/// recente para o mais antigo. Nenhum conteúdo é descriptografado.
#[tauri::command]
pub fn vault_list(dir: String) -> Result<Vec<VaultFileDto>, String> {
    let root = PathBuf::from(dir.trim());
    if !root.is_dir() {
        return Err("A pasta de cofres não foi encontrada.".to_string());
    }
    let entries = std::fs::read_dir(&root)
        .map_err(|_| "Não foi possível listar a pasta de cofres.".to_string())?;
    let mut out: Vec<VaultFileDto> = Vec::new();
    for entry in entries {
        let entry = match entry {
            Ok(e) => e,
            Err(_) => continue,
        };
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let is_kdbx = path
            .extension()
            .map(|e| e.to_string_lossy().eq_ignore_ascii_case("kdbx"))
            .unwrap_or(false);
        if !is_kdbx {
            continue;
        }
        let file_name = path
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_default();
        let name = path
            .file_stem()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| file_name.clone());
        let size = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
        out.push(VaultFileDto {
            name,
            file_name,
            path: path.to_string_lossy().to_string(),
            modified: file_modified_label(&path),
            size,
        });
    }
    out.sort_by(|a, b| {
        b.modified
            .cmp(&a.modified)
            .then_with(|| a.file_name.to_lowercase().cmp(&b.file_name.to_lowercase()))
    });
    Ok(out)
}

/// Bloqueia o cofre ativo, descartando o banco descriptografado e zeroizando
/// o material de chave. O caminho do arquivo-chave é preservado (não é
/// segredo) para o desbloqueio reler os bytes do disco.
#[tauri::command]
pub fn vault_lock(state: tauri::State<'_, AppState>) -> Result<(), String> {
    state.with_session(|session| {
        lock_session(session);
        Ok(())
    })
}

/// Resumo de um cofre atualmente aberto (não contém segredos).
#[derive(Debug, Clone, serde::Serialize)]
pub struct OpenVaultInfo {
    pub id: String,
    pub name: String,
    pub path: String,
    pub locked: bool,
    pub dirty: bool,
    pub active: bool,
    pub entries: usize,
    pub groups: usize,
    pub format_version: String,
}

/// Lista todos os cofres atualmente abertos, indicando qual está ativo.
#[tauri::command]
pub fn vault_list_open(state: tauri::State<'_, AppState>) -> Result<Vec<OpenVaultInfo>, String> {
    let sessions = state
        .sessions
        .lock()
        .map_err(|_| "Erro interno de estado.".to_string())?;
    let active_id = state
        .active_vault_id
        .lock()
        .map_err(|_| "Erro interno de estado.".to_string())?;
    let active = active_id.as_deref();

    let mut out: Vec<OpenVaultInfo> = Vec::new();
    for (id, session) in sessions.iter() {
        let (entries, groups, format_version) = match &session.db {
            Some(db) => (
                db.num_entries(),
                db.num_groups(),
                version_label(&db.config.version),
            ),
            None => (0, 0, "bloqueado".to_string()),
        };
        let name = session
            .path
            .file_stem()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_else(|| "Cofre".to_string());
        out.push(OpenVaultInfo {
            id: id.clone(),
            name,
            path: session.path.to_string_lossy().to_string(),
            locked: session.is_locked(),
            dirty: session.dirty,
            active: active == Some(id),
            entries,
            groups,
            format_version,
        });
    }
    out.sort_by(|a, b| b.active.cmp(&a.active).then_with(|| a.name.cmp(&b.name)));
    Ok(out)
}

/// Altera o cofre ativo para o `vault_id` informado.
#[tauri::command]
pub fn vault_switch_active(
    state: tauri::State<'_, AppState>,
    vault_id: String,
) -> Result<VaultInfo, String> {
    state.set_active(&vault_id)?;
    let sessions = state
        .sessions
        .lock()
        .map_err(|_| "Erro interno de estado.".to_string())?;
    let session = sessions
        .get(&vault_id)
        .ok_or_else(|| "Cofre não encontrado.".to_string())?;
    Ok(vault_info_of(session))
}

/// Fecha um cofre específico pelo `id`. Se for o ativo, limpa o ativo.
#[tauri::command]
pub fn vault_close_vault(
    state: tauri::State<'_, AppState>,
    vault_id: String,
) -> Result<(), String> {
    let was_active = {
        let active = state
            .active_vault_id
            .lock()
            .map_err(|_| "Erro interno de estado.".to_string())?;
        active.as_deref() == Some(vault_id.as_str())
    };
    let mut sessions = state
        .sessions
        .lock()
        .map_err(|_| "Erro interno de estado.".to_string())?;
    sessions.remove(&vault_id);
    drop(sessions);
    if was_active {
        let mut active = state
            .active_vault_id
            .lock()
            .map_err(|_| "Erro interno de estado.".to_string())?;
        *active = None;
        // Se houver outros cofres abertos, ativa o primeiro (ordem de inserção).
        let next_id = {
            let sessions = state
                .sessions
                .lock()
                .map_err(|_| "Erro interno de estado.".to_string())?;
            sessions.iter().next().map(|(id, _)| id.clone())
        };
        if let Some(id) = next_id {
            state.set_active(&id)?;
        }
    }
    Ok(())
}

/// Bloqueia um cofre específico pelo `id`.
#[tauri::command]
pub fn vault_lock_vault(state: tauri::State<'_, AppState>, vault_id: String) -> Result<(), String> {
    state.with_session_by_id(&vault_id, |session| {
        lock_session(session);
        Ok(())
    })
}

/// Desbloqueia um cofre específico pelo `id` com a senha mestra fornecida.
/// Nunca reutiliza material de chave que esteve em memória anteriormente.
#[tauri::command]
pub fn vault_unlock_vault(
    state: tauri::State<'_, AppState>,
    vault_id: String,
    password: String,
    keyfile_path: Option<String>,
) -> Result<VaultInfo, String> {
    unlock_session_by_id(state.inner(), &vault_id, password, keyfile_path)
}

/// Verifica se um caminho de arquivo já está aberto como cofre.
#[tauri::command]
pub fn vault_is_path_open(state: tauri::State<'_, AppState>, path: String) -> Result<bool, String> {
    let sessions = state
        .sessions
        .lock()
        .map_err(|_| "Erro interno de estado.".to_string())?;
    Ok(sessions.values().any(|s| s.path == PathBuf::from(&path)))
}

#[tauri::command]
pub fn vault_unlock(
    state: tauri::State<'_, AppState>,
    password: String,
    keyfile_path: Option<String>,
) -> Result<VaultInfo, String> {
    unlock_active_session(state.inner(), password, keyfile_path)
}

#[tauri::command]
pub fn vault_close(state: tauri::State<'_, AppState>) -> Result<(), String> {
    let active_id = {
        let active = state
            .active_vault_id
            .lock()
            .map_err(|_| "Erro interno de estado.".to_string())?;
        active.clone()
    };
    if let Some(id) = active_id {
        let mut sessions = state
            .sessions
            .lock()
            .map_err(|_| "Erro interno de estado.".to_string())?;
        sessions.remove(&id);
    }
    let mut active = state
        .active_vault_id
        .lock()
        .map_err(|_| "Erro interno de estado.".to_string())?;
    *active = None;
    Ok(())
}

#[tauri::command]
pub fn vault_save(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
) -> Result<VaultInfo, String> {
    let settings = load_settings(&app);
    let info = state.with_session(|session| {
        if session.is_locked() {
            return Err("O cofre está bloqueado.".to_string());
        }
        save_session(session, settings.backup_before_save)?;
        Ok(vault_info_of(session))
    })?;
    crate::backup::maybe_auto_backup(&app, &state);
    Ok(info)
}

#[tauri::command]
pub fn vault_info(state: tauri::State<'_, AppState>) -> Result<VaultInfo, String> {
    let sessions = state
        .sessions
        .lock()
        .map_err(|_| "Erro interno de estado.".to_string())?;
    let active_id = state
        .active_vault_id
        .lock()
        .map_err(|_| "Erro interno de estado.".to_string())?;
    match active_id.as_ref().and_then(|id| sessions.get(id)) {
        Some(session) => Ok(vault_info_of(session)),
        None => Ok(VaultInfo {
            open: false,
            locked: false,
            name: String::new(),
            path: String::new(),
            format_version: String::new(),
            dirty: false,
            last_saved: None,
            entries: 0,
            groups: 0,
            kdf_label: String::new(),
            cipher_label: String::new(),
            compression_label: String::new(),
            keyfile_fingerprint: None,
            keyfile_path: None,
        }),
    }
}

#[tauri::command]
pub fn vault_stats(state: tauri::State<'_, AppState>) -> Result<crate::dto::Stats, String> {
    state.with_session(|session| {
        let db = session.db()?;
        let analysis = reports::analyze(db);
        let mut stats = crate::dto::Stats {
            total_entries: db.num_entries(),
            total_groups: db.num_groups(),
            favorites: analysis.favorites,
            weak: analysis.weak.len(),
            reused: analysis.reused.len(),
            old: analysis.old.len(),
            expired: analysis.expired.len(),
            no_password: analysis.no_password.len(),
            last_saved: session.last_saved.clone(),
            activities: analysis.recent.clone(),
        };
        // Força/reciclagem: zera contadores de análise sensível exibidos no
        // dashboard que exigem apenas contagem.
        let _ = evaluate_strength("");
        stats.weak = analysis.weak_count;
        Ok(stats)
    })
}

#[tauri::command]
pub fn vault_change_credentials(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
    current_password: String,
    new_password: Option<String>,
    new_keyfile_path: Option<String>,
    remove_keyfile: bool,
) -> Result<VaultInfo, String> {
    let settings = load_settings(&app);
    let backup_before_save = settings.backup_before_save;
    let (info, credentials_changed) = state.with_session(|session| {
        if session.is_locked() {
            return Err("Desbloqueie o cofre antes de alterar as credenciais.".to_string());
        }
        if !session.key.verify_password(&current_password) {
            return Err("Senha atual incorreta.".to_string());
        }
        let final_password = match &new_password {
            Some(p) if !p.is_empty() => Zeroizing::new(p.clone()),
            _ => Zeroizing::new(session.key.password.to_string()),
        };
        let final_keyfile_path = if remove_keyfile {
            None
        } else {
            match &new_keyfile_path {
                Some(p) if !p.trim().is_empty() => Some(PathBuf::from(p.trim())),
                _ => session.keyfile_path.clone(),
            }
        };
        // Bytes do arquivo-chave relidos do disco. Se o arquivo atual sumiu,
        // mantêm-se os bytes já carregados (sessão desbloqueada) para não
        // perder o 2º fator sem o usuário pretender removê-lo.
        let final_keyfile = match &final_keyfile_path {
            Some(path) => match read_keyfile(path) {
                Ok(bytes) => Some(Zeroizing::new(bytes)),
                Err(_) => session.key.keyfile.clone(),
            },
            None => None,
        };
        if final_password.is_empty() && final_keyfile.is_none() {
            return Err("O cofre precisa de senha mestra ou arquivo-chave.".to_string());
        }
        let new_material = KeyMaterial {
            password: final_password,
            keyfile: final_keyfile,
        };
        new_material.to_database_key()?;
        let credentials_changed = *new_material.password != *session.key.password
            || new_material.keyfile != session.key.keyfile;

        // Mesmas proteções do save normal: nada é tocado se o arquivo mudou
        // em disco, e a cópia .bak é guardada antes de sobrescrever.
        ensure_not_changed_externally(session)?;
        if backup_before_save && session.path.exists() {
            if let Ok(bytes) = std::fs::read(&session.path) {
                let bak = session.path.with_extension("kdbx.bak");
                let _ = atomic_write(&bak, &bytes);
            }
        }

        // Grava com a nova chave num buffer e promove atomicamente; só então
        // troca o material em memória. Se algo falhar, nada muda.
        let mut buffer: Vec<u8> = Vec::new();
        {
            let db = session.db()?;
            serialize_database(db, &new_material, &mut buffer)?;
        }
        atomic_write(&session.path, &buffer)?;
        session.file_fingerprint = Some(fingerprint_bytes(&buffer));
        session.set_key_material(new_material, final_keyfile_path);
        if credentials_changed {
            // O blob do PIN cifraria o material antigo: apagar do keyring.
            let _ = crate::quick_unlock::delete_quick_unlock_entry(&session.path.to_string_lossy());
            session.quick_failures = 0;
        }
        session.dirty = false;
        session.last_saved = Some(chrono::Local::now().format("%Y-%m-%dT%H:%M:%S").to_string());
        Ok((vault_info_of(session), credentials_changed))
    })?;
    if credentials_changed {
        let mut next = load_settings(&app);
        if next.quick_unlock_enabled {
            next.quick_unlock_enabled = false;
            let _ = store_settings(&app, &next);
        }
    }
    Ok(info)
}

/// Descarta as alterações em memória e relê o arquivo em disco (usado no
/// modal `EXTERNAL_CHANGE`: "recarregar" = o disco vence, sem mesclagem).
#[tauri::command]
pub fn vault_reload(state: tauri::State<'_, AppState>) -> Result<VaultInfo, String> {
    state.with_session(|session| {
        if session.is_locked() {
            return Err("O cofre está bloqueado.".to_string());
        }
        let db = open_database_at(&session.path, &session.key)?;
        session.db = Some(db);
        session.file_fingerprint = file_fingerprint(&session.path);
        session.dirty = false;
        session.quick_failures = 0;
        session.last_saved = file_modified_label(&session.path);
        Ok(vault_info_of(session))
    })
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct KdfBenchmark {
    pub elapsed_ms: u64,
    pub memory_mb: u64,
    pub iterations: u64,
    pub parallelism: u32,
    pub note: String,
}

/// Mede 1 rodada Argon2id (64 MiB, p=4, t=1) e sugere parâmetros para ~1s
/// de derivação nesta máquina. Não toca no cofre.
#[tauri::command]
pub fn vault_kdf_benchmark() -> Result<KdfBenchmark, String> {
    use argon2::{Algorithm, Argon2, Params, Version};
    use std::time::Instant;

    let memory_kib: u32 = 64 * 1024;
    let parallelism: u32 = 4;
    let salt = [7u8; 16];
    let params = Params::new(memory_kib, 1, parallelism, Some(32))
        .map_err(|_| "Parâmetros de benchmark inválidos.".to_string())?;
    let ctx = Argon2::new(Algorithm::Argon2id, Version::V0x13, params);
    let mut out = [0u8; 32];
    let started = Instant::now();
    ctx.hash_password_into(b"keypassxd-benchmark", &salt, &mut out)
        .map_err(|_| "Falha no benchmark de KDF.".to_string())?;
    let elapsed_ms = started.elapsed().as_millis() as u64;
    out.fill(0);

    let (memory_mb, iterations, note) = if elapsed_ms == 0 {
        (64, 3, "Derivação muito rápida; reforçada para ~1s.")
    } else if elapsed_ms < 200 {
        let t = 1000u64.div_ceil(elapsed_ms).clamp(1, 10);
        (64, t, "Iterações ajustadas para mirar ~1s de derivação.")
    } else if elapsed_ms <= 1500 {
        (64, 1, "Parâmetros atuais já miram ~1s de derivação.")
    } else {
        (
            32,
            1,
            "Máquina lenta nesta medição; memória reduzida para ~1s.",
        )
    };
    Ok(KdfBenchmark {
        elapsed_ms,
        memory_mb,
        iterations,
        parallelism,
        note: note.to_string(),
    })
}

/// Troca os parâmetros de KDF do cofre aberto e salva (com a mesma chave).
/// A cifra externa é preservada; só `kdf_config` muda.
#[tauri::command]
pub fn vault_update_kdf(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
    kind: String,
    memory_mb: u64,
    iterations: u64,
    parallelism: u32,
    aes_rounds: u64,
) -> Result<VaultInfo, String> {
    let settings = load_settings(&app);
    state.with_session(|session| {
        let cipher_kind = {
            let db = session.db()?;
            match &db.config.outer_cipher_config {
                OuterCipherConfig::AES256 => "aes256",
                OuterCipherConfig::ChaCha20 => "chacha20",
                OuterCipherConfig::Twofish => "twofish",
                _ => return Err("Cifra externa deste cofre não é suportada.".to_string()),
            }
        };
        let new_config = build_config_for_new_vault(
            &kind,
            cipher_kind,
            memory_mb,
            iterations,
            parallelism,
            aes_rounds,
        )?;
        session.db_mut()?.config.kdf_config = new_config.kdf_config;
        save_session(session, settings.backup_before_save)?;
        Ok(vault_info_of(session))
    })
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct Diagnostics {
    pub app_version: String,
    pub platform: String,
    pub arch: String,
    pub vault_open: bool,
    pub locked: bool,
    pub file_name: Option<String>,
    pub format_version: String,
    pub kdf_label: String,
    pub cipher_label: String,
    pub compression_label: String,
    pub entries: usize,
    pub groups: usize,
    pub has_keyfile: bool,
}

/// Relatório para suporte: versão/plataforma e metadados do cofre aberto.
/// Nunca inclui caminho completo, senhas ou conteúdo de entradas.
#[tauri::command]
pub fn get_diagnostics(state: tauri::State<'_, AppState>) -> Diagnostics {
    let mut d = Diagnostics {
        app_version: env!("CARGO_PKG_VERSION").to_string(),
        platform: std::env::consts::OS.to_string(),
        arch: std::env::consts::ARCH.to_string(),
        vault_open: false,
        locked: false,
        file_name: None,
        format_version: String::new(),
        kdf_label: String::new(),
        cipher_label: String::new(),
        compression_label: String::new(),
        entries: 0,
        groups: 0,
        has_keyfile: false,
    };
    if let Ok(sessions) = state.sessions.lock() {
        if let Ok(active_id) = state.active_vault_id.lock() {
            if let Some(id) = active_id.as_ref() {
                if let Some(session) = sessions.get(id) {
                    d.vault_open = true;
                    d.locked = session.is_locked();
                    d.file_name = session
                        .path
                        .file_name()
                        .map(|n| n.to_string_lossy().to_string());
                    d.has_keyfile = session.key.keyfile.is_some();
                    if let Some(db) = &session.db {
                        let info = vault_info_of(session);
                        d.format_version = info.format_version;
                        d.kdf_label = info.kdf_label;
                        d.cipher_label = info.cipher_label;
                        d.compression_label = info.compression_label;
                        d.entries = db.num_entries();
                        d.groups = db.num_groups();
                    }
                }
            }
        }
    }
    d
}

#[derive(serde::Serialize)]
pub struct FileProbe {
    pub valid: bool,
    pub format_version: String,
}

/// Lê apenas o cabeçalho de um arquivo KDBX (sem descriptografar) para
/// validação prévia de backups/restauração.
#[tauri::command]
pub fn vault_probe_file(path: String) -> FileProbe {
    let p = Path::new(&path);
    match std::fs::read(p) {
        Ok(bytes) => match Database::get_version(&mut std::io::Cursor::new(bytes)) {
            Ok(version) => FileProbe {
                valid: true,
                format_version: version_label(&version),
            },
            Err(_) => FileProbe {
                valid: false,
                format_version: String::new(),
            },
        },
        Err(_) => FileProbe {
            valid: false,
            format_version: String::new(),
        },
    }
}

#[tauri::command]
pub fn get_app_info() -> AppInfo {
    AppInfo {
        name: "KeyPassXD".to_string(),
        version: env!("CARGO_PKG_VERSION").to_string(),
        platform: std::env::consts::OS.to_string(),
        arch: std::env::consts::ARCH.to_string(),
        kdbx_target_version: version_label(&CURRENT_TARGET_DATABASE_VERSION),
        engine: "keepass-rs (KDBX3/KDBX4)".to_string(),
    }
}

#[derive(serde::Serialize)]
pub struct AppInfo {
    pub name: String,
    pub version: String,
    pub platform: String,
    pub arch: String,
    pub kdbx_target_version: String,
    pub engine: String,
}

// Mantém `Manager` importado para extensões de path usadas em outros módulos.
#[allow(dead_code)]
fn _app_handle_path(app: &tauri::AppHandle) -> Option<PathBuf> {
    app.path().app_config_dir().ok()
}
