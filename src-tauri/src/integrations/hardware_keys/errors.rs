//! Erros do módulo de hardware keys (YubiKey / OnlyKey).

use thiserror::Error;

#[derive(Debug, Error)]
pub enum HardwareKeyError {
    #[error("Dispositivo não encontrado.")]
    DeviceNotFound,
    #[error("Dispositivo incompatível: {0}")]
    Incompatible(String),
    #[error("Falha na comunicação com o dispositivo: {0}")]
    Communication(String),
    #[error("Challenge inválido: {0}")]
    InvalidChallenge(String),
    #[error("Resposta incorreta.")]
    IncorrectResponse,
    #[error("Timeout aguardando o dispositivo.")]
    Timeout,
    #[error("Dispositivo desconectado durante a operação.")]
    Disconnected,
    #[error("Slot não configurado.")]
    SlotNotConfigured,
    #[error("Erro interno: {0}")]
    Internal(String),
}

impl From<HardwareKeyError> for String {
    fn from(e: HardwareKeyError) -> String {
        e.to_string()
    }
}
