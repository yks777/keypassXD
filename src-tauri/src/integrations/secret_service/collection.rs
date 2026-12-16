//! Gerenciamento de coleções Secret Service.
//! Uma coleção é mapeada para o cofre KDBX desbloqueado (ou uma coleção configurada).

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::SystemTime;

use crate::integrations::secret_service::item::SecretItem;

/// Handle de uma coleção (mantido pelo serviço).
#[derive(Debug, Clone)]
pub struct CollectionHandle {
    pub object_path: String,
    pub name: String,
    pub locked: bool,
    pub item_count: usize,
}

/// Coleção de segredos.
pub struct Collection {
    pub object_path: String,
    pub name: String,
    pub locked: Mutex<bool>,
    pub items: Mutex<HashMap<String, Arc<SecretItem>>>,
    pub created_at: SystemTime,
}

impl Collection {
    pub fn new(object_path: &str, name: &str) -> Self {
        Self {
            object_path: object_path.to_string(),
            name: name.to_string(),
            locked: Mutex::new(true),
            items: Mutex::new(HashMap::new()),
            created_at: SystemTime::now(),
        }
    }

    pub fn set_locked(&self, locked: bool) {
        *self.locked.lock().unwrap() = locked;
    }

    pub fn is_locked(&self) -> bool {
        *self.locked.lock().unwrap()
    }

    pub fn item_count(&self) -> usize {
        self.items.lock().unwrap().len()
    }

    pub fn list_items(&self) -> Vec<Arc<SecretItem>> {
        self.items.lock().unwrap().values().cloned().collect()
    }

    pub fn get_item(&self, item_id: &str) -> Option<Arc<SecretItem>> {
        self.items.lock().unwrap().get(item_id).cloned()
    }

    pub fn add_item(&self, item: Arc<SecretItem>) {
        self.items.lock().unwrap().insert(item.id.clone(), item);
    }

    pub fn remove_item(&self, item_id: &str) -> Option<Arc<SecretItem>> {
        self.items.lock().unwrap().remove(item_id)
    }
}
