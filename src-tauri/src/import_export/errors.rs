//! Erros de importação e exportação.

use thiserror::Error;

#[derive(Debug, Error)]
pub enum ImportExportError {
    #[error("Formato não suportado: {0}")]
    UnsupportedFormat(String),
    #[error("Arquivo não encontrado: {0}")]
    FileNotFound(String),
    #[error("Arquivo inválido ou corrompido: {0}")]
    InvalidFile(String),
    #[error("Erro de análise: {0}")]
    ParseError(String),
    #[error("Erro de validação: {0}")]
    ValidationError(String),
    #[error("Erro de mapeamento: {0}")]
    MappingError(String),
    #[error("Erro de E/S: {0}")]
    IoError(String),
    #[error("Erro de serialização: {0}")]
    SerializeError(String),
    #[error("Cofre bloqueado: desbloqueie para importar/exportar.")]
    VaultLocked,
    #[error("Erro interno: {0}")]
    Internal(String),
}

impl From<String> for ImportExportError {
    fn from(s: String) -> Self {
        ImportExportError::Internal(s)
    }
}
