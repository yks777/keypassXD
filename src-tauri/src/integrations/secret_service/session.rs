//! Gerenciamento de sessões D-Bus do Secret Service.
//! Sessões são temporárias e são revogadas quando o cofre é bloqueado.

use std::collections::HashMap;
use std::time::SystemTime;

/// Sessão aberta por um aplicativo cliente.
#[derive(Debug, Clone)]
pub struct ClientSession {
    pub id: String,
    pub client_name: String,
    pub created_at: SystemTime,
    pub last_used: SystemTime,
}

pub struct SessionManager {
    sessions: HashMap<String, ClientSession>,
    next_id: u64,
}

impl SessionManager {
    pub fn new() -> Self {
        Self {
            sessions: HashMap::new(),
            next_id: 1,
        }
    }

    pub fn open(&mut self, client_name: &str) -> String {
        let id = format!("session-{}", self.next_id);
        self.next_id += 1;
        let now = SystemTime::now();
        self.sessions.insert(id.clone(), ClientSession {
            id: id.clone(),
            client_name: client_name.to_string(),
            created_at: now,
            last_used: now,
        });
        id
    }

    pub fn close(&mut self, id: &str) -> bool {
        self.sessions.remove(id).is_some()
    }

    pub fn revoke_all(&mut self) {
        self.sessions.clear();
        self.next_id = 1;
    }

    pub fn touch(&mut self, id: &str) -> bool {
        if let Some(s) = self.sessions.get_mut(id) {
            s.last_used = SystemTime::now();
            true
        } else {
            false
        }
    }

    pub fn contains(&self, id: &str) -> bool {
        self.sessions.contains_key(id)
    }

    pub fn client_name(&self, id: &str) -> Option<String> {
        self.sessions.get(id).map(|s| s.client_name.clone())
    }

    pub fn count(&self) -> usize {
        self.sessions.len()
    }
}
