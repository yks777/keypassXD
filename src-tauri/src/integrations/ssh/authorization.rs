//! Política de autorização de uso de chaves SSH.

/// Política configurável pelo usuário.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct SshPolicy {
    /// Exigir confirmação antes de carregar uma chave.
    pub confirm_on_load: bool,
    /// Exigir confirmação para cada uso (assinatura) — nem todo agente suporta.
    pub confirm_on_use: bool,
    /// Permitir uso sem confirmação por N segundos após carregar.
    pub allow_unconfirmed_secs: u64,
    /// Exigir senha mestra para operações sensíveis.
    pub require_master_password: bool,
    /// Permitir revogação imediata de uma chave carregada.
    pub allow_immediate_revoke: bool,
}

impl Default for SshPolicy {
    fn default() -> Self {
        Self {
            confirm_on_load: true,
            confirm_on_use: false,
            allow_unconfirmed_secs: 300,
            require_master_password: true,
            allow_immediate_revoke: true,
        }
    }
}

/// Resultado de uma verificação de autorização.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Authorization {
    Allowed,
    Denied,
    RequiresConfirmation,
    RequiresMasterPassword,
}

impl Authorization {
    pub fn is_allowed(self) -> bool {
        matches!(self, Authorization::Allowed)
    }
}

/// Verifica se uma operação de carregamento está autorizada conforme a política.
pub fn authorize_load(policy: &SshPolicy, already_confirmed: bool) -> Authorization {
    if policy.confirm_on_load && !already_confirmed {
        return Authorization::RequiresConfirmation;
    }
    Authorization::Allowed
}

/// Verifica se uma operação de uso (assinatura) está autorizada.
pub fn authorize_use(
    policy: &SshPolicy,
    unconfirmed_since: Option<std::time::SystemTime>,
    master_password_verified: bool,
) -> Authorization {
    if policy.require_master_password && !master_password_verified {
        return Authorization::RequiresMasterPassword;
    }
    if policy.confirm_on_use {
        return Authorization::RequiresConfirmation;
    }
    if let Some(since) = unconfirmed_since {
        let elapsed = since.elapsed().unwrap_or_default().as_secs();
        if elapsed > policy.allow_unconfirmed_secs {
            return Authorization::RequiresConfirmation;
        }
    }
    Authorization::Allowed
}
