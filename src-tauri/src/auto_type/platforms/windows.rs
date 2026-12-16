//! Adaptador Windows: janela ativa via Win32 e simulação de teclado via SendInput.

use std::ptr;

use winapi::um::winuser::{
    GetForegroundWindow, GetWindowTextA, GetWindowTextLengthA, GetWindowThreadProcessId,
    GetClassNameA, SendInput, INPUT, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP,
    MapVirtualKeyA, VkKeyScanA,
};
use winapi::um::winnt::DWORD;
use winapi::shared::minwindef::{LPVOID, UINT};

use crate::auto_type::errors::AutoTypeError;
use crate::auto_type::keyboard::{Key, KeyInput, KeyboardSimulator};
use crate::auto_type::window::{ActiveWindow, WindowDetector};

/// Detector de janela ativa Windows.
pub struct WindowsWindowDetector;

impl WindowsWindowDetector {
    pub fn new() -> Self {
        Self
    }

    fn get_window_text(&self, hwnd: winapi::shared::windef::HWND) -> String {
        unsafe {
            let len = GetWindowTextLengthA(hwnd);
            if len == 0 {
                return String::new();
            }
            let mut buf: Vec<u8> = Vec::with_capacity((len + 1) as usize);
            let _ = GetWindowTextA(hwnd, buf.as_mut_ptr() as *mut i8, len + 1);
            buf.set_len(len as usize);
            String::from_utf8_lossy(&buf).into_owned()
        }
    }

    fn get_class_name(&self, hwnd: winapi::shared::windef::HWND) -> String {
        unsafe {
            let mut buf: Vec<u8> = Vec::with_capacity(256);
            let _ = GetClassNameA(hwnd, buf.as_mut_ptr() as *mut i8, 256);
            String::from_utf8_lossy(&buf).into_owned()
        }
    }

    fn get_process_id(&self, hwnd: winapi::shared::windef::HWND) -> Option<u32> {
        unsafe {
            let mut pid: DWORD = 0;
            GetWindowThreadProcessId(hwnd, &mut pid);
            if pid == 0 {
                None
            } else {
                Some(pid)
            }
        }
    }
}

impl Default for WindowsWindowDetector {
    fn default() -> Self {
        Self::new()
    }
}

impl WindowDetector for WindowsWindowDetector {
    fn environment_name(&self) -> &'static str {
        "windows"
    }

    fn get_active_window(&self) -> Result<ActiveWindow, AutoTypeError> {
        let hwnd = unsafe { GetForegroundWindow() };
        if hwnd.is_null() {
            return Err(AutoTypeError::ActiveWindowNotFound);
        }
        let title = self.get_window_text(hwnd);
        let class = self.get_class_name(hwnd);
        let pid = self.get_process_id(hwnd);
        Ok(ActiveWindow {
            app_name: class.clone(),
            window_title: title,
            window_id: Some(hwnd as usize).map(|v| v.to_string()),
            executable: Some(class),
            bundle_identifier: None,
            process_id: pid,
            focused: true,
            environment: "windows".to_string(),
        })
    }

    fn is_supported(&self) -> bool {
        true
    }
}

/// Simulador de teclado Windows via SendInput.
pub struct WindowsKeyboard;

impl WindowsKeyboard {
    pub fn new() -> Self {
        Self
    }

    fn vk_for_char(c: char) -> Option<(u16, bool)> {
        unsafe {
            let scan = VkKeyScanA(c as i8) as i16;
            let vk = (scan & 0xFF) as u16;
            let shift = ((scan >> 8) & 1) == 1;
            if vk == 0xFF {
                None
            } else {
                Some((vk, shift))
            }
        }
    }

    fn key_event(&self, vk: u16, scan: u16, flags: u32) {
        unsafe {
            let mut input = INPUT {
                type_: INPUT_KEYBOARD,
                anonymous: winapi::um::winuser::INPUT_anonymous {
                    ki: KEYBDINPUT {
                        wVk: vk,
                        wScan: scan,
                        dwFlags: flags,
                        time: 0,
                        dwExtraInfo: 0,
                    },
                },
            };
            SendInput(1, &mut input, std::mem::size_of::<INPUT>() as i32);
        }
    }

    fn press_and_release(&self, vk: u16, shift: bool) {
        if shift {
            self.key_event(0x10, 0, 0); // VK_SHIFT press
        }
        let scan = unsafe { MapVirtualKeyA(vk as u32, 0) } as u16;
        self.key_event(vk, scan, 0); // press
        self.key_event(vk, scan, KEYEVENTF_KEYUP); // release
        if shift {
            self.key_event(0x10, 0, KEYEVENTF_KEYUP); // VK_SHIFT release
        }
    }
}

impl KeyboardSimulator for WindowsKeyboard {
    fn environment_name(&self) -> &'static str {
        "windows"
    }

    fn is_supported(&self) -> bool {
        true
    }

    fn type_text(&self, text: &str) -> Result<(), AutoTypeError> {
        for c in text.chars() {
            if let Some((vk, shift)) = Self::vk_for_char(c) {
                self.press_and_release(vk, shift);
            }
        }
        Ok(())
    }

    fn press_key(&self, key: Key) -> Result<(), AutoTypeError> {
        let (vk, shift) = match key {
            Key::Tab => (0x09, false),
            Key::Enter => (0x0D, false),
            Key::Space => (0x20, false),
            Key::Backspace => (0x08, false),
            Key::Delete => (0x2E, false),
            Key::Escape => (0x1B, false),
            Key::Up => (0x26, false),
            Key::Down => (0x28, false),
            Key::Left => (0x25, false),
            Key::Right => (0x27, false),
            Key::Home => (0x24, false),
            Key::End => (0x23, false),
        };
        self.press_and_release(vk, shift);
        Ok(())
    }

    fn wait(&self, millis: u64) -> Result<(), AutoTypeError> {
        std::thread::sleep(std::time::Duration::from_millis(millis));
        Ok(())
    }
}

pub fn create_detector() -> Result<Box<dyn WindowDetector>, AutoTypeError> {
    Ok(Box::new(WindowsWindowDetector::new()))
}

pub fn create_keyboard() -> Result<Box<dyn KeyboardSimulator>, AutoTypeError> {
    Ok(Box::new(WindowsKeyboard::new()))
}
