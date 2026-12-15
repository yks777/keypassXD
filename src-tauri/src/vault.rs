//! Cofres KDBX: criação, abertura, bloqueio, gravação atômica e troca de
//! credenciais. Toda a criptografia é feita pela crate `keepass`
//! (Argon2d/Argon2id/AES-KDF, AES-256/ChaCha20/Twofish, ChaCha20/Salsa20
//! interno) — nenhum algoritmo criptográfico é implementado aqui.

use std::fs::{File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};

use chrono::NaiveDateTime;
use keepass::config::{CompressionConfig, DatabaseConfig, DatabaseVersion, KdfConfig, OuterCipherConfig};
use keepass::db::DatabaseOpenError;
use keepass::{Database, CURRENT_TARGET_DATABASE_VERSION};
use tauri::Manager;
use zeroize::Zeroizing;

use crate::dto::VaultInfo;
use crate::generator::evaluate_strength;
use crate::reports;
use crate::state::{load_settings, read_keyfile, store_settings, AppState, KeyMaterial, Session};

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
            "Senha incorreta ou arquivo-chave inválido. Verifique as credenciais e tente novamente.".to_string()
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

pub fn build_key_material(
    password: &str,
    keyfile_bytes: Option<Vec<u8>>,
) -> Result<KeyMaterial, String> {
    if password.is_empty() && keyfile_bytes.as_deref().map_or(true, |b| b.is_empty()) {
        return Err("Informe a senha mestra ou um arquivo-chave.".to_string());
    }
    let material = KeyMaterial {
        password: Zeroizing::new(password.to_string()),
        keyfile: keyfile_bytes,
    };
    // Valida o arquivo-chave já na montagem (ex.: XML de chave malformado).
    material.to_database_key()?;
    Ok(material)
}

pub fn open_database_at(
    path: &Path,
    material: &KeyMaterial,
) -> Result<Database, String> {
    let mut file = File::open(path).map_err(|_| "Não foi possível abrir o arquivo do cofre.".to_string())?;
    let key = material.to_database_key()?;
    Database::open(&mut file, key).map_err(|e| map_open_error(&e))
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
pub fn save_session(session: &mut Session, backup_before_save: bool) -> Result<(), String> {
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
        db_ref
            .save(&mut buffer, key)
            .map_err(|_| "Falha ao serializar o cofre. Nenhuma alteração foi gravada.".to_string())?;
    }
    atomic_write(&session.path, &buffer)?;
    session.dirty = false;
    session.last_saved = Some(
        chrono::Local::now().format("%Y-%m-%dT%H:%M:%S").to_string(),
    );
    Ok(())
}

fn vault_info_of(session: &Session) -> VaultInfo {
    let (version, entries, groups, name) = match &session.db {
        Some(db) => (
            version_label(&db.config.version),
            db.num_entries(),
            db.num_groups(),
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
    }
}

fn remember_vault(app: &tauri::AppHandle, path: &Path) {
    let mut settings = load_settings(app);
    settings.last_vault_path = Some(path.to_string_lossy().to_string());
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
    if password.is_empty() && keyfile_path.as_deref().map_or(true, |p| p.trim().is_empty()) {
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
    db.meta.generator = Some("KeyPassXD 0.1.0".to_string());
    db.root_mut().name = name.trim().to_string();
    db.meta.master_key_changed = Some(NaiveDateTime::default());

    let mut session = Session {
        path: path_buf.clone(),
        key: material,
        db: Some(db),
        dirty: true,
        last_saved: None,
    };
    save_session(&mut session, false)?;
    let info = vault_info_of(&session);

    let mut guard = state.session.lock().map_err(|_| "Erro interno de estado.".to_string())?;
    *guard = Some(session);
    drop(guard);
    remember_vault(&app, &path_buf);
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
    let mut session = Session {
        path: path_buf.clone(),
        key: material,
        db: Some(db),
        dirty: false,
        last_saved: None,
    };
    session.last_saved = file_modified_label(&path_buf);
    let info = vault_info_of(&session);
    let mut guard = state.session.lock().map_err(|_| "Erro interno de estado.".to_string())?;
    *guard = Some(session);
    drop(guard);
    remember_vault(&app, &path_buf);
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
        _ => home_dir().ok_or_else(|| {
            "Não foi possível localizar o diretório home do usuário.".to_string()
        })?,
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
        .or_else(|| std::env::var_os("USERPROFILE").filter(|v| !v.is_empty()).map(PathBuf::from))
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

#[tauri::command]
pub fn vault_lock(state: tauri::State<'_, AppState>) -> Result<(), String> {
    state.with_session(|session| {
        session.db = None;
        session.dirty = false;
        Ok(())
    })
}

#[tauri::command]
pub fn vault_unlock(
    state: tauri::State<'_, AppState>,
    password: String,
) -> Result<VaultInfo, String> {
    let mut guard = state.session.lock().map_err(|_| "Erro interno de estado.".to_string())?;
    let session = guard
        .as_mut()
        .ok_or_else(|| "Nenhum cofre aberto.".to_string())?;
    if !session.is_locked() {
        return Ok(vault_info_of(session));
    }
    if !session.key.verify_password(&password) {
        return Err("Senha incorreta. O cofre permanece bloqueado.".to_string());
    }
    let db = open_database_at(&session.path, &session.key)?;
    session.db = Some(db);
    session.dirty = false;
    session.last_saved = file_modified_label(&session.path);
    Ok(vault_info_of(session))
}

#[tauri::command]
pub fn vault_close(state: tauri::State<'_, AppState>) -> Result<(), String> {
    let mut guard = state.session.lock().map_err(|_| "Erro interno de estado.".to_string())?;
    *guard = None;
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
    let guard = state.session.lock().map_err(|_| "Erro interno de estado.".to_string())?;
    match guard.as_ref() {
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
            weak: analysis.weak.len().min(usize::MAX),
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
    let info = state.with_session(|session| {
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
        let final_keyfile = if remove_keyfile {
            None
        } else {
            match &new_keyfile_path {
                Some(p) if !p.trim().is_empty() => Some(read_keyfile(Path::new(p))?),
                _ => session.key.keyfile.clone(),
            }
        };
        if final_password.is_empty() && final_keyfile.is_none() {
            return Err("O cofre precisa de senha mestra ou arquivo-chave.".to_string());
        }
        let new_material = KeyMaterial {
            password: final_password,
            keyfile: final_keyfile,
        };
        new_material.to_database_key()?;

        // Grava com a nova chave num buffer e promove atomicamente; só então
        // troca o material em memória. Se algo falhar, nada muda.
        let mut buffer: Vec<u8> = Vec::new();
        {
            let db = session.db()?;
            serialize_database(db, &new_material, &mut buffer)?;
        }
        atomic_write(&session.path, &buffer)?;
        session.key = new_material;
        session.dirty = false;
        session.last_saved = Some(chrono::Local::now().format("%Y-%m-%dT%H:%M:%S").to_string());
        let _ = settings.backup_before_save;
        Ok(vault_info_of(session))
    })?;
    Ok(info)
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
