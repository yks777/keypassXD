//! Abstração de dispositivo físico de segurança (YubiKey / OnlyKey).

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use crate::integrations::hardware_keys::errors::HardwareKeyError;

/// Tipo de dispositivo suportado.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum DeviceType {
    YubiKey,
    OnlyKey,
}

/// Modelo do dispositivo (quando disponível).
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum DeviceModel {
    YubiKey5,
    YubiKey5Nfc,
    YubiKeyBio,
    YubiKeyFips,
    OnlyKey,
    Unknown,
}

/// Estado de conexão do dispositivo.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum ConnectionState {
    Disconnected,
    Connected,
    Configured,
    Error,
}

/// Informação de um dispositivo detectado (não sensível).
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct DeviceInfo {
    pub device_type: DeviceType,
    pub model: Option<DeviceModel>,
    pub serial: Option<String>,           // identificação não sensível (últimos dígitos)
    pub connection: ConnectionState,
    pub configured: bool,
    pub slot: Option<u8>,
    pub method: Option<String>,           // "challenge-response", "otp", etc.
}

/// Registro de um dispositivo configurado no cofre.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct ConfiguredDevice {
    pub device_type: DeviceType,
    pub model: Option<DeviceModel>,
    pub serial: Option<String>,
    pub slot: Option<u8>,
    pub method: String,
    pub configured_at: Option<String>,
}

/// Estado global dos dispositivos físicos.
pub struct HardwareKeyState {
    pub devices: Mutex<HashMap<String, DeviceInfo>>, // serial -> info
    pub configured: Mutex<Option<ConfiguredDevice>>,
}

impl Default for HardwareKeyState {
    fn default() -> Self {
        Self {
            devices: Mutex::new(HashMap::new()),
            configured: Mutex::new(None),
        }
    }
}

impl HardwareKeyState {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register_device(&self, info: DeviceInfo) {
        let serial = info.serial.clone().unwrap_or_else(|| format!("dev-{}", std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs()));
        self.devices.lock().unwrap().insert(serial.clone(), info);
    }

    pub fn clear_devices(&self) {
        self.devices.lock().unwrap().clear();
    }

    pub fn list_devices(&self) -> Vec<DeviceInfo> {
        self.devices.lock().unwrap().values().cloned().collect()
    }

    pub fn set_configured(&self, device: ConfiguredDevice) {
        *self.configured.lock().unwrap() = Some(device);
    }

    pub fn configured_device(&self) -> Option<ConfiguredDevice> {
        self.configured.lock().unwrap().clone()
    }

    pub fn clear_configured(&self) {
        *self.configured.lock().unwrap() = None;
    }
}
