//! Controle de acesso por aplicação para o Secret Service.
//! A identidade do cliente D-Bus (bus name + uid) é usada, não apenas o nome
//! do processo informado pelo próprio cliente.

use std::collections::HashMap;
use std::sync::Mutex;

/// Permissão concedida a um aplicativo cliente.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppPermission {
    pub client_id: String,   // identificação real do cliente (ex.: nome único do barramento)
    pub client_name: String, // nome amigável informado (não é fonte de verdade)
    pub approved: bool,
    pub approved_at: Option<std::time::SystemTime>,
}

pub struct PermissionStore {
    permissions: Mutex<HashMap<String, AppPermission>>,
}

impl PermissionStore {
    pub fn new() -> Self {
        Self {
            permissions: Mutex::new(HashMap::new()),
        }
    }

    pub fn grant(&self, client_id: &str, client_name: &str) {
        self.permissions.lock().unwrap().insert(client_id.to_string(), AppPermission {
            client_id: client_id.to_string(),
            client_name: client_name.to_string(),
            approved: true,
            approved_at: Some(std::time::SystemTime::now()),
        });
    }

    pub fn revoke(&self, client_id: &str) -> bool {
        self.permissions.lock().unwrap().remove(client_id).is_some()
    }

    pub fn is_approved(&self, client_id: &str) -> bool {
        self.permissions.lock().unwrap().get(client_id)
            .map(|p| p.approved)
            .unwrap_or(false)
    }

    pub fn client_name(&self, client_id: &str) -> Option<String> {
        self.permissions.lock().unwrap().get(client_id).map(|p| p.client_name.clone())
    }

    pub fn clear_all(&self) {
        self.permissions.lock().unwrap().clear();
    }

    pub fn authorized_count(&self) -> usize {
        self.permissions.lock().unwrap().len()
    }

    pub fn list(&self) -> Vec<AppPermission> {
        self.permissions.lock().unwrap().values().cloned().collect()
    }
}
