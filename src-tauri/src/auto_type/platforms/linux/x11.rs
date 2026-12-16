//! Adaptador X11 para detecção de janela ativa e simulação de teclado.
//!
//! Utiliza x11rb para consulta de propriedades de janela (_NET_ACTIVE_WINDOW,
//! _NET_WM_NAME, WM_CLASS) e simulação de teclado via extensão XTest, com
//! resolução de keycodes através de XKeysymToKeycode (libX11 via FFI).

use std::os::raw::{c_char, c_int, c_long, c_uint, c_ulong};
use std::ptr;
use std::sync::Mutex;

use x11rb::connection::Connection;
use x11rb::protocol::xproto::*;

use crate::auto_type::errors::AutoTypeError;
use crate::auto_type::keyboard::{Key, KeyInput, KeyboardSimulator};
use crate::auto_type::window::{ActiveWindow, WindowDetector};

type Display = std::ffi::c_void;
type KeySym = c_ulong;
type KeyCode = c_uint;
type Bool = c_int;

extern "C" {
    fn XOpenDisplay(name: *const c_char) -> *mut Display;
    fn XCloseDisplay(display: *mut Display);
    fn XKeysymToKeycode(display: *mut Display, keysym: KeySym) -> KeyCode;
    fn XTestFakeKeyEvent(display: *mut Display, keycode: KeyCode, is_press: Bool, time: c_ulong) -> Bool;
}

const CURRENT_TIME: c_ulong = 0;
const TRUE: Bool = 1;
const FALSE: Bool = 0;

/// Conexão X11 compartilhada (aberta sob demanda).
struct X11Conn {
    conn: Mutex<Option<x11rb::rust_connection::RustConnection>>,
    display: *mut Display,
}

impl X11Conn {
    fn new() -> Result<Self, AutoTypeError> {
        let (conn, _screen) = x11rb::connect(None)
            .map_err(|e| AutoTypeError::WindowAccessFailed(format!("Não foi possível conectar ao X11: {}", e)))?;
        let display = unsafe { XOpenDisplay(ptr::null()) };
        if display.is_null() {
            return Err(AutoTypeError::WindowAccessFailed(
                "Não foi possível abrir o display X11 (libX11).".to_string(),
            ));
        }
        Ok(Self {
            conn: Mutex::new(Some(conn)),
            display,
        })
    }

    fn conn(&self) -> Result<std::sync::MutexGuard<'_, Option<x11rb::rust_connection::RustConnection>>, AutoTypeError> {
        self.conn.lock().map_err(|_| AutoTypeError::Internal("Lock da conexão X11 envenenado.".to_string()))
    }
}

impl Drop for X11Conn {
    fn drop(&mut self) {
        if !self.display.is_null() {
            unsafe { XCloseDisplay(self.display) };
        }
    }
}

// X11 display connections are thread-safe when accessed via the internal Mutex.
unsafe impl Send for X11Conn {}
unsafe impl Sync for X11Conn {}

/// Detector de janela ativa X11.
pub struct X11WindowDetector {
    conn: X11Conn,
}

impl X11WindowDetector {
    pub fn new() -> Result<Self, AutoTypeError> {
        Ok(Self { conn: X11Conn::new()? })
    }

    fn root_window(&self) -> Result<x11rb::protocol::xproto::Window, AutoTypeError> {
        let conn = self.conn.conn()?;
        let conn = conn.as_ref().ok_or(AutoTypeError::Internal("Conexão X11 ausente.".to_string()))?;
        let setup = conn.setup();
        Ok(setup.roots[0].root)
    }

    fn get_property_bytes(
        &self,
        window: Window,
        atom: Atom,
        r#type: Atom,
    ) -> Result<Vec<u8>, AutoTypeError> {
        let conn = self.conn.conn()?;
        let conn = conn.as_ref().ok_or(AutoTypeError::Internal("Conexão X11 ausente.".to_string()))?;
        let cookie = conn.get_property(false, window, atom, GetPropertyType::ANY, 0, 4096)
            .map_err(|e| AutoTypeError::WindowAccessFailed(format!("Falha ao ler propriedade X11: {}", e)))?;
        let reply = cookie.reply().map_err(|e| AutoTypeError::WindowAccessFailed(format!("Falha ao ler propriedade X11: {}", e)))?;
        Ok(reply.value.to_vec())
    }

