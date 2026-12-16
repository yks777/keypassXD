//! Módulo SSH Agent: inicialização, ciclo de vida e orquestração.
//! Aberto apenas quando a feature `ssh-agent` está habilitada.

use std::collections::HashMap;
use std::sync::Mutex;

use crate::integrations::ssh::agent::{SshAgentClient, AgentIdentity};
use crate::integrations::security::{AuthorizationDecision, SecretBytes};
use crate::integrations::IntegrationStatus;
use zeroize::Zeroizing;

mod agent;
pub mod authorization;
mod errors;
pub mod import;
pub mod keys;

pub use authorization::{SshPolicy, Authorization};
pub use errors::SshError;
pub use keys::{SshKeyMetadata, SshKeyResult, apply_ssh_to_entry_mut, get_private_key, import_ssh_key, generate_ssh_key, list_ssh_keys, metadata_of};

/// Chave carregada no agente (metadados não sensíveis).
#[derive(Debug, Clone)]
pub struct LoadedSshKey {
    pub fingerprint: String,
    pub comment: String,
    pub algorithm: String,
    pub loaded_at: std::time::SystemTime,
    pub lifetime_secs: Option<u64>,
}

/// Estado da integração SSH Agent.
pub struct SshIntegration {
    pub status: IntegrationStatus,
    pub agent_available: bool,
    pub socket_path: Option<String>,
    pub loaded_keys: Mutex<HashMap<String, LoadedSshKey>>, // fingerprint -> info
    pub client: Mutex<Option<SshAgentClient>>,
}

impl Default for SshIntegration {
    fn default() -> Self {
        Self {
            status: IntegrationStatus::Disabled,
            agent_available: false,
            socket_path: None,
            loaded_keys: Mutex::new(HashMap::new()),
            client: Mutex::new(None),
        }
    }
}

impl SshIntegration {
    pub fn new() -> Self {
        let mut this = Self::default();
        this.detect_agent();
        this
    }

    fn detect_agent(&mut self) {
        if let Some(path) = crate::integrations::ssh::agent::socket_path() {
            self.socket_path = Some(path.clone());
            self.agent_available = true;
            self.status = IntegrationStatus::Available;
        } else {
            self.agent_available = false;
            self.status = IntegrationStatus::Unavailable;
        }
    }

    pub fn enable(&mut self) -> Result<(), SshError> {
        if !self.agent_available {
            return Err(SshError::AgentUnavailable);
        }
        self.status = IntegrationStatus::Enabled;
        Ok(())
    }

    pub fn disable(&mut self) {
        self.status = IntegrationStatus::Disabled;
        let _ = self.client.lock().unwrap().take();
        self.loaded_keys.lock().unwrap().clear();
    }

    pub fn connect_client(&self) -> Result<SshAgentClient, SshError> {
        SshAgentClient::connect()
    }

    pub fn list_agent_identities(&self) -> Result<Vec<AgentIdentity>, SshError> {
        let mut client = self.connect_client()?;
        client.list_identities()
    }

    pub fn record_loaded_key(&self, fingerprint: String, comment: String, algorithm: String, lifetime_secs: Option<u64>) {
        let mut keys = self.loaded_keys.lock().unwrap();
        keys.insert(fingerprint.clone(), LoadedSshKey {
            fingerprint,
            comment,
            algorithm,
            loaded_at: std::time::SystemTime::now(),
            lifetime_secs,
        });
    }

    pub fn remove_loaded_key(&self, fingerprint: &str) {
        self.loaded_keys.lock().unwrap().remove(fingerprint);
    }

    pub fn clear_loaded_keys(&self) {
        self.loaded_keys.lock().unwrap().clear();
    }

    pub fn loaded_keys_list(&self) -> Vec<LoadedSshKey> {
        self.loaded_keys.lock().unwrap().values().cloned().collect()
    }

    /// Remove chaves cujo tempo de vida expirou.
    pub fn reap_expired(&self) {
        let now = std::time::SystemTime::now();
        let mut keys = self.loaded_keys.lock().unwrap();
        keys.retain(|_, k| match k.lifetime_secs {
            Some(lt) => {
                now.duration_since(k.loaded_at)
                    .map(|d| d.as_secs() < lt)
                    .unwrap_or(true)
            }
            None => true,
        });
    }
}

/// Material privado de uma chave SSH (somente memória, autozera).
pub struct SshPrivateMaterial {
    pub private_key_pem: SecretBytes,
    pub public_key_pem: SecretBytes,
}

impl SshPrivateMaterial {
    pub fn new(private_key_pem: String, public_key_pem: String) -> Self {
        Self {
            private_key_pem: Zeroizing::new(private_key_pem.into_bytes()),
            public_key_pem: Zeroizing::new(public_key_pem.into_bytes()),
        }
    }
}
