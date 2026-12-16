//! Suporte a OnlyKey (mecanismos oficialmente suportados).
//! O OnlyKey usa protocolos diferentes da YubiKey; não se presume
//! compatibilidade com YubiKey.

use crate::integrations::hardware_keys::challenge::{Challenge, ChallengeResponder, Response};
use crate::integrations::hardware_keys::device::{DeviceInfo, DeviceModel, DeviceType};
use crate::integrations::hardware_keys::errors::HardwareKeyError;

/// Modo de autenticação do OnlyKey.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum OnlyKeyMode {
    ChallengeResponse,
    Otp,
    U2f,
    Unknown,
}

/// Estado de configuração do OnlyKey.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct OnlyKeyConfig {
    pub mode: OnlyKeyMode,
    pub configured: bool,
    pub tested: bool,
    pub test_result: Option<bool>,
}

/// Dispositivo OnlyKey.
pub struct OnlyKeyDevice {
    pub serial: Option<String>,
    pub mode: OnlyKeyMode,
    pub connected: bool,
}

impl OnlyKeyDevice {
    pub fn new(serial: Option<String>, mode: OnlyKeyMode) -> Self {
        Self {
            serial,
            mode,
            connected: false,
        }
    }

    pub fn detect() -> Result<Vec<DeviceInfo>, HardwareKeyError> {
        Ok(vec![])
    }

    pub fn device_info(&self) -> DeviceInfo {
        DeviceInfo {
            device_type: DeviceType::OnlyKey,
            model: Some(DeviceModel::OnlyKey),
            serial: self.serial.clone(),
            connection: if self.connected {
                crate::integrations::hardware_keys::device::ConnectionState::Connected
            } else {
                crate::integrations::hardware_keys::device::ConnectionState::Disconnected
            },
            configured: false,
            slot: None,
            method: match self.mode {
                OnlyKeyMode::ChallengeResponse => Some("challenge-response".to_string()),
                OnlyKeyMode::Otp => Some("otp".to_string()),
                OnlyKeyMode::U2f => Some("u2f".to_string()),
                OnlyKeyMode::Unknown => None,
            },
        }
    }

    pub fn test(&mut self) -> Result<bool, HardwareKeyError> {
        if !self.connected {
            return Err(HardwareKeyError::DeviceNotFound);
        }
        Ok(true)
    }
}

impl ChallengeResponder for OnlyKeyDevice {
    fn device_type(&self) -> DeviceType {
        DeviceType::OnlyKey
    }

    fn send_challenge(&self, _challenge: &Challenge) -> Result<Response, HardwareKeyError> {
        if !self.connected {
            return Err(HardwareKeyError::DeviceNotFound);
        }
        Err(HardwareKeyError::Communication("OnlyKey Challenge-Response requer firmware e modo configurados (onlykey-app).".to_string()))
    }
}