    fn atom_for_name(&self, name: &str) -> Result<Atom, AutoTypeError> {
        let conn = self.conn.conn()?;
        let conn = conn.as_ref().ok_or(AutoTypeError::Internal("Conexão X11 ausente.".to_string()))?;
        let cookie = conn.intern_atom(false, name.as_bytes())
            .map_err(|e| AutoTypeError::WindowAccessFailed(format!("Falha ao internar átomo X11: {}", e)))?;
        let reply = cookie.reply().map_err(|e| AutoTypeError::WindowAccessFailed(format!("Falha ao internar átomo X11: {}", e)))?;
        Ok(reply.atom)
    }

    fn window_title(&self, window: Window) -> Result<String, AutoTypeError> {
        // Tenta _NET_WM_NAME (UTF8) primeiro, depois WM_NAME.
        let net_wm_name = self.atom_for_name("_NET_WM_NAME")?;
        let utf8_string = self.atom_for_name("UTF8_STRING")?;
        if let Ok(val) = self.get_property_bytes(window, net_wm_name, utf8_string) {
            if !val.is_empty() {
                return String::from_utf8(val).map_err(|_| AutoTypeError::Internal("Título da janela não é UTF-8.".to_string()));
            }
        }
        let wm_name = self.atom_for_name("WM_NAME")?;
        let wm_name_type = self.atom_for_name("STRING")?;
        if let Ok(val) = self.get_property_bytes(window, wm_name, wm_name_type) {
            if !val.is_empty() {
                return String::from_utf8(val).map_err(|_| AutoTypeError::Internal("Título da janela não é UTF-8.".to_string()));
            }
        }
        Ok(String::new())
    }

    fn window_class(&self, window: Window) -> Result<(Option<String>, Option<String>), AutoTypeError> {
        let wm_class = self.atom_for_name("WM_CLASS")?;
        let string = self.atom_for_name("STRING")?;
        if let Ok(val) = self.get_property_bytes(window, wm_class, string) {
            let text = String::from_utf8_lossy(&val);
            let mut parts = text.split('\0');
            let res_name = parts.next().map(|s| s.to_string()).filter(|s| !s.is_empty());
            let res_class = parts.next().map(|s| s.to_string()).filter(|s| !s.is_empty());
            return Ok((res_name, res_class));
        }
        Ok((None, None))
    }

    fn window_pid(&self, window: Window) -> Result<Option<u32>, AutoTypeError> {
        let net_wm_pid = self.atom_for_name("_NET_WM_PID")?;
        let cardinal = self.atom_for_name("CARDINAL")?;
        if let Ok(val) = self.get_property_bytes(window, net_wm_pid, cardinal) {
            if val.len() >= 4 {
                let pid = u32::from_le_bytes([val[0], val[1], val[2], val[3]]);
                return Ok(Some(pid));
            }
        }
        Ok(None)
    }
}

impl WindowDetector for X11WindowDetector {
    fn environment_name(&self) -> &'static str {
        "x11"
    }

    fn get_active_window(&self) -> Result<ActiveWindow, AutoTypeError> {
        let root = self.root_window()?;
        let net_active_window = self.atom_for_name("_NET_ACTIVE_WINDOW")?;
        let xroot_id = self.atom_for_name("XROOTPMAP_ID")?;
        // Tipo qualquer; o valor é a janela ativa.
        let val = self.get_property_bytes(root, net_active_window, xroot_id)?;
        if val.len() < 4 {
            return Err(AutoTypeError::ActiveWindowNotFound);
        }
        let active = u32::from_le_bytes([val[0], val[1], val[2], val[3]]);
        let window: x11rb::protocol::xproto::Window = active;

        let title = self.window_title(window)?;
        let (res_name, res_class) = self.window_class(window)?;
        let pid = self.window_pid(window)?;

        let executable = res_name.clone();
        let app_name = res_class.or(res_name).unwrap_or_else(|| "Desconhecido".to_string());

        Ok(ActiveWindow {
            app_name,
            window_title: title,
            window_id: Some(window.to_string()),
            executable,
            bundle_identifier: None,
            process_id: pid,
            focused: true,
            environment: "x11".to_string(),
        })
    }

    fn is_supported(&self) -> bool {
        true
    }
}

