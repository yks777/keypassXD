//! Serviço D-Bus do Secret Service (especificação freedesktop).
//! Aberto apenas quando a feature `secret-service` está habilitada.
//! Disponível somente no Linux.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::SystemTime;

use zbus::Connection;

use crate::integrations::secret_service::errors::SecretServiceError;
use crate::integrations::security::AuthorizationDecision;
use crate::integrations::IntegrationStatus;

use super::{collection::Collection, item::SecretItem, permissions::{AppPermission, PermissionStore}, prompt::PromptManager, session::SessionManager};

/// Nome D-Bus do serviço Secret Service.
pub const DBUS_SERVICE_NAME: &str = "org.freedesktop.secrets";
/// Caminho do objeto de serviço.
pub const DBUS_SERVICE_PATH: &str = "/org/freedesktop/secrets";

/// Estado do serviço Secret Service.
pub struct SecretService {
    pub status: IntegrationStatus,
    pub connection: Mutex<Option<zbus::Connection>>,
    pub collections: Mutex<HashMap<String, Arc<Collection>>>,
    pub sessions: Mutex<SessionManager>,
    pub permissions: Mutex<PermissionStore>,
    pub prompts: Mutex<PromptManager>,
    pub vault_locked: bool,
}

impl Default for SecretService {
    fn default() -> Self {
        Self {
            status: IntegrationStatus::Disabled,
            connection: Mutex::new(None),
            collections: Mutex::new(HashMap::new()),
            sessions: Mutex::new(SessionManager::new()),
            permissions: Mutex::new(PermissionStore::new()),
            prompts: Mutex::new(PromptManager::new()),
            vault_locked: true,
        }
    }
}

impl SecretService {
    pub fn new() -> Self {
        Self::default()
    }

    /// Inicia a conexão D-Bus e registra o nome do serviço (Linux).
    pub fn start(&mut self) -> Result<(), SecretServiceError> {
        #[cfg(not(target_os = "linux"))]
        {
            return Err(SecretServiceError::DBusUnavailable);
        }
        #[cfg(target_os = "linux")]
        {
            use futures::executor::block_on;
            let conn = block_on(Connection::session())
                .map_err(|e| SecretServiceError::ConnectFailed(e.to_string()))?;
            let _ = block_on(conn.request_name(DBUS_SERVICE_NAME))
                .map_err(|e| SecretServiceError::NameTaken(e.to_string()))?;
            self.connection.lock().unwrap().replace(conn);
            self.status = IntegrationStatus::Enabled;
            Ok(())
        }
    }

    /// Encerra o serviço e libera o nome D-Bus.
    pub fn stop(&mut self) -> Result<(), SecretServiceError> {
        let mut conn_guard = self.connection.lock().unwrap();
        if let Some(conn) = conn_guard.take() {
            let _ = conn.release_name(DBUS_SERVICE_NAME);
        }
        self.status = IntegrationStatus::Disabled;
        Ok(())
    }

    /// Define se o cofre está bloqueado. Quando bloqueado, credenciais não são entregues.
    pub fn set_vault_locked(&mut self, locked: bool) {
        self.vault_locked = locked;
        if locked {
            // Bloqueia todas as coleções e revoga sessões.
            for coll in self.collections.lock().unwrap().values() {
                coll.set_locked(true);
            }
            self.sessions.lock().unwrap().revoke_all();
            self.prompts.lock().unwrap().clear_pending();
        }
    }

    pub fn is_vault_locked(&self) -> bool {
        self.vault_locked
    }

    pub fn collection_count(&self) -> usize {
        self.collections.lock().unwrap().len()
    }

    pub fn authorized_app_count(&self) -> usize {
        self.permissions.lock().unwrap().authorized_count()
    }
}

impl Drop for SecretService {
    fn drop(&mut self) {
        let _ = self.stop();
    }
}

/// Sessão temporária do Secret Service.
#[derive(Debug, Clone)]
pub struct SessionInfo {
    pub id: String,
    pub created_at: SystemTime,
}

/// Resultado de busca de credencial (somente o segredo solicitado).
#[derive(Debug, Clone)]
pub struct SecretLookupResult {
    pub secret: Vec<u8>,
    pub content_type: String,
    pub attributes: HashMap<String, String>,
}
