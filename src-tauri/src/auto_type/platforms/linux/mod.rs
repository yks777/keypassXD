//! Adaptadores Linux (X11 e Wayland).

pub mod x11;
pub mod wayland;

use crate::auto_type::errors::AutoTypeError;
use crate::auto_type::keyboard::{Key, KeyInput, KeyboardSimulator};
use crate::auto_type::window::{ActiveWindow, WindowDetector};

/// Cria o detector de janela ativa para Linux.
/// Prioriza X11; em Wayland retorna um detector com disponibilidade limitada.
pub fn create_detector() -> Result<Box<dyn WindowDetector>, AutoTypeError> {
    // Tenta X11 primeiro.
    if let Ok(det) = x11::X11WindowDetector::new() {
        return Ok(Box::new(det));
    }
    // Wayland: detecção limitada via portal/ambiente.
    Ok(Box::new(wayland::WaylandWindowDetector))
}

/// Cria o simulador de teclado para Linux.
/// Prioriza X11 (XTest); em Wayland retorna indisponível.
pub fn create_keyboard() -> Result<Box<dyn KeyboardSimulator>, AutoTypeError> {
    if let Ok(kb) = x11::X11Keyboard::new() {
        return Ok(Box::new(kb));
    }
    Ok(Box::new(wayland::WaylandKeyboard))
}
