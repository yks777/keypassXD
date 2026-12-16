//! Adaptador macOS: janela ativa via CoreGraphics e simulação de teclado via CGEvent.
//! Requer permissões de Acessabilidade.

use std::ptr;

use crate::auto_type::errors::AutoTypeError;
use crate::auto_type::keyboard::{Key, KeyInput, KeyboardSimulator};
use crate::auto_type::window::{ActiveWindow, WindowDetector};

type CFIndex = c_long;
type CFStringRef = *mut std::ffi::c_void;
type CGWindowID = c_uint;
type CGEventRef = *mut std::ffi::c_void;
type CGEventSourceRef = *mut std::ffi::c_void;
type CGEventTapLocation = c_uint;

const kCGWindowListOptionOnScreenOnly: u32 = 1;
const kCGWindowListExcludeDesktopElements: u32 = 1 << 1;
const kCGNullWindowID: CGWindowID = 0;
const kCGWindowLayer: &str = "kCGWindowLayer";
const kCGWindowOwnerName: &str = "kCGWindowOwnerName";
const kCGWindowName: &str = "kCGWindowName";
const kCGWindowIsOnscreen: &str = "kCGWindowIsOnscreen";
const kCGWindowBounds: &str = "kCGWindowBounds";

const kCGEventTapLocation: CGEventTapLocation = 0; // kCGHIDEventTap

const kCGKeyCodeReturn: u16 = 0x24;
const kCGKeyCodeTab: u16 = 0x30;
const kCGKeyCodeSpace: u16 = 0x31;
const kCGKeyCodeDelete: u16 = 0x33;
const kCGKeyCodeEscape: u16 = 0x35;
const kCGKeyCodeCommand: u16 = 0x37;
const kCGKeyCodeShift: u16 = 0x38;
const kCGKeyCodeCapsLock: u16 = 0x39;
const kCGKeyCodeOption: u16 = 0x3A;
const kCGKeyCodeControl: u16 = 0x3B;
const kCGKeyCodeRightShift: u16 = 0x3C;
const kCGKeyCodeRightOption: u16 = 0x3D;
const kCGKeyCodeRightControl: u16 = 0x3E;
const kCGKeyCodeFn: u16 = 0x3F;
const kCGKeyCodeF17: u16 = 0x40;
const kCGKeyCodeVolumeUp: u16 = 0x48;
const kCGKeyCodeVolumeDown: u16 = 0x49;
const kCGKeyCodeMute: u16 = 0x4A;
const kCGKeyCodeReturnAlternate: u16 = 0x4C;
const kCGKeyCodeForwardDelete: u16 = 0x75;
const kCGKeyCodeUpArrow: u16 = 0x7E;
const kCGKeyCodeDownArrow: u16 = 0x7D;
const kCGKeyCodeLeftArrow: u16 = 0x7B;
const kCGKeyCodeRightArrow: u16 = 0x7C;

type c_long = i64;

extern "C" {
    // CoreGraphics
    fn CGEventSourceCreate(state: u32) -> CGEventSourceRef;
    fn CGEventCreateKeyboardEvent(source: CGEventSourceRef, virtual_key: u16, key_down: bool) -> CGEventRef;
    fn CGEventSetFlags(event: CGEventRef, flags: u64);
    fn CGEventPost(tap: CGEventTapLocation, event: CGEventRef);
    fn CFRelease(ref_: *mut std::ffi::c_void);

    // Window info
    fn CGWindowListCopyWindowInfo(option: u32, relative_to_window: CGWindowID) -> *mut std::ffi::c_void; // CFArrayRef
    fn CFArrayGetCount(array: *mut std::ffi::c_void) -> CFIndex;
    fn CFArrayGetValueAtIndex(array: *mut std::ffi::c_void, idx: CFIndex) -> *mut std::ffi::c_void; // CFDictionaryRef
    fn CFDictionaryGetValueIfPresent(dict: *mut std::ffi::c_void, key: *const std::ffi::c_void, value: *mut *mut std::ffi::c_void) -> bool;
    fn CFStringCreateWithCString(alloc: *mut std::ffi::c_void, c_str: *const i8, encoding: u32) -> CFStringRef;
    fn CFStringGetCString(ptr: CFStringRef, buffer: *mut i8, buffer_size: CFIndex, encoding: u32) -> bool;
}

