//! Estado global do aplicativo: sessão do cofre aberto e configurações locais.
//!
//! Regras de segurança:
//! - A senha mestra e o conteúdo do arquivo-chave ficam apenas em memória
//!   (`Zeroizing`), nunca em disco e nunca são enviados ao frontend.
//! - "Bloquear" descarta o `Database` descriptografado da memória, mantendo
//!   somente o material de chave para reabrir o arquivo mediante confirmação
//!   da senha mestra no desbloqueio. "Fechar" descarta tudo.

use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use keepass::{Database, DatabaseKey};
use serde::{Deserialize, Serialize};
use zeroize::Zeroizing;

/// Material de chave da sessão (somente memória).
pub struct KeyMaterial {
    pub password: Zeroizing<String>,
    pub keyfile: Option<Zeroizing<Vec<u8>>>,
}

impl KeyMaterial {
    pub fn to_database_key(&self) -> Result<DatabaseKey, String> {
        // Senha vazia NÃO entra na chave composta (cofres só com arquivo-chave).
        let mut key = DatabaseKey::new();
        if !self.password.is_empty() {
            key = key.with_password(&self.password);
        }
        if let Some(bytes) = &self.keyfile {
            let mut cursor = Cursor::new((**bytes).clone());
            key = key
                .with_keyfile(&mut cursor)
                .map_err(|_| "Arquivo-chave inválido ou ilegível.".to_string())?;
        }
        Ok(key)
    }

    pub fn verify_password(&self, candidate: &str) -> bool {
        // Comparação em tempo (aproximadamente) constante sobre os bytes.
        let a = self.password.as_bytes();
        let b = candidate.as_bytes();
        if a.len() != b.len() {
            return false;
        }
        let mut diff: u8 = 0;
        for (x, y) in a.iter().zip(b.iter()) {
            diff |= x ^ y;
        }
        diff == 0
    }
}

/// Sessão de um cofre abierto.
pub struct Session {
    pub path: PathBuf,
    pub key: KeyMaterial,
    /// `None` enquanto o cofre está bloqueado.
    pub db: Option<Database>,
    pub dirty: bool,
    pub last_saved: Option<String>,
    /// SHA-256 (hex) do arquivo em disco na abertura/no último salvamento.
    /// `None` = cofre novo ainda não gravado (ou arquivo desconhecido).
    /// Permite recusar salvar se outro programa/dispositivo alterou o
    /// `.kdbx` enquanto ele estava aberto (ver `vault::save_session`).
    pub file_fingerprint: Option<String>,
    /// Tentativas falhas de desbloqueio rápido (PIN) nesta sessão bloqueada.
    pub quick_failures: u32,
}

impl Session {
    pub fn db(&self) -> Result<&Database, String> {
        self.db
            .as_ref()
            .ok_or_else(|| "O cofre está bloqueado. Desbloqueie para continuar.".to_string())
    }
    pub fn db_mut(&mut self) -> Result<&mut Database, String> {
        self.db
            .as_mut()
            .ok_or_else(|| "O cofre está bloqueado. Desbloqueie para continuar.".to_string())
    }
    pub fn is_locked(&self) -> bool {
        self.db.is_none()
    }
}

/// Estado gerenciado pelo Tauri.
pub struct AppState {
    pub session: Mutex<Option<Session>>,
}

impl Default for AppState {
    fn default() -> Self {
        Self {
            session: Mutex::new(None),
        }
    }
}

impl AppState {
    pub fn with_session<R>(
        &self,
        f: impl FnOnce(&mut Session) -> Result<R, String>,
    ) -> Result<R, String> {
        let mut guard = self
            .session
            .lock()
            .map_err(|_| "Erro interno de estado.".to_string())?;
        let session = guard
            .as_mut()
            .ok_or_else(|| "Nenhum cofre aberto.".to_string())?;
        f(session)
    }
}

/// Registro (não sensível) de um backup criado.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BackupRecord {
    pub path: String,
    pub created_at: String,
    pub size: u64,
    pub kind: String, // "manual" | "auto" | "pre-restore"
}

