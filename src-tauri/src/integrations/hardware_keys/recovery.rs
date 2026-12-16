//! Procedimento de recuperação para dispositivos de hardware.
//! O usuário deve ser informado dos riscos antes de ativar a proteção.

/// Informação de recuperação (não contém segredos previsíveis).
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct RecoveryInfo {
    pub has_recovery_method: bool,
    pub recovery_method: Option<String>, // "backup-device", "recovery-code", "master-password-fallback"
    pub backup_device_configured: bool,
    pub requires_device_for_removal: bool,
    pub warning_shown: bool,
}

impl Default for RecoveryInfo {
    fn default() -> Self {
        Self {
            has_recovery_method: false,
            recovery_method: None,
            backup_device_configured: false,
            requires_device_for_removal: true,
            warning_shown: false,
        }
    }
}

/// Verifica se a remoção de um fator obrigatório é permitida.
pub fn can_remove_factor(requires_auth: bool, authenticated: bool) -> bool {
    !requires_auth || authenticated
}

/// Gera um aviso de recuperação para exibição ao usuário.
pub fn recovery_warning() -> Vec<&'static str> {
    vec![
        "Se perder o dispositivo físico e não tiver um método de recuperação, não conseguirá desbloquear o cofre.",
        "Mantenha uma cópia de segurança do banco KDBX em local seguro.",
        "A senha mestra continua sendo um fator de desbloqueio; o dispositivo é uma camada adicional.",
        "Para trocar de dispositivo, é necessário desbloquear o cofre com o dispositivo original (ou método de recuperação).",
        "Não existe chave de recuperação fraca ou previsível neste sistema.",
    ]
}
