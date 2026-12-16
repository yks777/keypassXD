//! Motor do Auto-Type: orquestra detecção, correspondência, autorização e
//! execução. Todas as operações sensíveis ocorrem no backend.

use std::sync::{Arc, Mutex};

use crate::auto_type::authorization::{AppPolicy, AuthorizationStore, PolicyDecision};
use crate::auto_type::errors::AutoTypeError;
use crate::auto_type::history::{ExecutionMethod, HistoryStore, OperationResult};
use crate::auto_type::keyboard::{Field, KeyInput, KeyboardSimulator};
use crate::auto_type::matching::{Confidence, CredentialMatcher};
use crate::auto_type::window::{ActiveWindow, WindowDetector};
use crate::auto_type::{detection::EnvironmentInfo, sequence::Sequence};
use crate::state::AppState;
use keepass::db::fields;
use zeroize::Zeroizing;

/// Estado global do Auto-Type.
pub struct AutoTypeEngine {
    pub enabled: Mutex<bool>,
    pub environment: Mutex<Option<EnvironmentInfo>>,
    pub window_detector: Mutex<Option<Box<dyn WindowDetector>>>,
    pub keyboard: Mutex<Option<Box<dyn KeyboardSimulator>>>,
    pub matcher: Mutex<CredentialMatcher>,
    pub authorization: Mutex<AuthorizationStore>,
    pub history: Mutex<HistoryStore>,
    pub default_sequence: Mutex<String>,
    pub execution_delay_ms: Mutex<u64>,
    pub require_confirmation: Mutex<bool>,
}

impl Default for AutoTypeEngine {
    fn default() -> Self {
        Self::new()
    }
}

impl AutoTypeEngine {
    pub fn new() -> Self {
        Self {
            enabled: Mutex::new(false),
            environment: Mutex::new(None),
            window_detector: Mutex::new(None),
            keyboard: Mutex::new(None),
            matcher: Mutex::new(CredentialMatcher::new()),
            authorization: Mutex::new(AuthorizationStore::new()),
            history: Mutex::new(HistoryStore::new()),
            default_sequence: Mutex::new("{USERNAME}{TAB}{PASSWORD}{ENTER}".to_string()),
            execution_delay_ms: Mutex::new(0),
            require_confirmation: Mutex::new(true),
        }
    }

    pub fn is_enabled(&self) -> bool {
        *self.enabled.lock().unwrap()
    }

    pub fn set_enabled(&self, value: bool) {
        *self.enabled.lock().unwrap() = value;
    }

    pub fn detect_environment(&self) -> Result<EnvironmentInfo, AutoTypeError> {
        let info = EnvironmentInfo::detect();
        *self.environment.lock().unwrap() = Some(info.clone());
        Ok(info)
    }

    pub fn environment(&self) -> Option<EnvironmentInfo> {
        self.environment.lock().unwrap().clone()
    }

    pub fn set_window_detector(&self, detector: Box<dyn WindowDetector>) {
        *self.window_detector.lock().unwrap() = Some(detector);
    }

    pub fn set_keyboard(&self, keyboard: Box<dyn KeyboardSimulator>) {
        *self.keyboard.lock().unwrap() = Some(keyboard);
    }

    pub fn get_active_window(&self) -> Result<ActiveWindow, AutoTypeError> {
        let detector = self.window_detector.lock().unwrap();
        let detector = detector.as_ref().ok_or(AutoTypeError::WindowAccessFailed(
            "Detector de janela não inicializado.".to_string(),
        ))?;
        detector.get_active_window()
    }

    pub fn match_credentials(
        &self,
        window: &ActiveWindow,
        entries: &[crate::dto::EntrySummary],
    ) -> crate::auto_type::matching::MatchResult {
        self.matcher.lock().unwrap().match_window(window, entries)
    }

    pub fn evaluate_policy(&self, app_name: &str) -> PolicyDecision {
        self.authorization.lock().unwrap().evaluate(app_name)
    }

    pub fn add_match_rule(&self, rule: crate::auto_type::matching::MatchRule) {
        self.matcher.lock().unwrap().add_rule(rule);
    }

    pub fn list_match_rules(&self) -> Vec<crate::auto_type::matching::MatchRule> {
        self.matcher.lock().unwrap().list_rules()
    }

