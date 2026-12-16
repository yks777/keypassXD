//! Adaptador Wayland (detecção limitada via ambiente/portal).

use crate::auto_type::errors::AutoTypeError;
use crate::auto_type::keyboard::{Key, KeyInput, KeyboardSimulator};
use crate::auto_type::window::{ActiveWindow, WindowDetector};

/// Detector Wayland: não é possível identificar janelas de terceiros de forma
/// confiável sem cooperação do compositor/XDG Desktop Portal.
pub struct WaylandWindowDetector;

impl WindowDetector for WaylandWindowDetector {
    fn environment_name(&self) -> &'static str {
        "wayland"
    }

    fn get_active_window(&self) -> Result<ActiveWindow, AutoTypeError> {
        Err(AutoTypeError::WindowAccessFailed(
            "Wayland não expõe a janela ativa de terceiros sem XDG Desktop Portal ou suporte do compositor. Use o modo de seleção manual de credenciais.".to_string(),
        ))
    }

    fn is_supported(&self) -> bool {
        false
    }
}

/// Teclado Wayland: simulação global de teclado não é permitida em Wayland.
pub struct WaylandKeyboard;

impl KeyboardSimulator for WaylandKeyboard {
    fn environment_name(&self) -> &'static str {
        "wayland"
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
