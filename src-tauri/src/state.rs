//! Estado global do aplicativo: sessão do cofre aberto e configurações locais.
//!
//! Regras de segurança:
//! - A senha mestra e o conteúdo do arquivo-chave ficam apenas em memória
//!   (`Zeroizing`), nunca em disco e nunca são enviados ao frontend.
//! - "Bloquear" descarta o `Database` descriptografado da memória, mantendo
//!   somente o material de chave para reabrir o arquivo mediante confirmação
//!   da senha mestra no desbloqueio. "Fechar" descarta tudo.
//! - O *caminho* do arquivo-chave (impressão digital do local, não do
//!   conteúdo) é preservado durante o bloqueio para que o desbloqueio possa
//!   reler os bytes do disco. Isso não é atalho de autenticação: sem a senha
//!   mestra (ou sem o arquivo-chave na hora H) o cofre não abre.

use std::collections::HashMap;
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use keepass::{Database, DatabaseKey};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use zeroize::Zeroizing;

/// Material de chave da sessão (somente memória).
pub struct KeyMaterial {
    pub password: Zeroizing<String>,
    pub keyfile: Option<Zeroizing<Vec<u8>>>,
}

/// Impressão digital curta (16 hex de SHA-256) do conteúdo de um arquivo-chave.
/// Não é segredo: serve só para a UI mostrar que o cofre exige o 2º fator.
pub fn keyfile_fingerprint(bytes: &[u8]) -> String {
    let hex: String = Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    hex.chars().take(16).collect()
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

/// Sessão de um cofre aberto. Cada cofre possui um identificador interno
/// único (`id`) que permite operar sobre ele independentemente dos demais.
pub struct VaultSession {
    /// Identificador interno único (UUID). Usado para direcionar comandos
    /// a um cofre específico quando vários estão abertos.
    pub id: String,
    pub path: PathBuf,
    pub key: KeyMaterial,
    /// `None` enquanto o cofre está bloqueado.
    pub db: Option<Database>,
    pub dirty: bool,
    pub last_saved: Option<String>,
    /// SHA-256 (hex) do arquivo em disco na abertura/no último salvamento.
    pub file_fingerprint: Option<String>,
    /// Tentativas falhas de desbloqueio rápido (PIN) nesta sessão bloqueada.
    pub quick_failures: u32,
    /// Caminho do arquivo-chave usado por este cofre.
    ///
    /// Mantido durante o bloqueio de propósito: um caminho não é segredo, e é
    /// ele que permite ao desbloqueio reler os bytes do disco. Os próprios
    /// bytes continuam sendo zeroizados no bloqueio (`KeyMaterial` vazio).
    pub keyfile_path: Option<PathBuf>,
    /// Impressão digital curta do arquivo-chave, preservada com a sessão
    /// bloqueada para a UI continuar sinalizando que o cofre usa 2º fator.
    pub keyfile_fingerprint: Option<String>,
}

impl VaultSession {
    /// Grava o material de chave da sessão e sincroniza os metadados não
    /// sensíveis do arquivo-chave (caminho lembrado + impressão digital).
    ///
    /// `keyfile_path` é o caminho que passa a valer para este cofre: `None`
    /// quando não há arquivo-chave (ex.: remoção nas credenciais).
    pub fn set_key_material(&mut self, material: KeyMaterial, keyfile_path: Option<PathBuf>) {
        self.keyfile_fingerprint = material
            .keyfile
            .as_ref()
            .map(|bytes| keyfile_fingerprint(bytes.as_slice()));
        self.keyfile_path = keyfile_path;
        self.key = material;
    }
}

impl VaultSession {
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

/// Estado gerenciado pelo Tauri. Suporta múltiplos cofres abertos
/// simultaneamente, cada um com sessão e estado de bloqueio independentes.
pub struct AppState {
    pub sessions: Mutex<HashMap<String, VaultSession>>,
    /// ID do cofre atualmente ativo na UI (operações sem `vault_id` alvo
    /// este cofre, preservando compatibilidade com comandos existentes).
    pub active_vault_id: Mutex<Option<String>>,
}

impl Default for AppState {
    fn default() -> Self {
        Self {
            sessions: Mutex::new(HashMap::new()),
            active_vault_id: Mutex::new(None),
        }
    }
}

/// Alias de compatibilidade: `Session` aponta para `VaultSession`.
/// Comandos existentes que referenciam `Session` como tipo continuam
/// funcionando (apenas sobre o cofre ativo).
pub type Session = VaultSession;

impl AppState {
    /// Opera sobre o cofre ativo (compatibilidade com comandos existentes).
    pub fn with_session<R>(
        &self,
        f: impl FnOnce(&mut VaultSession) -> Result<R, String>,
    ) -> Result<R, String> {
        let mut guard = self
            .sessions
            .lock()
            .map_err(|_| "Erro interno de estado.".to_string())?;
        let active_id = self
            .active_vault_id
            .lock()
            .map_err(|_| "Erro interno de estado.".to_string())?;
        let id = active_id
            .as_ref()
            .ok_or_else(|| "Nenhum cofre ativo. Abra ou selecione um cofre.".to_string())?;
        let session = guard
            .get_mut(id)
            .ok_or_else(|| "Cofre ativo não encontrado na sessão.".to_string())?;
        f(session)
    }

    /// Opera sobre um cofre específico pelo seu `id`.
    pub fn with_session_by_id<R>(
        &self,
        vault_id: &str,
        f: impl FnOnce(&mut VaultSession) -> Result<R, String>,
    ) -> Result<R, String> {
        let mut guard = self
            .sessions
            .lock()
            .map_err(|_| "Erro interno de estado.".to_string())?;
        let session = guard
            .get_mut(vault_id)
            .ok_or_else(|| format!("Cofre '{vault_id}' não encontrado."))?;
        f(session)
    }

    /// Operação de leitura sobre um cofre específico pelo `id`.
    pub fn with_session_by_id_ref<R>(
        &self,
        vault_id: &str,
        f: impl FnOnce(&VaultSession) -> Result<R, String>,
    ) -> Result<R, String> {
        let guard = self
            .sessions
            .lock()
            .map_err(|_| "Erro interno de estado.".to_string())?;
        let session = guard
            .get(vault_id)
            .ok_or_else(|| format!("Cofre '{vault_id}' não encontrado."))?;
        f(session)
    }

    /// Lista os IDs dos cofres atualmente abertos.
    pub fn list_open_vault_ids(&self) -> Vec<String> {
        let guard = self
            .sessions
            .lock()
            .map_err(|_| "Erro interno de estado.".to_string())
            .unwrap();
        guard.keys().cloned().collect()
    }

    /// Retorna o ID do cofre ativo, se houver.
    pub fn active_id(&self) -> Option<String> {
        self.active_vault_id
            .lock()
            .map(|g| g.clone())
            .unwrap_or(None)
    }

    /// Define o cofre ativo. Retorna erro se o `vault_id` não estiver aberto.
    pub fn set_active(&self, vault_id: &str) -> Result<(), String> {
        let guard = self
            .sessions
            .lock()
            .map_err(|_| "Erro interno de estado.".to_string())?;
        if !guard.contains_key(vault_id) {
            return Err(format!("Cofre '{vault_id}' não está aberto."));
        }
        drop(guard);
        let mut active = self
            .active_vault_id
            .lock()
            .map_err(|_| "Erro interno de estado.".to_string())?;
        *active = Some(vault_id.to_string());
        Ok(())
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
    /// Último arquivo-chave usado com `last_vault_path`. Guarda apenas o
    /// caminho (nenhum conteúdo de segredo) para pré-preencher a tela de
    /// abertura de cofres com 2º fator.
    pub last_keyfile_path: Option<String>,
    /// Pasta onde ficam os arquivos .kdbx do usuário (sem segredos).
    pub vaults_dir: Option<String>,
    pub backup_history: Vec<BackupRecord>,
    /// Fechar a janela minimiza para a bandeja (tray) em vez de sair.
    pub close_to_tray: bool,
    /// Tema da interface: sempre "dark" (monocromático sobre preto + ASCII).
    /// Valores legados ("light"/"system") são normalizados em `sanitized`.
    pub theme: String,
    /// Espelho não sensível de que existe PIN rápido no keyring para o
    /// último cofre (a fonte de verdade é o próprio keyring do SO).
    pub quick_unlock_enabled: bool,
    /// Fase 1 — integrações nativas.
    /// SSH Agent habilitado.
    pub ssh_agent_enabled: bool,
    /// Exigir confirmação antes de carregar chave SSH.
    pub ssh_confirm_on_load: bool,
    /// Exigir confirmação para cada uso (assinatura) da chave SSH.
    pub ssh_confirm_on_use: bool,
    /// Segundos de uso sem confirmação após carregar.
    pub ssh_allow_unconfirmed_secs: u64,
    /// Exigir senha mestra para operações sensíveis de SSH.
    pub ssh_require_master_password: bool,
    /// Secreto Service (Linux) habilitado.
    pub secret_service_enabled: bool,
    /// Iniciar o serviço Secret Service automaticamente.
    pub secret_service_auto_start: bool,
    /// Exigir aprovação para cada acesso ao segredo.
    pub secret_service_require_approval: bool,
    /// Hardware keys habilitadas.
    pub hardware_keys_enabled: bool,
    /// Exigir dispositivo físico para desbloquear o cofre.
    pub hardware_keys_required: bool,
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
            last_keyfile_path: None,
            vaults_dir: None,
            backup_history: Vec::new(),
            close_to_tray: false,
            theme: "dark".to_string(),
            quick_unlock_enabled: false,
            // Fase 1 — padrões seguros (desligado até o usuário ativar).
            ssh_agent_enabled: false,
            ssh_confirm_on_load: true,
            ssh_confirm_on_use: false,
            ssh_allow_unconfirmed_secs: 300,
            ssh_require_master_password: true,
            secret_service_enabled: false,
            secret_service_auto_start: false,
            secret_service_require_approval: true,
            hardware_keys_enabled: false,
            hardware_keys_required: false,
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
        // Tema único escuro: qualquer valor legado vira "dark".
        if self.theme != "dark" {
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
        if let Some(d) = &self.last_keyfile_path {
            if d.trim().is_empty() {
                self.last_keyfile_path = None;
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