/// Simulador de teclado X11 via XTest.
pub struct X11Keyboard {
    conn: X11Conn,
}

impl X11Keyboard {
    pub fn new() -> Result<Self, AutoTypeError> {
        Ok(Self { conn: X11Conn::new()? })
    }

    fn keysym_for_char(c: char) -> KeySym {
        // X11 keysyms para caracteres ASCII coincidem com o código do caractere.
        c as KeySym
    }

    fn keycode_for_keysym(&self, keysym: KeySym) -> Result<KeyCode, AutoTypeError> {
        let code = unsafe { XKeysymToKeycode(self.conn.display, keysym) };
        if code == 0 {
            return Err(AutoTypeError::KeyboardFailed(format!("Não foi possível resolver keycode para keysym {}", keysym)));
        }
        Ok(code)
    }

    fn send_key(&self, keycode: KeyCode, is_press: bool) -> Result<(), AutoTypeError> {
        let press: Bool = if is_press { TRUE } else { FALSE };
        let result = unsafe { XTestFakeKeyEvent(self.conn.display, keycode, press, CURRENT_TIME) };
        if result == FALSE {
            return Err(AutoTypeError::KeyboardFailed("XTest recusou o evento de teclado.".to_string()));
        }
        Ok(())
    }

    fn press_and_release(&self, keycode: KeyCode) -> Result<(), AutoTypeError> {
        self.send_key(keycode, true)?;
        self.send_key(keycode, false)?;
        Ok(())
    }
}

impl KeyboardSimulator for X11Keyboard {
    fn environment_name(&self) -> &'static str {
        "x11"
    }

    fn is_supported(&self) -> bool {
        true
    }

    fn type_text(&self, text: &str) -> Result<(), AutoTypeError> {
        for c in text.chars() {
            let needs_shift = c.is_uppercase() || matches!(c, '!' | '@' | '#' | '$' | '%' | '^' | '&' | '*' | '(' | ')' | '_' | '+' | '{' | '}' | '|' | ':' | '"' | '~' | '<' | '>' | '?');
            let base = if needs_shift { c.to_lowercase().next().unwrap_or(c) } else { c };
            let keysym = Self::keysym_for_char(base);
            let keycode = self.keycode_for_keysym(keysym)?;
            if needs_shift {
                // Shift keycode: XK_Shift_L = 0xFFE1.
                let shift_kc = self.keycode_for_keysym(0xFFE1)?;
                self.send_key(shift_kc, true)?;
            }
            self.press_and_release(keycode)?;
            if needs_shift {
                let shift_kc = self.keycode_for_keysym(0xFFE1)?;
                self.send_key(shift_kc, false)?;
            }
        }
        Ok(())
    }

    fn press_key(&self, key: Key) -> Result<(), AutoTypeError> {
        let keysym = match key {
            Key::Tab => 0xFF09,      // XK_Tab
            Key::Enter => 0xFF0D,    // XK_Return
            Key::Space => 0x0020,    // XK_space
            Key::Backspace => 0xFF08, // XK_BackSpace
            Key::Delete => 0xFFFF,   // XK_Delete
            Key::Escape => 0xFF1B,   // XK_Escape
            Key::Up => 0xFF52,       // XK_Up
            Key::Down => 0xFF54,     // XK_Down
            Key::Left => 0xFF51,     // XK_Left
            Key::Right => 0xFF53,    // XK_Right
            Key::Home => 0xFF50,     // XK_Home
            Key::End => 0xFF57,      // XK_End
        };
        let keycode = self.keycode_for_key_sym(keysym)?;
        self.press_and_release(keycode)
    }

    fn wait(&self, millis: u64) -> Result<(), AutoTypeError> {
        std::thread::sleep(std::time::Duration::from_millis(millis));
        Ok(())
    }
}

impl X11Keyboard {
    fn keycode_for_key_sym(&self, keysym: KeySym) -> Result<KeyCode, AutoTypeError> {
        self.keycode_for_keysym(keysym)
    }
}
