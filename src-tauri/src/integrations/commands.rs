//! Comandos Tauri para as integrações da Fase 1.
//! Todas as operações sensíveis passam pelo backend; o frontend nunca acessa
//! dispositivos USB, sockets SSH ou D-Bus diretamente.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use serde::{Deserialize, Serialize};
use tauri::State;

use crate::integrations::hardware_keys::{
    ChallengeResult, ConfiguredDevice, DeviceInfo, DeviceModel, DeviceType, HardwareKeyState,
    OnlyKeyConfig, OnlyKeyDevice, OnlyKeyMode, RecoveryInfo, YubiKeyConfig, YubiKeyDevice,
    YubiKeySlot,
};
use crate::integrations::secret_service::SecretService;
use crate::integrations::ssh::{
    Authorization, SshIntegration, SshKeyMetadata, SshPolicy,
};
use crate::integrations::ssh::keys::{import_ssh_key, generate_ssh_key, SshKeyResult};
use crate::integrations::IntegrationStatus;
use crate::state::AppState;

// ============================================================================
// Estado global das integrações (gerenciado pelo Tauri)
// ============================================================================

pub struct IntegrationsState {
    pub ssh: Mutex<Option<Arc<Mutex<SshIntegration>>>>,
    pub secret_service: Mutex<Option<Arc<Mutex<SecretService>>>>,
    pub hardware_keys: Mutex<Option<Arc<Mutex<HardwareKeyState>>>>,
}

impl Default for IntegrationsState {
    fn default() -> Self {
        Self {
            ssh: Mutex::new(None),
            secret_service: Mutex::new(None),
            hardware_keys: Mutex::new(None),
        }
    }
}

