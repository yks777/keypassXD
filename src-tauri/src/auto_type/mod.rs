//! Auto-Type: preenchimento automático de credenciais em aplicativos desktop.
//!
//! Todas as operações ocorrem no backend Rust. O frontend nunca acessa
//! diretamente janelas, teclado ou atalhos globais do sistema.

mod authorization;
pub mod commands;
mod detection;
mod engine;
mod errors;
mod history;
mod keyboard;
mod matching;
mod sequence;
mod window;

mod platforms;

pub use authorization::{AppPolicy, AuthorizationStore, PolicyDecision};
pub use detection::EnvironmentInfo;
pub use engine::AutoTypeEngine;
pub use errors::AutoTypeError;
pub use history::{AutoTypeRecord, ExecutionMethod, HistoryStore, OperationResult};
pub use keyboard::{Field, Key, KeyInput, KeyboardSimulator};
pub use matching::{Confidence, CredentialCandidate, CredentialMatcher, MatchResult, MatchRule};
pub use sequence::Sequence;
pub use window::{ActiveWindow, WindowDetector};

pub use platforms::{create_keyboard, create_window_detector};
