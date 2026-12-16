//! Erros do módulo Secret Service (D-Bus).

use thiserror::Error;

#[derive(Debug, Error)]
pub enum SecretServiceError {
    #[error("D-Bus não disponível nesta plataforma.")]
    DBusUnavailable,
    #[error("Falha ao conectar ao barramento D-Bus: {0}")]
    ConnectFailed(String),
    #[error("Nome D-Bus já está em uso por outro provedor: {0}")]
    NameTaken(String),
    #[error("Sessão não encontrada: {0}")]
    SessionNotFound(String),
    #[error("Coleção não encontrada: {0}")]
    CollectionNotFound(String),
    #[error("Item não encontrado: {0}")]
    ItemNotFound(String),
    #[error("Aplicação não autorizada: {0}")]
    Unauthorized(String),
    #[error("Cofre bloqueado — credenciais indisponíveis.")]
    VaultLocked,
    #[error("Erro interno: {0}")]
    Internal(String),
}

impl From<SecretServiceError> for String {
    fn from(e: SecretServiceError) -> String {
        e.to_string()
    }
}
