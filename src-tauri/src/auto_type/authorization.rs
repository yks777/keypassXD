//! Políticas de autorização por aplicação para o Auto-Type.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Política de Auto-Type para uma aplicação específica.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppPolicy {
    pub app_name: String,
    /// Exigir confirmação antes de preencher.
    pub require_confirmation: bool,
    /// Permitir execução automática.
    pub allow_automatic: bool,
    /// Aplicação está bloqueada.
    pub blocked: bool,
    /// Aplicação é confiável (confirmação dispensada).
    pub trusted: bool,
}

impl Default for AppPolicy {
    fn default() -> Self {
        Self {
            app_name: String::new(),
            require_confirmation: true,
            allow_automatic: false,
            blocked: false,
            trusted: false,
        }
    }
}

/// Loja de políticas por aplicação.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuthorizationStore {
    policies: HashMap<String, AppPolicy>,
    /// Exigir confirmação globalmente.
    pub global_require_confirmation: bool,
    /// Permitir execução automática globalmente.
    pub global_allow_automatic: bool,
    /// Bloquear aplicações desconhecidas por padrão.
    pub block_unknown: bool,
}

impl Default for AuthorizationStore {
    fn default() -> Self {
        Self {
            policies: HashMap::new(),
            global_require_confirmation: true,
            global_allow_automatic: false,
            block_unknown: false,
        }
    }
}

impl AuthorizationStore {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set_policy(&mut self, app_name: &str, policy: AppPolicy) {
        self.policies.insert(app_name.to_string(), policy);
    }

    pub fn remove_policy(&mut self, app_name: &str) {
        self.policies.remove(app_name);
    }

    pub fn list_policies(&self) -> Vec<AppPolicy> {
        self.policies.values().cloned().collect()
    }

    /// Avalia a política para uma aplicação. Retorna se pode prosseguir e se
    /// requer confirmação.
    pub fn evaluate(&self, app_name: &str) -> PolicyDecision {
        if let Some(policy) = self.policies.get(app_name) {
            if policy.blocked {
                return PolicyDecision::Blocked;
            }
            if policy.trusted {
                return PolicyDecision::Allowed { require_confirmation: false };
            }
            return PolicyDecision::Allowed {
                require_confirmation: policy.require_confirmation,
            };
        }

        if self.block_unknown {
            return PolicyDecision::Blocked;
        }

        PolicyDecision::Allowed {
            require_confirmation: self.global_require_confirmation,
        }
    }

    pub fn is_automatic_allowed(&self) -> bool {
        self.global_allow_automatic
    }
}

/// Decisão de política.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PolicyDecision {
    Blocked,
    Allowed { require_confirmation: bool },
}

impl PolicyDecision {
    pub fn is_allowed(&self) -> bool {
        matches!(self, PolicyDecision::Allowed { .. })
    }
    pub fn require_confirmation(&self) -> bool {
        matches!(
            self,
            PolicyDecision::Allowed {
                require_confirmation: true
            }
        )
    }
}