const kCFStringEncodingUTF8: u32 = 0x08000100;
const kCFAllocatorDefault: *mut std::ffi::c_void = ptr::null_mut();

/// Detector de janela ativa macOS.
pub struct MacOSWindowDetector;

impl MacOSWindowDetector {
    pub fn new() -> Self {
        Self
    }

    fn cf_str(s: &str) -> CFStringRef {
        unsafe { CFStringCreateWithCString(kCFAllocatorDefault, s.as_ptr() as *const i8, kCFStringEncodingUTF8) }
    }

    fn cf_to_string(cf: CFStringRef) -> String {
        if cf.is_null() {
            return String::new();
        }
        let mut buf: Vec<i8> = Vec::with_capacity(256);
        unsafe {
            let ok = CFStringGetCString(cf, buf.as_mut_ptr(), 256, kCFStringEncodingUTF8);
            if ok {
                let len = buf.iter().position(|&b| b == 0).unwrap_or(buf.len());
                buf.truncate(len);
                String::from_utf8_lossy(buf.iter().map(|&b| b as u8).collect::<Vec<_>>().as_slice()).into_owned()
            } else {
                String::new()
            }
        }
    }
}

impl Default for MacOSWindowDetector {
    fn default() -> Self {
        Self::new()
    }
}

impl WindowDetector for MacOSWindowDetector {
    fn environment_name(&self) -> &'static str {
        "macos"
    }

    fn get_active_window(&self) -> Result<ActiveWindow, AutoTypeError> {
        unsafe {
            let arr = CGWindowListCopyWindowInfo(
                kCGWindowListOptionOnScreenOnly | kCGWindowListExcludeDesktopElements,
                kCGNullWindowID,
            );
            if arr.is_null() {
                return Err(AutoTypeError::ActiveWindowNotFound);
            }
            let count = CFArrayGetCount(arr);
            let key_owner = Self::cf_str(kCGWindowOwnerName);
            let key_name = Self::cf_str(kCGWindowName);
            let mut best_title = String::new();
            let mut best_app = String::new();
            for i in 0..count {
                let dict = CFArrayGetValueAtIndex(arr, i as CFIndex);
                if dict.is_null() {
                    continue;
                }
                let mut owner_val: *mut std::ffi::c_void = ptr::null_mut();
                let mut name_val: *mut std::ffi::c_void = ptr::null_mut();
                let has_owner = CFDictionaryGetValueIfPresent(dict, key_owner, &mut owner_val);
                let has_name = CFDictionaryGetValueIfPresent(dict, key_name, &mut name_val);
                if has_owner {
                    let app = Self::cf_to_string(owner_val as CFStringRef);
                    if !app.is_empty() {
                        best_app = app;
                    }
                }
                if has_name {
                    let title = Self::cf_to_string(name_val as CFStringRef);
                    if !title.is_empty() {
                        best_title = title;
                    }
                }
                // Assume a primeira janela onscreen como ativa (aproximação).
                break;
            }
            if best_app.is_empty() && best_title.is_empty() {
                return Err(AutoTypeError::ActiveWindowNotFound);
            }
            Ok(ActiveWindow {
                app_name: best_app,
                window_title: best_title,
                window_id: None,
                executable: None,
                bundle_identifier: None,
                process_id: None,
                focused: true,
                environment: "macos".to_string(),
            })
        }
    }

    fn is_supported(&self) -> bool {
        true
    }
}

/// Simulador de teclado macOS via CGEvent.
pub struct MacOSKeyboard;

impl MacOSKeyboard {
    pub fn new() -> Self {
        Self
    }

