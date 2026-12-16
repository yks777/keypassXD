//! Adaptadores específicos de plataforma para o Auto-Type.

#[cfg(target_os = "linux")]
pub mod linux;

#[cfg(target_os = "windows")]
pub mod windows;

#[cfg(target_os = "macos")]
pub mod macos;

use crate::auto_type::errors::AutoTypeError;
use crate::auto_type::keyboard::{Key, KeyInput, KeyboardSimulator};
use crate::auto_type::window::{ActiveWindow, WindowDetector};

/// Cria o detector de janela ativa adequado para a plataforma atual.
pub fn create_window_detector() -> Result<Box<dyn WindowDetector>, AutoTypeError> {
    #[cfg(target_os = "linux")]
    {
        return linux::create_detector();
    }
    #[cfg(target_os = "windows")]
    {
        return windows::create_detector();
    }
    #[cfg(target_os = "macos")]
    {
        return macos::create_detector();
    }
    #[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
    {
        Err(AutoTypeError::Unavailable)
    }
}

/// Cria o simulador de teclado adequado para a plataforma atual.
pub fn create_keyboard() -> Result<Box<dyn KeyboardSimulator>, AutoTypeError> {
    #[cfg(target_os = "linux")]
    {
        return linux::create_keyboard();
    }
    #[cfg(target_os = "windows")]
    {
        return windows::create_keyboard();
    }
    #[cfg(target_os = "macos")]
    {
        return macos::create_keyboard();
    }
    #[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
    {
        Err(AutoTypeError::Unavailable)
    }
}

/// Detector placeholder que reporta indisponibilidade.
pub struct UnavailableDetector;

impl WindowDetector for UnavailableDetector {
    fn environment_name(&self) -> &'static str {
        "unavailable"
    }
    fn get_active_window(&self) -> Result<ActiveWindow, AutoTypeError> {
        Err(AutoTypeError::Unavailable)
    }
    fn is_supported(&self) -> bool {
        false
    }
}

/// Simulador placeholder que reporta indisponibilidade.
pub struct UnavailableKeyboard;

impl KeyboardSimulator for UnavailableKeyboard {
    fn environment_name(&self) -> &'static str {
        "unavailable"
    }
    fn is_supported(&self) -> bool {
        false
    }
    fn type_text(&self, _text: &str) -> Result<(), AutoTypeError> {
        Err(AutoTypeError::KeyboardUnavailable)
    }
    fn press_key(&self, _key: Key) -> Result<(), AutoTypeError> {
        Err(AutoTypeError::KeyboardUnavailable)
    }
    fn wait(&self, _millis: u64) -> Result<(), AutoTypeError> {
        Err(AutoTypeError::KeyboardUnavailable)
    }
}

impl ActiveWindow {
    pub fn unavailable() -> Self {
        Self {
            app_name: String::new(),
            window_title: String::new(),
            window_id: None,
            executable: None,
            bundle_identifier: None,
            process_id: None,
            focused: false,
            environment: "unavailable".to_string(),
        }
    }
}
