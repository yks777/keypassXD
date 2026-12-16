//! Abstração de detecção da janela ativa.

use crate::auto_type::errors::AutoTypeError;

/// Metadados da janela ativa (não contém conteúdo do usuário).
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct ActiveWindow {
    pub app_name: String,
    pub window_title: String,
    pub window_id: Option<String>,
    pub executable: Option<String>,
    pub bundle_identifier: Option<String>,
    pub process_id: Option<u32>,
    pub focused: bool,
    pub environment: String,
}

/// Traits de detecção de janela ativa por plataforma.
pub trait WindowDetector: Send + Sync {
    fn environment_name(&self) -> &'static str;
    fn get_active_window(&self) -> Result<ActiveWindow, AutoTypeError>;
    fn is_supported(&self) -> bool;
}
