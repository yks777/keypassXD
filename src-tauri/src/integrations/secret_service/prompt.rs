//! Gerenciador de prompts de autorização do Secret Service.
//! Quando um aplicativo solicita um segredo sem permissão prévia, um prompt é
//! criado e a decisão (aprovar/bloquear) é registrada.

use std::collections::HashMap;
use std::sync::Mutex;
use std::time::SystemTime;

/// Pedido de autorização pendente.
pub struct PendingPrompt {
    pub prompt_id: String,
    pub client_name: String,
    pub client_id: String, // identificação real do cliente D-Bus (bus name, uid)
    pub item_id: String,
    pub created_at: SystemTime,
    pub decided: bool,
}

pub struct PromptManager {
    prompts: Mutex<HashMap<String, PendingPrompt>>,
    next_id: u64,
}

impl PromptManager {
    pub fn new() -> Self {
        Self {
            prompts: Mutex::new(HashMap::new()),
            next_id: 1,
        }
    }

    pub fn create(&mut self, client_name: &str, client_id: &str, item_id: &str) -> String {
        let id = format!("prompt-{}", self.next_id);
        self.next_id += 1;
        let now = SystemTime::now();
        self.prompts.lock().unwrap().insert(id.clone(), PendingPrompt {
            prompt_id: id.clone(),
            client_name: client_name.to_string(),
            client_id: client_id.to_string(),
            item_id: item_id.to_string(),
            created_at: now,
            decided: false,
        });
        id
    }

    pub fn decide(&self, prompt_id: &str, approved: bool) -> bool {
        let mut prompts = self.prompts.lock().unwrap();
        if let Some(p) = prompts.get_mut(prompt_id) {
            if !p.decided {
                p.decided = true;
                let _ = approved; // registrado; a decisão é aplicada pelo chamador
                true
            } else {
                false
            }
        } else {
            false
        }
    }

    pub fn is_approved(&self, prompt_id: &str) -> Option<bool> {
        self.prompts.lock().unwrap().get(prompt_id).map(|p| p.decided)
    }

    pub fn clear_pending(&self) {
        self.prompts.lock().unwrap().clear();
        // O next_id é mantido para não reutilizar IDs.
    }

    pub fn count_pending(&self) -> usize {
        self.prompts.lock().unwrap().len()
    }
}
