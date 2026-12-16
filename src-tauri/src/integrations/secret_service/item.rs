//! Item de segredo do Secret Service.
//! Mapeia um item do cofre KDBX para um item Secret Service.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::SystemTime;

/// Item de credencial exposto pelo Secret Service.
pub struct SecretItem {
    pub id: String,
    pub attributes: Mutex<HashMap<String, String>>,
    pub content_type: Mutex<String>,
    /// Segredo criptografado (somente descriptografado sob demanda).
    pub secret: Mutex<Option<Vec<u8>>>,
    pub created_at: SystemTime,
    pub modified_at: Mutex<SystemTime>,
}

impl SecretItem {
    pub fn new(id: &str) -> Self {
        let now = SystemTime::now();
        Self {
            id: id.to_string(),
            attributes: Mutex::new(HashMap::new()),
            content_type: Mutex::new("text/plain".to_string()),
            secret: Mutex::new(None),
            created_at: now,
            modified_at: Mutex::new(now),
        }
    }

    pub fn set_attribute(&self, key: &str, value: &str) {
        self.attributes.lock().unwrap().insert(key.to_string(), value.to_string());
    }

    pub fn attribute(&self, key: &str) -> Option<String> {
        self.attributes.lock().unwrap().get(key).cloned()
    }

    pub fn set_secret(&self, secret: Vec<u8>) {
        *self.secret.lock().unwrap() = Some(secret);
        *self.modified_at.lock().unwrap() = SystemTime::now();
    }

    pub fn take_secret(&self) -> Option<Vec<u8>> {
        self.secret.lock().unwrap().take()
    }
}