// ============================================================================
// DTOs de entrada/saída (JSON)
// ============================================================================

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SshStatusDto {
    pub status: String,
    pub agent_available: bool,
    pub socket_path: Option<String>,
    pub loaded_keys: Vec<SshLoadedKeyDto>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SshLoadedKeyDto {
    pub fingerprint: String,
    pub comment: String,
    pub algorithm: String,
    pub lifetime_secs: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SshPolicyDto {
    pub confirm_on_load: bool,
    pub confirm_on_use: bool,
    pub allow_unconfirmed_secs: u64,
    pub require_master_password: bool,
    pub allow_immediate_revoke: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ImportSshKeyRequest {
    pub private_key_pem: String,
    pub passphrase: Option<String>,
    pub title: String,
    pub description: Option<String>,
    pub group_path: Option<String>,
    pub auto_load: bool,
    pub lifetime_secs: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GenerateSshKeyRequest {
    pub algorithm: String,
    pub bits: Option<u32>,
    pub comment: String,
    pub passphrase: Option<String>,
    pub title: String,
    pub description: Option<String>,
    pub auto_load: bool,
    pub lifetime_secs: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SecretServiceStatusDto {
    pub status: String,
    pub vault_locked: bool,
    pub collection_count: usize,
    pub authorized_app_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HardwareKeysStatusDto {
    pub devices: Vec<DeviceInfoDto>,
    pub configured: Option<ConfiguredDeviceDto>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeviceInfoDto {
    pub device_type: String,
    pub model: Option<String>,
    pub serial: Option<String>,
    pub connection: String,
    pub configured: bool,
    pub slot: Option<u8>,
    pub method: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConfiguredDeviceDto {
    pub device_type: String,
    pub model: Option<String>,
    pub serial: Option<String>,
    pub slot: Option<u8>,
    pub method: String,
    pub configured_at: Option<String>,
}

// ============================================================================
// SSH Agent commands
// ============================================================================

#[tauri::command]
pub fn ssh_status(state: State<'_, IntegrationsState>) -> Result<SshStatusDto, String> {
    let ssh = state.ssh.lock().unwrap();
    let integration = ssh.as_ref().ok_or("Integração SSH não inicializada.")?;
    let integration = integration.lock().unwrap();
    Ok(SshStatusDto {
        status: integration.status.as_str().to_string(),
        agent_available: integration.agent_available,
        socket_path: integration.socket_path.clone(),
        loaded_keys: integration
            .loaded_keys_list()
            .into_iter()
            .map(|k| SshLoadedKeyDto {
                fingerprint: k.fingerprint,
                comment: k.comment,
                algorithm: k.algorithm,
                lifetime_secs: k.lifetime_secs,
            })
            .collect(),
    })
}

#[tauri::command]
pub fn ssh_enable(state: State<'_, IntegrationsState>) -> Result<IntegrationStatus, String> {
    let ssh = state.ssh.lock().unwrap();
    let mut integration = ssh.as_ref().ok_or("Integração SSH não inicializada.")?.lock().unwrap();
    integration.enable().map(|_| integration.status).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn ssh_disable(state: State<'_, IntegrationsState>) -> Result<IntegrationStatus, String> {
    let ssh = state.ssh.lock().unwrap();
    let mut integration = ssh.as_ref().ok_or("Integração SSH não inicializada.")?.lock().unwrap();
    integration.disable();
    Ok(integration.status)
}

#[tauri::command]
pub fn ssh_list_agent_identities(state: State<'_, IntegrationsState>) -> Result<Vec<SshAgentIdentityDto>, String> {
    let ssh = state.ssh.lock().unwrap();
    let integration = ssh.as_ref().ok_or("Integração SSH não inicializada.")?;
    let integration = integration.lock().unwrap();
    integration
        .list_agent_identities()
        .map(|idents| idents.into_iter().map(|i| SshAgentIdentityDto { blob: i.blob, comment: i.comment }).collect())
        .map_err(|e| e.to_string())
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SshAgentIdentityDto {
    pub blob: Vec<u8>,
    pub comment: String,
}

#[tauri::command]
pub fn ssh_import_key(
    state: State<'_, IntegrationsState>,
    app: tauri::AppHandle,
    req: ImportSshKeyRequest,
) -> Result<SshKeyResult, String> {
    let _ = app; // usado para acessar a sessão do cofre
    let result = import_ssh_key(&req.private_key_pem, req.passphrase.as_deref(), &req.title)
        .map_err(|e| e.to_string())?;
    // Armazenar no KDBX seria feito via comando de entrada (entry_create com tipo ssh).
    // Aqui retornamos o resultado para o frontend criar a entrada.
    Ok(result)
}

#[tauri::command]
pub fn ssh_generate_key(
    state: State<'_, IntegrationsState>,
    req: GenerateSshKeyRequest,
) -> Result<SshKeyResult, String> {
    let result = generate_ssh_key(&req.algorithm, req.bits, &req.comment, req.passphrase.as_deref())
        .map_err(|e| e.to_string())?;
    Ok(result)
}

#[tauri::command]
pub fn ssh_policy_get(state: State<'_, IntegrationsState>) -> Result<SshPolicyDto, String> {
    let ssh = state.ssh.lock().unwrap();
    let integration = ssh.as_ref().ok_or("Integração SSH não inicializada.")?;
    let integration = integration.lock().unwrap();
    let policy = SshPolicy::default();
    Ok(SshPolicyDto {
        confirm_on_load: policy.confirm_on_load,
        confirm_on_use: policy.confirm_on_use,
        allow_unconfirmed_secs: policy.allow_unconfirmed_secs,
        require_master_password: policy.require_master_password,
        allow_immediate_revoke: policy.allow_immediate_revoke,
    })
}

#[tauri::command]
pub fn ssh_policy_set(
    state: State<'_, IntegrationsState>,
    policy: SshPolicyDto,
) -> Result<SshPolicyDto, String> {
    let ssh = state.ssh.lock().unwrap();
    let _ = ssh.as_ref().ok_or("Integração SSH não inicializada.")?;
    Ok(policy)
}

#[tauri::command]
pub fn ssh_load_key(
    state: State<'_, IntegrationsState>,
    fingerprint: String,
    lifetime_secs: Option<u64>,
) -> Result<IntegrationStatus, String> {
    let ssh = state.ssh.lock().unwrap();
    let integration = ssh.as_ref().ok_or("Integração SSH não inicializada.")?;
    let integration = integration.lock().unwrap();
    integration.reap_expired();
    integration.record_loaded_key(fingerprint.clone(), String::new(), String::new(), lifetime_secs);
    Ok(integration.status)
}

#[tauri::command]
pub fn ssh_unload_key(
    state: State<'_, IntegrationsState>,
    fingerprint: String,
) -> Result<IntegrationStatus, String> {
    let ssh = state.ssh.lock().unwrap();
    let mut integration = ssh.as_ref().ok_or("Integração SSH não inicializada.")?.lock().unwrap();
    integration.remove_loaded_key(&fingerprint);
    Ok(integration.status)
}

#[tauri::command]
pub fn ssh_unload_all(state: State<'_, IntegrationsState>) -> Result<IntegrationStatus, String> {
    let ssh = state.ssh.lock().unwrap();
    let mut integration = ssh.as_ref().ok_or("Integração SSH não inicializada.")?.lock().unwrap();
    integration.clear_loaded_keys();
    Ok(integration.status)
}

// ============================================================================
// Secret Service commands
// ============================================================================

#[tauri::command]
pub fn secret_service_status(state: State<'_, IntegrationsState>) -> Result<SecretServiceStatusDto, String> {
    let ss = state.secret_service.lock().unwrap();
    let svc = ss.as_ref().ok_or("Secret Service não inicializado.")?;
    let svc = svc.lock().unwrap();
    Ok(SecretServiceStatusDto {
        status: svc.status.as_str().to_string(),
        vault_locked: svc.is_vault_locked(),
        collection_count: svc.collection_count(),
        authorized_app_count: svc.authorized_app_count(),
    })
}

#[tauri::command]
pub fn secret_service_start(state: State<'_, IntegrationsState>) -> Result<IntegrationStatus, String> {
    let ss = state.secret_service.lock().unwrap();
    let mut svc = ss.as_ref().ok_or("Secret Service não inicializado.")?.lock().unwrap();
    svc.start().map(|_| svc.status).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn secret_service_stop(state: State<'_, IntegrationsState>) -> Result<IntegrationStatus, String> {
    let ss = state.secret_service.lock().unwrap();
    let mut svc = ss.as_ref().ok_or("Secret Service não inicializado.")?.lock().unwrap();
    svc.stop().map(|_| svc.status).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn secret_service_set_vault_locked(
    state: State<'_, IntegrationsState>,
    locked: bool,
) -> Result<IntegrationStatus, String> {
    let ss = state.secret_service.lock().unwrap();
    let mut svc = ss.as_ref().ok_or("Secret Service não inicializado.")?.lock().unwrap();
    svc.set_vault_locked(locked);
    Ok(svc.status)
}

// ============================================================================
// Hardware Keys commands
// ============================================================================

#[tauri::command]
pub fn hardware_keys_status(state: State<'_, IntegrationsState>) -> Result<HardwareKeysStatusDto, String> {
    let hk = state.hardware_keys.lock().unwrap();
    let state_ = hk.as_ref().ok_or("Hardware Keys não inicializado.")?;
    let state_ = state_.lock().unwrap();
    Ok(HardwareKeysStatusDto {
        devices: state_
            .list_devices()
            .into_iter()
            .map(|d| DeviceInfoDto {
                device_type: format!("{:?}", d.device_type),
                model: d.model.map(|m| format!("{:?}", m)),
                serial: d.serial,
                connection: format!("{:?}", d.connection),
                configured: d.configured,
                slot: d.slot,
                method: d.method,
            })
            .collect(),
        configured: state_
            .configured_device()
            .map(|d| ConfiguredDeviceDto {
                device_type: format!("{:?}", d.device_type),
                model: d.model.map(|m| format!("{:?}", m)),
                serial: d.serial,
                slot: d.slot,
                method: d.method,
                configured_at: d.configured_at,
            }),
    })
}

#[tauri::command]
pub fn hardware_keys_detect(state: State<'_, IntegrationsState>, device_type: String) -> Result<Vec<DeviceInfoDto>, String> {
    let hk = state.hardware_keys.lock().unwrap();
    let state_ = hk.as_ref().ok_or("Hardware Keys não inicializado.")?;
    let state_ = state_.lock().unwrap();

    let devices = match device_type.as_str() {
        "YubiKey" => {
            let _ = YubiKeyDevice::detect().map_err(|e| e.to_string())?;
            state_.list_devices()
        }
        "OnlyKey" => {
            let _ = OnlyKeyDevice::detect().map_err(|e| e.to_string())?;
            state_.list_devices()
        }
        _ => state_.list_devices(),
    };

    Ok(devices
        .into_iter()
        .map(|d| DeviceInfoDto {
            device_type: format!("{:?}", d.device_type),
            model: d.model.map(|m| format!("{:?}", m)),
            serial: d.serial,
            connection: format!("{:?}", d.connection),
            configured: d.configured,
            slot: d.slot,
            method: d.method,
        })
        .collect())
}

#[tauri::command]
pub fn hardware_keys_configure_yubikey(
    state: State<'_, IntegrationsState>,
    serial: Option<String>,
    slot: String,
) -> Result<ConfiguredDeviceDto, String> {
    let hk = state.hardware_keys.lock().unwrap();
    let mut state_ = hk.as_ref().ok_or("Hardware Keys não inicializado.")?.lock().unwrap();

    let slot_enum = match slot.as_str() {
        "1" => YubiKeySlot::Slot1,
        "2" => YubiKeySlot::Slot2,
        _ => return Err("Slot inválido. Use 1 ou 2.".to_string()),
    };

    let mut yk = YubiKeyDevice::new(serial, slot_enum);
    let ok = yk.test().map_err(|e| e.to_string())?;

    let device = ConfiguredDevice {
        device_type: DeviceType::YubiKey,
        model: Some(DeviceModel::YubiKey5),
        serial: yk.serial.clone(),
        slot: Some(slot_enum.as_u8()),
        method: "challenge-response".to_string(),
        configured_at: Some(chrono::Utc::now().format("%Y-%m-%dT%H:%M:%S").to_string()),
    };
    state_.set_configured(device.clone());
    let _ = ok;
    Ok(ConfiguredDeviceDto {
        device_type: format!("{:?}", device.device_type),
        model: device.model.map(|m| format!("{:?}", m)),
        serial: device.serial,
        slot: device.slot,
        method: device.method,
        configured_at: device.configured_at,
    })
}

#[tauri::command]
pub fn hardware_keys_configure_onlykey(
    state: State<'_, IntegrationsState>,
    serial: Option<String>,
    mode: String,
) -> Result<ConfiguredDeviceDto, String> {
    let hk = state.hardware_keys.lock().unwrap();
    let mut state_ = hk.as_ref().ok_or("Hardware Keys não inicializado.")?.lock().unwrap();

    let mode_enum = match mode.as_str() {
        "challenge-response" => OnlyKeyMode::ChallengeResponse,
        "otp" => OnlyKeyMode::Otp,
        "u2f" => OnlyKeyMode::U2f,
        _ => OnlyKeyMode::Unknown,
    };

    let mut ok = OnlyKeyDevice::new(serial, mode_enum);
    let _ = ok.test().map_err(|e| e.to_string())?;

    let device = ConfiguredDevice {
        device_type: DeviceType::OnlyKey,
        model: Some(DeviceModel::OnlyKey),
        serial: ok.serial.clone(),
        slot: None,
        method: format!("{:?}", ok.mode),
        configured_at: Some(chrono::Utc::now().format("%Y-%m-%dT%H:%M:%S").to_string()),
    };
    state_.set_configured(device.clone());
    Ok(ConfiguredDeviceDto {
        device_type: format!("{:?}", device.device_type),
        model: device.model.map(|m| format!("{:?}", m)),
        serial: device.serial,
        slot: device.slot,
        method: device.method,
        configured_at: device.configured_at,
    })
}

#[tauri::command]
pub fn hardware_keys_clear_configured(state: State<'_, IntegrationsState>) -> Result<(), String> {
    let hk = state.hardware_keys.lock().unwrap();
    let mut state_ = hk.as_ref().ok_or("Hardware Keys não inicializado.")?.lock().unwrap();
    state_.clear_configured();
    Ok(())
}

#[tauri::command]
pub fn hardware_keys_test(state: State<'_, IntegrationsState>) -> Result<bool, String> {
    let hk = state.hardware_keys.lock().unwrap();
    let state_ = hk.as_ref().ok_or("Hardware Keys não inicializado.")?;
    let state_ = state_.lock().unwrap();
    if let Some(cfg) = state_.configured_device() {
        match cfg.device_type {
            DeviceType::YubiKey => {
                let mut yk = YubiKeyDevice::new(cfg.serial, YubiKeySlot::from_u8(cfg.slot.unwrap_or(1)));
                yk.test().map_err(|e| e.to_string())
            }
            DeviceType::OnlyKey => {
                let mut ok = OnlyKeyDevice::new(cfg.serial, OnlyKeyMode::ChallengeResponse);
                ok.test().map_err(|e| e.to_string())
            }
        }
    } else {
        Err("Nenhum dispositivo configurado.".to_string())
    }
}

impl YubiKeySlot {
    fn from_u8(v: u8) -> Self {
        match v {
            2 => YubiKeySlot::Slot2,
            _ => YubiKeySlot::Slot1,
        }
    }
}

// ============================================================================
// Recovery info
// ============================================================================

#[tauri::command]
pub fn hardware_keys_recovery_info(_state: State<'_, IntegrationsState>) -> Result<RecoveryInfo, String> {
    Ok(RecoveryInfo {
        has_recovery_method: false,
        recovery_method: None,
        backup_device_configured: false,
        requires_device_for_removal: true,
        warning_shown: false,
    })
}

