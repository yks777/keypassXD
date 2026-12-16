//! Primitivas de memória protegida e autorização compartilhadas entre
//! as integrações da Fase 1.

use zeroize::Zeroizing;

/// Buffer de bytes sensíveis que se autozera ao ser descartado.
pub type SecretBytes = Zeroizing<Vec<u8>>;

/// Chave simétrica sensível (32 bytes).
pub type SecretKey = Zeroizing<[u8; 32]>;

/// Limpa explicitamente um buffer sensível antes de descartá-lo.
pub fn wipe(buffer: &mut [u8]) {
    buffer.fill(0);
}

/// Resultado de uma operação de autorização.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AuthorizationDecision {
    Allowed,
    Denied,
    RequiresConfirmation,
    RequiresMasterPassword,
}

impl AuthorizationDecision {
    pub fn is_allowed(self) -> bool {
        matches!(self, AuthorizationDecision::Allowed)
    }
}
