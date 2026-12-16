//! Erros do módulo SSH Agent.

use thiserror::Error;

#[derive(Debug, Error)]
pub enum SshError {
    #[error("Agente SSH não disponível nesta plataforma.")]
    AgentUnavailable,
    #[error("Socket do agente SSH não encontrado: {0}")]
    SocketNotFound(String),
    #[error("Falha ao conectar ao agente SSH: {0}")]
    ConnectFailed(String),
    #[error("Chave SSH não encontrada no cofre: {0}")]
    KeyNotFound(String),
    #[error("Chave SSH já carregada no agente: {0}")]
    KeyAlreadyLoaded(String),
    #[error("Falha ao carregar chave no agente: {0}")]
    LoadFailed(String),
    #[error("Falha ao descarregar chave do agente: {0}")]
    UnloadFailed(String),
    #[error("Falha ao importar chave SSH: {0}")]
    ImportFailed(String),
    #[error("Chave SSH inválida: {0}")]
    InvalidKey(String),
    #[error("Formato de chave não suportado: {0}")]
    UnsupportedFormat(String),
    #[error("Passphrase necessária para esta chave.")]
    PassphraseRequired,
    #[error("Passphrase incorreta.")]
    IncorrectPassphrase,
    #[error("Operação não autorizada: {0}")]
    Unauthorized(String),
    #[error("Chave expirou ou atingiu o tempo de vida configurado.")]
    KeyExpired,
    #[error("Erro de criptografia: {0}")]
    Crypto(String),
    #[error("Erro interno: {0}")]
    Internal(String),
}

impl From<SshError> for String {
    fn from(e: SshError) -> String {
        e.to_string()
    }
}
