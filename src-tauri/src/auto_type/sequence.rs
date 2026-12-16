//! Parser de sequências Auto-Type.
//! Converte strings como `{USERNAME}{TAB}{PASSWORD}{ENTER}` em uma lista de
//! `KeyInput`. Nenhum `eval` ou execução de shell é utilizado.

use crate::auto_type::errors::AutoTypeError;
use crate::auto_type::keyboard::{Field, Key, KeyInput};

/// Resultado do parsing de uma sequência.
#[derive(Debug, Clone)]
pub struct Sequence {
    pub tokens: Vec<KeyInput>,
    pub raw: String,
}

impl Sequence {
    pub fn new(raw: &str) -> Result<Self, AutoTypeError> {
        let tokens = parse(raw)?;
        Ok(Self {
            tokens,
            raw: raw.to_string(),
        })
    }

    pub fn is_empty(&self) -> bool {
        self.tokens.is_empty()
    }
}

/// Token reconhecido.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TokenKind {
    Username,
    Password,
    Url,
    Title,
    Totp,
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
    Wait(u64),
    Literal(char),
}

/// Converte uma string de sequência em KeyInputs.
fn parse(raw: &str) -> Result<Vec<KeyInput>, AutoTypeError> {
    let mut tokens = Vec::new();
    let chars: Vec<char> = raw.chars().collect();
    let mut i = 0;
    let mut literal_buf: Vec<char> = Vec::new();

    while i < chars.len() {
        if chars[i] == '{' {
            // Despeja buffer literal antes da chave.
            if !literal_buf.is_empty() {
                let text: String = literal_buf.drain(..).collect();
                tokens.push(KeyInput::Text(zeroize::Zeroizing::new(text)));
            }
            // Lê até o fechamento '}'.
            let mut j = i + 1;
            while j < chars.len() && chars[j] != '}' {
                j += 1;
            }
            if j >= chars.len() {
                return Err(AutoTypeError::InvalidSequence(
                    "Chave '{' não fechada com '}'.".to_string(),
                ));
            }
            let token = &chars[i + 1..j];
            let token_str: String = token.iter().collect();
            match parse_token(&token_str) {
                Some(TokenKind::Wait(ms)) => tokens.push(KeyInput::Wait(ms)),
                Some(kind) => tokens.push(key_input_for(kind)?),
                None => {
                    // Se não for um token conhecido, trata como literal.
                    for c in token_str.chars() {
                        literal_buf.push(c);
                    }
                    literal_buf.push('}');
                }
            }
            i = j + 1;
        } else {
            literal_buf.push(chars[i]);
            i += 1;
        }
    }
    if !literal_buf.is_empty() {
        let text: String = literal_buf.drain(..).collect();
        tokens.push(KeyInput::Text(zeroize::Zeroizing::new(text)));
    }
    Ok(tokens)
}

fn parse_token(s: &str) -> Option<TokenKind> {
    let upper = s.to_uppercase();
    match upper.as_str() {
        "USERNAME" => Some(TokenKind::Username),
        "PASSWORD" => Some(TokenKind::Password),
        "URL" => Some(TokenKind::Url),
        "TITLE" => Some(TokenKind::Title),
        "TOTP" => Some(TokenKind::Totp),
        "TAB" => Some(TokenKind::Tab),
        "ENTER" => Some(TokenKind::Enter),
        "SPACE" => Some(TokenKind::Space),
        "BACKSPACE" => Some(TokenKind::Backspace),
        "DELETE" => Some(TokenKind::Delete),
        "ESC" => Some(TokenKind::Escape),
        "UP" => Some(TokenKind::Up),
        "DOWN" => Some(TokenKind::Down),
        "LEFT" => Some(TokenKind::Left),
        "RIGHT" => Some(TokenKind::Right),
        "HOME" => Some(TokenKind::Home),
        "END" => Some(TokenKind::End),
        s if s.starts_with("WAIT:") => {
            let rest = &s[5..];
            rest.parse::<u64>().ok().map(TokenKind::Wait)
        }
        _ => None,
    }
}

fn key_input_for(kind: TokenKind) -> Result<KeyInput, AutoTypeError> {
    match kind {
        TokenKind::Username => Ok(KeyInput::Field(Field::Username)),
        TokenKind::Password => Ok(KeyInput::Field(Field::Password)),
        TokenKind::Url => Ok(KeyInput::Field(Field::Url)),
        TokenKind::Title => Ok(KeyInput::Field(Field::Title)),
        TokenKind::Totp => Ok(KeyInput::Field(Field::Totp)),
        TokenKind::Tab => Ok(KeyInput::Key(Key::Tab)),
        TokenKind::Enter => Ok(KeyInput::Key(Key::Enter)),
        TokenKind::Space => Ok(KeyInput::Key(Key::Space)),
        TokenKind::Backspace => Ok(KeyInput::Key(Key::Backspace)),
        TokenKind::Delete => Ok(KeyInput::Key(Key::Delete)),
        TokenKind::Escape => Ok(KeyInput::Key(Key::Escape)),
        TokenKind::Up => Ok(KeyInput::Key(Key::Up)),
        TokenKind::Down => Ok(KeyInput::Key(Key::Down)),
        TokenKind::Left => Ok(KeyInput::Key(Key::Left)),
        TokenKind::Right => Ok(KeyInput::Key(Key::Right)),
        TokenKind::Home => Ok(KeyInput::Key(Key::Home)),
        TokenKind::End => Ok(KeyInput::Key(Key::End)),
        TokenKind::Wait(ms) => Ok(KeyInput::Wait(ms)),
        TokenKind::Literal(_) => unreachable!(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_simple() {
        let seq = Sequence::new("{USERNAME}{TAB}{PASSWORD}{ENTER}").unwrap();
        assert_eq!(seq.tokens.len(), 4);
    }

    #[test]
    fn test_parse_literal_and_wait() {
        let seq = Sequence::new("hello{WAIT:500}{TAB}").unwrap();
        assert!(seq.tokens.len() >= 2);
        assert!(matches!(
            seq.tokens[1],
            KeyInput::Wait(500)
        ));
    }

    #[test]
    fn test_parse_unclosed_brace() {
        assert!(Sequence::new("{USERNAME").is_err());
    }

    #[test]
    fn test_parse_plain_text() {
        let seq = Sequence::new("just text").unwrap();
        assert_eq!(seq.tokens.len(), 1);
    }
}
