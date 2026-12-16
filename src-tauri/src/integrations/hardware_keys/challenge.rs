//! Challenge-Response para dispositivos de hardware.
//! O dispositivo recebe um desafio e retorna uma resposta HMAC-based.

use zeroize::Zeroizing;

/// Desafio enviado ao dispositivo (somente memória).
pub struct Challenge {
    pub data: Zeroizing<Vec<u8>>,
}

impl Challenge {
    pub fn new(data: Vec<u8>) -> Self {
        Self { data: Zeroizing::new(data) }
    }
}

/// Resposta do dispositivo (somente memória).
pub struct Response {
    pub data: Zeroizing<Vec<u8>>,
}

impl Response {
    pub fn new(data: Vec<u8>) -> Self {
        Self { data: Zeroizing::new(data) }
    }
}

/// Resultado de uma operação de challenge-response.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChallengeResult {
    Success,
    Failure,
    Timeout,
    DeviceNotFound,
}

impl ChallengeResult {
    pub fn is_success(self) -> bool {
        matches!(self, ChallengeResult::Success)
    }
}

/// Traits de operação de challenge-response por dispositivo.
pub trait ChallengeResponder: Send + Sync {
    fn device_type(&self) -> crate::integrations::hardware_keys::device::DeviceType;
    fn send_challenge(&self, challenge: &Challenge) -> Result<Response, crate::integrations::hardware_keys::errors::HardwareKeyError>;
}
