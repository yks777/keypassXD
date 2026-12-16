//! Abstração de dispositivos físicos de segurança (YubiKey / OnlyKey).
//! Aberto apenas quando a feature `hardware-keys` está habilitada.

mod challenge;
pub mod device;
mod errors;
mod onlykey;
mod recovery;
mod yubikey;

pub use challenge::{Challenge, ChallengeResponder, ChallengeResult, Response};
pub use device::{ConfiguredDevice, ConnectionState, DeviceInfo, DeviceModel, DeviceType, HardwareKeyState};
pub use errors::HardwareKeyError;
pub use onlykey::{OnlyKeyConfig, OnlyKeyDevice, OnlyKeyMode};
pub use recovery::{RecoveryInfo, can_remove_factor, recovery_warning};
pub use yubikey::{YubiKeyConfig, YubiKeyDevice, YubiKeySlot};