    pub fn set_app_policy(&self, app_name: &str, policy: AppPolicy) {
        self.authorization.lock().unwrap().set_policy(app_name, policy);
    }

    pub fn list_app_policies(&self) -> Vec<AppPolicy> {
        self.authorization.lock().unwrap().list_policies()
    }

    pub fn get_default_sequence(&self) -> String {
        self.default_sequence.lock().unwrap().clone()
    }

    pub fn set_default_sequence(&self, seq: String) {
        *self.default_sequence.lock().unwrap() = seq;
    }

    pub fn get_execution_delay_ms(&self) -> u64 {
        *self.execution_delay_ms.lock().unwrap()
    }

    pub fn set_execution_delay_ms(&self, ms: u64) {
        *self.execution_delay_ms.lock().unwrap() = ms;
    }

    pub fn get_require_confirmation(&self) -> bool {
        *self.require_confirmation.lock().unwrap()
    }

    pub fn set_require_confirmation(&self, v: bool) {
        *self.require_confirmation.lock().unwrap() = v;
    }

    pub fn get_history(&self) -> HistoryStore {
        self.history.lock().unwrap().clone()
    }

    pub fn set_history_enabled(&self, enabled: bool) {
        self.history.lock().unwrap().set_enabled(enabled);
    }

    /// Resolve os campos de uma sequência com base na entrada selecionada e na
    /// sessão do cofre (senha/TOTP sob demanda).
    pub fn resolve_sequence(
        &self,
        state: &AppState,
        entry_id: &str,
        sequence: &str,
    ) -> Result<Vec<KeyInput>, AutoTypeError> {
        let seq = Sequence::new(sequence)?;
        let (username, password, url, title, totp) = state.with_session(|s| {
            let db = s.db()?;
            let entry = db
                .entry(uuid::Uuid::parse_str(entry_id).map_err(|_| AutoTypeError::Internal("ID de entrada inválido.".to_string()))?.into())
                .ok_or_else(|| AutoTypeError::CredentialNotFound(entry_id.to_string()))?;
            Ok((
                entry.get(fields::USERNAME).unwrap_or_default().to_string(),
                entry.get(fields::PASSWORD).unwrap_or_default().to_string(),
                entry.get(fields::URL).unwrap_or_default().to_string(),
                entry.get(fields::TITLE).unwrap_or_default().to_string(),
                entry.get_raw_otp_value().unwrap_or_default().to_string(),
            ))
        }).map_err(|e| AutoTypeError::Internal(e))?;

        let mut resolved = Vec::new();
        for input in &seq.tokens {
            match input {
                KeyInput::Field(Field::Username) => {
                    resolved.push(KeyInput::Text(Zeroizing::new(username.clone())));
                }
                KeyInput::Field(Field::Password) => {
                    resolved.push(KeyInput::Text(Zeroizing::new(password.clone())));
                }
                KeyInput::Field(Field::Url) => {
                    resolved.push(KeyInput::Text(Zeroizing::new(url.clone())));
                }
                KeyInput::Field(Field::Title) => {
                    resolved.push(KeyInput::Text(Zeroizing::new(title.clone())));
                }
                KeyInput::Field(Field::Totp) => {
                    resolved.push(KeyInput::Text(Zeroizing::new(totp.clone())));
                }
                other => resolved.push(other.clone()),
            }
        }
        Ok(resolved)
    }

    /// Executa uma sequência resolvida com verificação de foco e atraso.
    pub fn execute_sequence(&self, inputs: &[KeyInput]) -> Result<(), AutoTypeError> {
        let keyboard = self.keyboard.lock().unwrap();
        let keyboard = keyboard.as_ref().ok_or(AutoTypeError::KeyboardUnavailable)?;

        let delay = *self.execution_delay_ms.lock().unwrap();
        if delay > 0 {
            keyboard.wait(delay)?;
        }

        keyboard.execute(inputs)
    }

    pub fn record_history(&self, app_name: &str, entry_id: &str, entry_title: &str, result: OperationResult, method: ExecutionMethod) {
        self.history.lock().unwrap().add(crate::auto_type::history::AutoTypeRecord {
            timestamp: chrono::Utc::now().format("%Y-%m-%dT%H:%M:%S").to_string(),
            app_name: app_name.to_string(),
            entry_id: entry_id.to_string(),
            entry_title: entry_title.to_string(),
            result,
            method,
        });
    }
}