/// Configurações do aplicativo (nunca contém segredos).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// Bloquear automaticamente após N minutos de inatividade (0 = nunca).
    pub auto_lock_minutes: u64,
    /// Limpar a área de transferência N segundos após copiar (0 = nunca).
    pub clipboard_clear_seconds: u64,
    /// Bloquear ao minimizar a janela.
    pub lock_on_minimize: bool,
    /// Bloquear ao perder o foco da janela.
    pub lock_on_focus_lost: bool,
    /// Salvar automaticamente após cada alteração.
    pub autosave: bool,
    /// Senhas sempre começam ocultas na interface (padrão seguro).
    pub hide_passwords_default: bool,
    /// Guardar cópia `.bak` do arquivo antes de sobrescrever.
    pub backup_before_save: bool,
    /// Backup automático ao abrir/salvar.
    pub backup_auto_enabled: bool,
    pub backup_auto_freq_hours: u64,
    pub backup_auto_max: usize,
    pub backup_dir: Option<String>,
    /// Escala da interface aplicada via CSS ("90" | "100" | "110" | "120").
    pub ui_scale: String,
    pub sidebar_collapsed: bool,
    /// Manter histórico temporário (em memória) do gerador de senhas.
    pub generator_history: bool,
    pub last_vault_path: Option<String>,
    /// Pasta onde ficam os arquivos .kdbx do usuário (sem segredos).
    pub vaults_dir: Option<String>,
    pub backup_history: Vec<BackupRecord>,
    /// Fechar a janela minimiza para a bandeja (tray) em vez de sair.
    pub close_to_tray: bool,
    /// Tema da interface: "dark" | "light" | "system".
    pub theme: String,
    /// Espelho não sensível de que existe PIN rápido no keyring para o
    /// último cofre (a fonte de verdade é o próprio keyring do SO).
    pub quick_unlock_enabled: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            // Instalação nova já nasce com bloqueio automático em 5 min
            // (quem salvou 0 explicitamente mantém 0 = nunca).
            auto_lock_minutes: 5,
            clipboard_clear_seconds: 30,
            lock_on_minimize: false,
            lock_on_focus_lost: false,
            autosave: true,
            hide_passwords_default: true,
            backup_before_save: true,
            backup_auto_enabled: false,
            backup_auto_freq_hours: 24,
            backup_auto_max: 5,
            backup_dir: None,
            ui_scale: "100".to_string(),
            sidebar_collapsed: false,
            generator_history: true,
            last_vault_path: None,
            vaults_dir: None,
            backup_history: Vec::new(),
            close_to_tray: false,
            theme: "dark".to_string(),
            quick_unlock_enabled: false,
        }
    }
}

impl Settings {
    pub fn sanitized(mut self) -> Self {
        if self.auto_lock_minutes > 24 * 60 {
            self.auto_lock_minutes = 24 * 60;
        }
        if self.clipboard_clear_seconds > 3600 {
            self.clipboard_clear_seconds = 3600;
        }
        if self.backup_auto_freq_hours == 0 || self.backup_auto_freq_hours > 24 * 30 {
            self.backup_auto_freq_hours = 24;
        }
        if self.backup_auto_max == 0 {
            self.backup_auto_max = 5;
        }
        if self.backup_auto_max > 100 {
            self.backup_auto_max = 100;
        }
        if !["90", "100", "110", "120"].contains(&self.ui_scale.as_str()) {
            self.ui_scale = "100".to_string();
        }
        if !["dark", "light", "system"].contains(&self.theme.as_str()) {
            self.theme = "dark".to_string();
        }
        if self.backup_history.len() > 100 {
            self.backup_history.truncate(100);
        }
        // Nunca persistir paths vazios como diretório de backup.
        if let Some(d) = &self.backup_dir {
            if d.trim().is_empty() {
                self.backup_dir = None;
            }
        }
        if let Some(d) = &self.vaults_dir {
            if d.trim().is_empty() {
                self.vaults_dir = None;
            }
        }
        self
    }
}

fn settings_path(app: &tauri::AppHandle) -> Result<PathBuf, String> {
    use tauri::Manager;
    let dir = app
        .path()
        .app_config_dir()
        .map_err(|_| "Não foi possível localizar o diretório de configuração.".to_string())?;
    std::fs::create_dir_all(&dir)
        .map_err(|_| "Não foi possível criar o diretório de configuração.".to_string())?;
    Ok(dir.join("settings.json"))
}

pub const MAX_KEYFILE_BYTES: u64 = 16 * 1024 * 1024;

pub fn read_keyfile(path: &Path) -> Result<Vec<u8>, String> {
    let meta = std::fs::metadata(path)
        .map_err(|_| "Não foi possível ler o arquivo-chave selecionado.".to_string())?;
    if meta.len() > MAX_KEYFILE_BYTES {
        return Err("Arquivo-chave maior que 16 MiB.".to_string());
    }
    let bytes = std::fs::read(path)
        .map_err(|_| "Não foi possível ler o arquivo-chave selecionado.".to_string())?;
    if bytes.len() as u64 > MAX_KEYFILE_BYTES {
        return Err("Arquivo-chave maior que 16 MiB.".to_string());
    }
    Ok(bytes)
}

pub fn load_settings(app: &tauri::AppHandle) -> Settings {
    match settings_path(app) {
        Ok(path) => match std::fs::read_to_string(&path) {
            Ok(text) => serde_json::from_str::<Settings>(&text)
                .map(Settings::sanitized)
                .unwrap_or_default(),
            Err(_) => Settings::default(),
        },
        Err(_) => Settings::default(),
    }
}

pub fn store_settings(app: &tauri::AppHandle, settings: &Settings) -> Result<(), String> {
    let path = settings_path(app)?;
    let text = serde_json::to_string_pretty(settings)
        .map_err(|_| "Erro ao serializar configurações.".to_string())?;
    // Escrita simples: configurações não contêm segredos. Ainda assim usamos
    // arquivo temporário + rename para não corromper em caso de interrupção.
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, text)
        .map_err(|_| "Não foi possível salvar as configurações.".to_string())?;
    std::fs::rename(&tmp, &path)
        .map_err(|_| "Não foi possível salvar as configurações.".to_string())?;
    Ok(())
}

#[tauri::command]
pub fn settings_get(app: tauri::AppHandle) -> Settings {
    load_settings(&app)
}

#[tauri::command]
pub fn settings_update(app: tauri::AppHandle, settings: Settings) -> Result<Settings, String> {
    let settings = settings.sanitized();
    store_settings(&app, &settings)?;
    Ok(settings)
}
