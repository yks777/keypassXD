//! Abstração de simulação de entrada de teclado.

use crate::auto_type::errors::AutoTypeError;
use zeroize::Zeroizing;

/// Uma entrada a ser executada: texto literal, tecla especial, pausa ou um
/// campo de credencial que será resolvido no momento da execução.
#[derive(Debug, Clone)]
pub enum KeyInput {
    /// Texto literal (caracteres).
    Text(Zeroizing<String>),
    /// Tecla especial (Enter, Tab, etc.).
    Key(Key),
    /// Pausa em milissegundos.
    Wait(u64),
    /// Campo de credencial resolvido na execução.
    Field(Field),
}

/// Campo de credencial a ser preenchido.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Field {
    Username,
    Password,
    Url,
    Title,
    Totp,
}

/// Teclas especiais suportadas.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Key {
    Tab,
    Enter,
    Space,
    Backspace,
    Delete,
    Escape,
    Up,
    Down,
    Left,
    Right,
    Home,
    End,
}

/// Traits de simulação de teclado por plataforma.
pub trait KeyboardSimulator: Send + Sync {
    fn environment_name(&self) -> &'static str;
    fn is_supported(&self) -> bool;
    fn type_text(&self, text: &str) -> Result<(), AutoTypeError>;
    fn press_key(&self, key: Key) -> Result<(), AutoTypeError>;
    fn wait(&self, millis: u64) -> Result<(), AutoTypeError>;
    /// Executa uma lista de entradas de teclado em ordem.
    fn execute(&self, inputs: &[KeyInput]) -> Result<(), AutoTypeError> {
        for input in inputs {
            match input {
                KeyInput::Text(t) => self.type_text(t)?,
                KeyInput::Key(k) => self.press_key(*k)?,
                KeyInput::Wait(m) => self.wait(*m)?,
                KeyInput::Field(_) => {
                    // Campos são resolvidos pelo executor antes de chegar aqui.
                    return Err(AutoTypeError::Internal(
                        "Campo de credencial não resolvido antes da execução.".to_string(),
                    ));
                }
            }
        }
        Ok(())
    }
}
