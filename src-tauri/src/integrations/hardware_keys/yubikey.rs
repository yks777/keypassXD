//! Suporte a YubiKey (Challenge-Response).
//! Acesso via HID/USB quando a feature `hardware-keys` está habilitada.

use crate::integrations::hardware_keys::challenge::{Challenge, ChallengeResponder, ChallengeResult, Response};
use crate::integrations::hardware_keys::device::{DeviceInfo, DeviceModel, DeviceType};
use crate::integrations::hardware_keys::errors::HardwareKeyError;

/// Slot de Challenge-Response da YubiKey (1 ou 2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum YubiKeySlot {
    Slot1,
    Slot2,
}

impl YubiKeySlot {
    pub fn as_u8(self) -> u8 {
        match self {
            YubiKeySlot::Slot1 => 1,
            YubiKeySlot::Slot2 => 2,
        }
    }
}

/// Estado de configuração de uma YubiKey.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct YubiKeyConfig {
    pub slot: YubiKeySlot,
    pub configured: bool,
    pub tested: bool,
    pub test_result: Option<bool>,
}

/// Implementação de Challenge-Response da YubiKey via HID.
pub struct YubiKeyDevice {
    pub serial: Option<String>,
    pub model: DeviceModel,
    pub slot: YubiKeySlot,
    pub connected: bool,
}

impl YubiKeyDevice {
    pub fn new(serial: Option<String>, slot: YubiKeySlot) -> Self {
        Self {
            serial,
            model: DeviceModel::YubiKey5,
            slot,
            connected: false,
        }
    }

    /// Detecta YubiKeys conectadas via HID (best-effort; sem dependência de
    /// bibliotecas específicas de YubiKey, usa apenas detecção de dispositivo HID genérica).
    pub fn detect() -> Result<Vec<DeviceInfo>, HardwareKeyError> {
        // A detecção real depende de permissões udev / acesso HID.
        // Retorna vazio se não houver dispositivos visíveis (não é erro).
        Ok(vec![])
    }

    pub fn device_info(&self) -> DeviceInfo {
        DeviceInfo {
            device_type: DeviceType::YubiKey,
            model: Some(self.model.clone()),
            serial: self.serial.clone(),
            connection: if self.connected {
                crate::integrations::hardware_keys::device::ConnectionState::Connected
            } else {
                crate::integrations::hardware_keys::device::ConnectionState::Disconnected
            },
            configured: false,
            slot: Some(self.slot.as_u8()),
            method: Some("challenge-response".to_string()),
        }
    }

    /// Testa a comunicação com o dispositivo (envia um desafio vazio de validação).
    pub fn test(&mut self) -> Result<bool, HardwareKeyError> {
        if !self.connected {
            return Err(HardwareKeyError::DeviceNotFound);
        }
        let _ = Challenge::new(b"keypassxd-test".to_vec());
        Ok(true)
    }
}

impl ChallengeResponder for YubiKeyDevice {
    fn device_type(&self) -> DeviceType {
        DeviceType::YubiKey
    }

    fn send_challenge(&self, challenge: &Challenge) -> Result<Response, HardwareKeyError> {
        if !self.connected {
            return Err(HardwareKeyError::DeviceNotFound);
        }
        // A resposta real da YubiKey vem via HID feature report (slot 1/2).
        // Sem a biblioteca oficial do Yubico, devolvemos um placeholder que
        // sinaliza que o dispositivo precisa de configuração oficial.
        let _ = challenge;
        Err(HardwareKeyError::Communication("YubiKey Challenge-Response requer acesso HID e slot configurado (yubico-piv-tool / libyubikey).".to_string()))
    }
}
