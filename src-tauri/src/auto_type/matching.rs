//! Correspondência de credenciais para a janela ativa.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Uma credencial candidata encontrada no cofre.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CredentialCandidate {
    pub entry_id: String,
    pub title: String,
    pub username: String,
    pub url: String,
    pub group_path: String,
    pub confidence: Confidence,
}

/// Nível de confiança da correspondência.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Confidence {
    None = 0,
    Low = 1,
    Medium = 2,
    High = 3,
    Exact = 4,
}

/// Regra de correspondência associada a uma entrada.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MatchRule {
    pub entry_id: String,
    pub app_name: Option<String>,
    pub executable: Option<String>,
    pub bundle_identifier: Option<String>,
    pub window_title_pattern: Option<String>,
    pub enabled: bool,
}

/// Resultado da correspondência.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MatchResult {
    pub candidates: Vec<CredentialCandidate>,
    pub best: Option<CredentialCandidate>,
    pub ambiguous: bool,
}

impl MatchResult {
    pub fn empty() -> Self {
        Self {
            candidates: Vec::new(),
            best: None,
            ambiguous: false,
        }
    }
}

/// Correspondente de credenciais.
pub struct CredentialMatcher {
    rules: HashMap<String, MatchRule>,
}

impl Default for CredentialMatcher {
    fn default() -> Self {
        Self::new()
    }
}

impl CredentialMatcher {
    pub fn new() -> Self {
        Self {
            rules: HashMap::new(),
        }
    }

    pub fn add_rule(&mut self, rule: MatchRule) {
        self.rules.insert(rule.entry_id.clone(), rule);
    }

    pub fn remove_rule(&mut self, entry_id: &str) {
        self.rules.remove(entry_id);
    }

    pub fn list_rules(&self) -> Vec<MatchRule> {
        self.rules.values().cloned().collect()
    }

    /// Corresponde a janela ativa contra as entradas disponíveis.
    pub fn match_window(
        &self,
        window: &crate::auto_type::window::ActiveWindow,
        entries: &[crate::dto::EntrySummary],
    ) -> MatchResult {
        let mut candidates: Vec<CredentialCandidate> = Vec::new();

        for entry in entries {
            let confidence = self.score_entry(entry, window);
            if confidence > Confidence::None {
                candidates.push(CredentialCandidate {
                    entry_id: entry.id.clone(),
                    title: entry.title.clone(),
                    username: entry.username.clone(),
                    url: entry.url.clone(),
                    group_path: entry.group_path.clone(),
                    confidence,
                });
            }
        }

        candidates.sort_by(|a, b| b.confidence.cmp(&a.confidence));

        let best = candidates.first().cloned();
        let ambiguous = candidates.len() > 1
            && candidates.get(0).map(|c| c.confidence)
                == candidates.get(1).map(|c| c.confidence)
            && candidates.get(0).map(|c| c.confidence) > Some(Confidence::None);

        MatchResult {
            candidates,
            best,
            ambiguous,
        }
    }

    fn score_entry(&self, entry: &crate::dto::EntrySummary, window: &crate::auto_type::window::ActiveWindow) -> Confidence {
        // Regra manual tem prioridade.
        if let Some(rule) = self.rules.get(&entry.id) {
            if rule.enabled {
                if let Some(app) = &rule.app_name {
                    if app == &window.app_name {
                        return Confidence::Exact;
                    }
                }
                if let Some(exe) = &rule.executable {
                    if let Some(w_exe) = &window.executable {
                        if exe == w_exe {
                            return Confidence::Exact;
                        }
                    }
                }
                if let Some(bundle) = &rule.bundle_identifier {
                    if let Some(w_bundle) = &window.bundle_identifier {
                        if bundle == w_bundle {
                            return Confidence::Exact;
                        }
                    }
                }
                if let Some(pattern) = &rule.window_title_pattern {
                    if window.window_title.contains(pattern) {
                        return Confidence::High;
                    }
                }
            }
        }

        let mut score = Confidence::None;

        // Correspondência de aplicação.
        if !window.app_name.is_empty() {
            let title_lower = entry.title.to_lowercase();
            let app_lower = window.app_name.to_lowercase();
            if title_lower.contains(&app_lower) || app_lower.contains(&title_lower) {
                score = score.max(Confidence::Medium);
            }
        }

        // URL no título da janela.
        if !entry.url.is_empty() && !window.window_title.is_empty() {
            if window.window_title.to_lowercase().contains(&entry.url.to_lowercase()) {
                score = score.max(Confidence::Medium);
            }
        }

        // Título da janela corresponde ao título da entrada.
        if !entry.title.is_empty() && !window.window_title.is_empty() {
            if window.window_title.contains(&entry.title) {
                score = score.max(Confidence::High);
            }
        }

        score
    }
}
