//! Erros do módulo Auto-Type.

use thiserror::Error;

#[derive(Debug, Error)]
pub enum AutoTypeError {
    #[error("Auto-Type não disponível nesta plataforma.")]
    Unavailable,
    #[error("Ambiente gráfico não detectado.")]
    EnvironmentNotDetected,
    #[error("Janela ativa não encontrada.")]
    ActiveWindowNotFound,
    #[error("Falha ao acessar a janela ativa: {0}")]
    WindowAccessFailed(String),
    #[error("Simulação de teclado não disponível.")]
    KeyboardUnavailable,
    #[error("Falha ao simular entrada de teclado: {0}")]
    KeyboardFailed(String),
    #[error("Credencial não encontrada: {0}")]
    CredentialNotFound(String),
    #[error("Nenhuma credencial correspondente encontrada.")]
    NoMatchingCredential,
    #[error("Múltiplas credenciais correspondentes — seleção necessária.")]
    AmbiguousMatch,
    #[error("Sequência inválida: {0}")]
    InvalidSequence(String),
    #[error("Token inválido: {0}")]
    InvalidToken(String),
    #[error("Cofre bloqueado — desbloqueie para usar o Auto-Type.")]
    VaultLocked,
    #[error("Operação não autorizada: {0}")]
    Unauthorized(String),
    #[error("Operação cancelada pelo usuário.")]
    Cancelled,
    #[error("Tempo limite excedido.")]
    Timeout,
    #[error("Janela de destino perdeu o foco durante a operação.")]
    FocusLost,
    #[error("Aplicação bloqueada.")]
    ApplicationBlocked,
    #[error("Erro interno: {0}")]
    Internal(String),
}

impl From<AutoTypeError> for String {
    fn from(e: AutoTypeError) -> String {
        e.to_string()
    }
}