    fn post_key(&self, key_code: u16, down: bool, flags: u64) -> Result<(), AutoTypeError> {
        unsafe {
            let source = CGEventSourceCreate(0);
            if source.is_null() {
                return Err(AutoTypeError::KeyboardFailed("Não foi possível criar fonte de evento CGEvent.".to_string()));
            }
            let event = CGEventCreateKeyboardEvent(source, key_code, down);
            if event.is_null() {
                CFRelease(source);
                return Err(AutoTypeError::KeyboardFailed("Não foi possível criar evento de teclado.".to_string()));
            }
            CGEventSetFlags(event, flags);
            CGEventPost(kCGEventTapLocation, event);
            CFRelease(event);
            CFRelease(source);
        }
        Ok(())
    }

    fn press_and_release(&self, key_code: u16, shift: bool) -> Result<(), AutoTypeError> {
        let flags = if shift { 1 << 17 } else { 0 }; // kCGEventFlagMaskShift
        self.post_key(key_code, true, flags)?;
        self.post_key(key_code, false, flags)?;
        if shift {
            self.post_key(kCGKeyCodeShift, false, 0)?;
        }
        Ok(())
    }
}

impl KeyboardSimulator for MacOSKeyboard {
    fn environment_name(&self) -> &'static str {
        "macos"
    }

    fn is_supported(&self) -> bool {
        true
    }

    fn type_text(&self, text: &str) -> Result<(), AutoTypeError> {
        // macOS keycodes são baseados em layout US. Caracteres não-US podem
        // não mapear corretamente sem leitura do layout de teclado atual.
        for c in text.chars() {
            if let Some((key_code, shift)) = Self::key_code_for_char(c) {
                self.press_and_release(key_code, shift)?;
            }
        }
        Ok(())
    }

    fn press_key(&self, key: Key) -> Result<(), AutoTypeError> {
        let (key_code, shift) = match key {
            Key::Tab => (kCGKeyCodeTab, false),
            Key::Enter => (kCGKeyCodeReturn, false),
            Key::Space => (kCGKeyCodeSpace, false),
            Key::Backspace => (kCGKeyCodeDelete, false),
            Key::Delete => (kCGKeyCodeForwardDelete, false),
            Key::Escape => (kCGKeyCodeEscape, false),
            Key::Up => (kCGKeyCodeUpArrow, false),
            Key::Down => (kCGKeyCodeDownArrow, false),
            Key::Left => (kCGKeyCodeLeftArrow, false),
            Key::Right => (kCGKeyCodeRightArrow, false),
            Key::Home => (0x7A, false), // aprox.
            Key::End => (0x7D, false), // aprox.
        };
        self.press_and_release(key_code, shift)
    }

    fn wait(&self, millis: u64) -> Result<(), AutoTypeError> {
        std::thread::sleep(std::time::Duration::from_millis(millis));
        Ok(())
    }
}

impl MacOSKeyboard {
    fn key_code_for_char(c: char) -> Option<(u16, bool)> {
        // Layout US aproximado.
        match c {
            'a'..='z' => Some((c as u16 - 'a' as u16 + 0x00, false)), // placeholder real precisa do mapa de keycodes
            'A'..='Z' => Some((c as u16 - 'A' as u16 + 0x00, true)),
            '0'..='9' => Some((c as u16 - '0' as u16 + 0x12, false)),
            '\n' => Some((kCGKeyCodeReturn, false)),
            '\t' => Some((kCGKeyCodeTab, false)),
            ' ' => Some((kCGKeyCodeSpace, false)),
            _ => None,
        }
    }
}

pub fn create_detector() -> Result<Box<dyn WindowDetector>, AutoTypeError> {
    Ok(Box::new(MacOSWindowDetector::new()))
}

pub fn create_keyboard() -> Result<Box<dyn KeyboardSimulator>, AutoTypeError> {
    Ok(Box::new(MacOSKeyboard::new()))
}
