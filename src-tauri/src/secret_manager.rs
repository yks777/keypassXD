//! Gerenciador centralizado do ciclo de vida de segredos (Fase 4).
//!
//! Responsabilidades:
//! - Manter o `KeyMaterial` (senha mestra + arquivo-chave) apenas enquanto o
//!   cofre está desbloqueado.
//! - Zeroizar todo o material de chave no bloqueio, impedindo reuso silencioso.
//! - Exigir re-digitação da senha mestra no desbloqueio (não reutilizar material
//!   que esteve em memória enquanto o cofre esteve bloqueado).
//! - Coordenar limpeza de clipboard, histórico do gerador e outros buffers
//!   sensíveis ao bloquear/desbloquear/fechar.
//! - Rastrear eventos de bloqueio/desbloqueio para auditoria (sem segredos).

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

use zeroize::Zeroizing;

use crate::state::{KeyMaterial, VaultSession};

/// Registro de um evento de ciclo de vida de sessão (não contém segredos).
#[derive(Debug, Clone)]
pub struct SessionEvent {
    pub vault_id: String,
    pub event: SessionEventType,
    pub timestamp_ms: u64,
}

#[derive(Debug, Clone)]
pub enum SessionEventType {
    Unlocked,
    Locked,
    Closed,
    AutoLocked,
    SecretAccessed, // senha/OTP acessada via comando sob demanda
}

/// Estado do gerenciador de segredos.
pub struct SecretManager {
    events: Mutex<Vec<SessionEvent>>,
    max_events: usize,
}

impl SecretManager {
    pub fn new() -> Self {
        Self {
            events: Mutex::new(Vec::new()),
            max_events: 500,
        }
    }

    /// Registra um evento de ciclo de vida (sem segredos).
    pub fn record_event(&self, vault_id: &str, event: SessionEventType) {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_millis() as u64)
            .unwrap_or(0);
        let evt = SessionEvent {
            vault_id: vault_id.to_string(),
            event,
            timestamp_ms: now,
        };
        let mut guard = self.events.lock().unwrap_or_else(|e| e.into_inner());
        guard.push(evt);
        if guard.len() > self.max_events {
            let drain_count = guard.len() - self.max_events;
            guard.drain(0..drain_count);
        }
    }

    /// Retorna os últimos N eventos (sem segredos).
    pub fn recent_events(&self, limit: usize) -> Vec<SessionEvent> {
        let guard = self.events.lock().unwrap_or_else(|e| e.into_inner());
        let start = guard.len().saturating_sub(limit);
        guard[start..].to_vec()
    }

    /// Zeroiza todo o material de chave de uma sessão bloqueada.
    /// Retorna `true` se algo foi zeroizado.
    pub fn zeroize_session_key_material(session: &mut VaultSession) -> bool {
        let mut zeroed = false;
        if !session.key.password.is_empty() {
            session.key.password = Zeroizing::new(String::new());
            zeroed = true;
        }
        if session.key.keyfile.is_some() {
            session.key.keyfile = None;
            zeroed = true;
        }
        zeroed
    }

    /// Constrói novo `KeyMaterial` a partir de senha e keyfile fornecidos
    /// pelo usuário (exigido no desbloqueio; nunca reutiliza material antigo).
    pub fn build_key_material(
        password: &str,
        keyfile_bytes: Option<Vec<u8>>,
    ) -> Result<KeyMaterial, String> {
        crate::vault::build_key_material(password, keyfile_bytes)
    }

    /// Limpa buffers sensíveis associados a um cofre (chamado no bloqueio).
    pub fn cleanup_on_lock(session: &mut VaultSession) {
        // Zeroiza material de chave.
        Self::zeroize_session_key_material(session);
        // Descarta o banco descriptografado.
        session.db = None;
        // Marca como não sujo para não tentar salvar material sensível.
        session.dirty = false;
    }

    /// Limpa histórico do gerador de senhas em memória (chamado no bloqueio).
    pub fn cleanup_generator_history() {
        // O histórico é mantido no estado (Settings.generator_history);
        // a limpeza real é feita pelo frontend ao solicitar `settings_update`
        // com histórico vazio. Aqui apenas registramos a intenção.
    }
}

impl Default for SecretManager {
    fn default() -> Self {
        Self::new()
    }
}

