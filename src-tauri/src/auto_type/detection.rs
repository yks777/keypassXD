//! Detecção do ambiente gráfico e de plataforma para o Auto-Type.

use std::env;

/// Ambiente gráfico detectado.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Environment {
    X11,
    Wayland,
    Windows,
    MacOS,
    Unknown,
}

/// Informação do ambiente de execução.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct EnvironmentInfo {
    pub environment: Environment,
    pub is_wayland: bool,
    pub is_x11: bool,
    pub display: Option<String>,
    pub wayland_display: Option<String>,
    pub session_type: Option<String>,
    pub supports_window_detection: bool,
    pub supports_keyboard_simulation: bool,
}

impl EnvironmentInfo {
    pub fn detect() -> Self {
        let session_type = env::var("XDG_SESSION_TYPE").ok();
        let display = env::var("DISPLAY").ok();
        let wayland_display = env::var("WAYLAND_DISPLAY").ok();

        let (environment, is_wayland, is_x11) = match session_type.as_deref() {
            Some("wayland") => (Environment::Wayland, true, false),
            Some("x11") => (Environment::X11, false, true),
            _ => {
                if wayland_display.is_some() {
                    (Environment::Wayland, true, false)
                } else if display.is_some() {
                    (Environment::X11, false, true)
                } else {
                    (Environment::Unknown, false, false)
                }
            }
        };

        #[cfg(target_os = "windows")]
        {
            return EnvironmentInfo {
                environment: Environment::Windows,
                is_wayland: false,
                is_x11: false,
                display: None,
                wayland_display: None,
                session_type: Some("windows".to_string()),
                supports_window_detection: true,
                supports_keyboard_simulation: true,
            };
        }

        #[cfg(target_os = "macos")]
        {
            return EnvironmentInfo {
                environment: Environment::MacOS,
                is_wayland: false,
                is_x11: false,
                display: None,
                wayland_display: None,
                session_type: Some("macos".to_string()),
                supports_window_detection: true,
                supports_keyboard_simulation: true,
            };
        }

        let supports_window_detection = is_x11;
        let supports_keyboard_simulation = is_x11;

        EnvironmentInfo {
            environment,
            is_wayland,
            is_x11,
            display,
            wayland_display,
            session_type,
            supports_window_detection,
            supports_keyboard_simulation,
        }
    }

    pub fn available(&self) -> bool {
        self.supports_window_detection && self.supports_keyboard_simulation
    }
}