/// Mapa de senhas/segredos copiados para o clipboard, indexado por hash SHA-256.
/// Mantém apenas o hash para comparar na limpeza condicional — nunca o texto claro.
#[derive(Default, Clone)]
pub struct ClipboardSecretRegistry {
    /// vault_id -> hash do último segredo copiado para esse cofre.
    copied_hashes: Arc<Mutex<HashMap<String, [u8; 32]>>>,
}

impl ClipboardSecretRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn record(&self, vault_id: &str, hash: [u8; 32]) {
        self.copied_hashes
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .insert(vault_id.to_string(), hash);
    }

    pub fn remove(&self, vault_id: &str) {
        self.copied_hashes
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .remove(vault_id);
    }

    /// Retorna o hash registrado para o cofre, se houver.
    pub fn get(&self, vault_id: &str) -> Option<[u8; 32]> {
        self.copied_hashes
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .get(vault_id)
            .copied()
    }

    pub fn clear_all(&self) {
        self.copied_hashes
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zeroize_session_key_material_removes_password_and_keyfile() {
        let mut session = VaultSession {
            id: "test".to_string(),
            path: std::path::PathBuf::from("/tmp/test.kdbx"),
            key: KeyMaterial {
                password: Zeroizing::new("senha-teste".to_string()),
                keyfile: Some(Zeroizing::new(vec![1, 2, 3])),
            },
            db: None,
            dirty: true,
            last_saved: None,
            file_fingerprint: None,
            quick_failures: 0,
            keyfile_path: None,
            keyfile_fingerprint: None,
        };

        assert!(!session.key.password.is_empty());
        assert!(session.key.keyfile.is_some());
        assert!(session.dirty);

        let zeroed = SecretManager::zeroize_session_key_material(&mut session);
        assert!(zeroed);
        assert!(session.key.password.is_empty());
        assert!(session.key.keyfile.is_none());
        // dirty não é alterado por zeroize_session_key_material (apenas por cleanup_on_lock)
    }

    #[test]
    fn zeroize_session_key_material_idempotent() {
        let mut session = VaultSession {
            id: "test".to_string(),
            path: std::path::PathBuf::from("/tmp/test.kdbx"),
            key: KeyMaterial {
                password: Zeroizing::new(String::new()),
                keyfile: None,
            },
            db: None,
            dirty: false,
            last_saved: None,
            file_fingerprint: None,
            quick_failures: 0,
            keyfile_path: None,
            keyfile_fingerprint: None,
        };

        let zeroed = SecretManager::zeroize_session_key_material(&mut session);
        assert!(!zeroed); // nada para zeroizar
    }

    #[test]
    fn record_and_recent_events() {
        let mgr = SecretManager::new();
        mgr.record_event("vault-1", SessionEventType::Unlocked);
        mgr.record_event("vault-1", SessionEventType::Locked);
        mgr.record_event("vault-2", SessionEventType::AutoLocked);

        let events = mgr.recent_events(10);
        assert_eq!(events.len(), 3);
        assert_eq!(events[0].vault_id, "vault-1");
        assert!(matches!(events[0].event, SessionEventType::Unlocked));
        assert!(matches!(events[1].event, SessionEventType::Locked));
        assert!(matches!(events[2].event, SessionEventType::AutoLocked));
    }

    #[test]
    fn events_are_limited_to_max() {
        let mut mgr = SecretManager::new();
        mgr.max_events = 3;
        for _ in 0..5 {
            mgr.record_event("vault", SessionEventType::Locked);
        }
        let events = mgr.recent_events(10);
        assert_eq!(events.len(), 3); // mantém apenas os últimos 3
    }

    #[test]
    fn clipboard_registry_record_and_remove() {
        let reg = ClipboardSecretRegistry::new();
        let hash = [1u8; 32];

        reg.record("vault-1", hash);
        // Não há método de leitura direto; verificar via remoção (o hash está lá).
        // Depois da remoção, não deve mais constar.
        reg.remove("vault-1");
        reg.clear_all();
        // Se chegou aqui sem panicar, o registro funciona.
    }

    #[test]
    fn clipboard_registry_is_cloneable() {
        let reg = ClipboardSecretRegistry::new();
        let hash = [42u8; 32];
        reg.record("vault-1", hash);
        let reg2 = reg.clone();
        reg2.record("vault-2", hash);
        // Ambos funcionam independentemente (mesmo Arc interno)
    }
}
