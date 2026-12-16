//! Comandos Tauri do Auto-Type.
//! Todas as operações sensíveis passam pelo backend; o frontend nunca acessa
//! diretamente janelas, teclado ou atalhos globais do sistema.

use serde::{Deserialize, Serialize};
use tauri::State;

use crate::auto_type::authorization::{AppPolicy, PolicyDecision};
use crate::auto_type::engine::AutoTypeEngine;
use crate::auto_type::errors::AutoTypeError;
use crate::auto_type::history::{AutoTypeRecord, ExecutionMethod, OperationResult};
use crate::auto_type::keyboard::{KeyInput};
use crate::auto_type::matching::{CredentialCandidate, MatchResult};
use crate::auto_type::sequence::Sequence;
use crate::auto_type::window::ActiveWindow;
use crate::state::AppState;

pub struct AutoTypeState {
    pub engine: AutoTypeEngine,
}

impl Default for AutoTypeState {
    fn default() -> Self {
        Self {
            engine: AutoTypeEngine::new(),
        }
    }
}

// ============================================================================
// DTOs
// ============================================================================

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AutoTypeStatusDto {
    pub enabled: bool,
    pub environment: Option<crate::auto_type::detection::EnvironmentInfo>,
    pub window_detection_available: bool,
    pub keyboard_available: bool,
    pub default_sequence: String,
    pub execution_delay_ms: u64,
    pub require_confirmation: bool,
    pub history_enabled: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ActiveWindowDto {
    pub app_name: String,
    pub window_title: String,
    pub window_id: Option<String>,
    pub executable: Option<String>,
    pub bundle_identifier: Option<String>,
    pub process_id: Option<u32>,
    pub focused: bool,
    pub environment: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MatchResultDto {
    pub candidates: Vec<CredentialCandidateDto>,
    pub best: Option<CredentialCandidateDto>,
    pub ambiguous: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CredentialCandidateDto {
    pub entry_id: String,
    pub title: String,
    pub username: String,
    pub url: String,
    pub group_path: String,
    pub confidence: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppPolicyDto {
    pub app_name: String,
    pub require_confirmation: bool,
    pub allow_automatic: bool,
    pub blocked: bool,
    pub trusted: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MatchRuleDto {
    pub entry_id: String,
    pub app_name: Option<String>,
    pub executable: Option<String>,
    pub bundle_identifier: Option<String>,
    pub window_title_pattern: Option<String>,
    pub enabled: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PolicyDecisionDto {
    pub allowed: bool,
    pub require_confirmation: bool,
    pub blocked: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HistoryRecordDto {
    pub timestamp: String,
    pub app_name: String,
    pub entry_id: String,
    pub entry_title: String,
    pub result: String,
    pub method: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExecuteRequest {
    pub entry_id: String,
    pub sequence: Option<String>,
}

// ============================================================================
// Comandos
// ============================================================================

#[tauri::command]
pub fn auto_type_status(state: State<'_, AutoTypeState>) -> Result<AutoTypeStatusDto, String> {
    let engine = &state.engine;
    let env = engine.environment();
    let window_det = engine.window_detector.lock().unwrap();
    let keyboard = engine.keyboard.lock().unwrap();
    Ok(AutoTypeStatusDto {
        enabled: engine.is_enabled(),
        environment: env,
        window_detection_available: window_det.as_ref().map(|d| d.is_supported()).unwrap_or(false),
        keyboard_available: keyboard.as_ref().map(|k| k.is_supported()).unwrap_or(false),
        default_sequence: engine.get_default_sequence(),
        execution_delay_ms: engine.get_execution_delay_ms(),
        require_confirmation: engine.get_require_confirmation(),
        history_enabled: engine.get_history().is_enabled(),
    })
}

#[tauri::command]
pub fn auto_type_set_enabled(state: State<'_, AutoTypeState>, enabled: bool) -> Result<bool, String> {
    let engine = &state.engine;
    engine.set_enabled(enabled);
    Ok(engine.is_enabled())
}

#[tauri::command]
pub fn auto_type_detect_environment(state: State<'_, AutoTypeState>) -> Result<crate::auto_type::detection::EnvironmentInfo, String> {
    let engine = &state.engine;
    engine.detect_environment().map_err(|e| e.to_string())
}

#[tauri::command]
pub fn auto_type_get_active_window(state: State<'_, AutoTypeState>) -> Result<ActiveWindowDto, String> {
    let engine = &state.engine;
    let window = engine.get_active_window().map_err(|e| e.to_string())?;
    Ok(ActiveWindowDto {
        app_name: window.app_name,
        window_title: window.window_title,
        window_id: window.window_id,
        executable: window.executable,
        bundle_identifier: window.bundle_identifier,
        process_id: window.process_id,
        focused: window.focused,
        environment: window.environment,
    })
}

#[tauri::command]
pub fn auto_type_match(
    state: State<'_, AutoTypeState>,
    app_state: tauri::State<'_, AppState>,
    entry_ids: Option<Vec<String>>,
) -> Result<MatchResultDto, String> {
    let engine = &state.engine;
    let window = engine.get_active_window().map_err(|e| e.to_string())?;

    // Recupera entradas do cofre (precisa estar desbloqueado).
    let entries: Vec<crate::dto::EntrySummary> = app_state
        .with_session(|session| {
            let db = session.db()?;
            // Usa todas as entradas da árvore para correspondência.
            let mut out = Vec::new();
            collect_entries(db, &db.root(), &mut out);
            Ok::<Vec<crate::dto::EntrySummary>, String>(out)
        })
        .map_err(|e| e.to_string())?;

    let result = engine.match_credentials(&window, &entries);

    Ok(MatchResultDto {
        candidates: result.candidates.into_iter().map(|c| CredentialCandidateDto {
            entry_id: c.entry_id,
            title: c.title,
            username: c.username,
            url: c.url,
            group_path: c.group_path,
            confidence: format!("{:?}", c.confidence),
        }).collect(),
        best: result.best.map(|c| CredentialCandidateDto {
            entry_id: c.entry_id,
            title: c.title,
            username: c.username,
            url: c.url,
            group_path: c.group_path,
            confidence: format!("{:?}", c.confidence),
        }),
        ambiguous: result.ambiguous,
    })
}

fn collect_entries(db: &keepass::db::Database, group: &keepass::db::GroupRef<'_>, out: &mut Vec<crate::dto::EntrySummary>) {
    for entry in group.entries() {
        out.push(crate::dto::summary_of(&entry));
    }
    for subgroup in group.groups() {
        collect_entries(db, &subgroup, out);
    }
}

#[tauri::command]
pub fn auto_type_execute(
    state: State<'_, AutoTypeState>,
    app_state: tauri::State<'_, AppState>,
    req: ExecuteRequest,
) -> Result<String, String> {
    let engine = &state.engine;

    // Verifica se o cofre está desbloqueado.
    let _session = app_state.with_session(|session| {
        if session.is_locked() {
            return Err(AutoTypeError::VaultLocked.to_string());
        }
        Ok::<(), String>(())
    }).map_err(|e| e.to_string())?;

    // Identifica janela ativa.
    let window = engine.get_active_window().map_err(|e| e.to_string())?;

    // Política da aplicação.
    let decision = engine.evaluate_policy(&window.app_name);
    if !decision.is_allowed() {
        engine.record_history(&window.app_name, &req.entry_id, "", OperationResult::Blocked, ExecutionMethod::Manual);
        return Err("Aplicação bloqueada pela política de Auto-Type.".to_string());
    }

    // Resolve a sequência com os campos da entrada.
    let sequence = req.sequence.unwrap_or_else(|| engine.get_default_sequence());
    let inputs = engine.resolve_sequence(&app_state, &req.entry_id, &sequence)
        .map_err(|e| e.to_string())?;

    // Executa.
    engine.execute_sequence(&inputs).map_err(|e| e.to_string())?;

    // Busca título da entrada para histórico.
    let entry_title = app_state.with_session(|session| {
        let db = session.db()?;
        let id = uuid::Uuid::parse_str(&req.entry_id).map_err(|_| "ID inválido".to_string())?;
        let entry = db.entry(id.into()).ok_or_else(|| "Entrada não encontrada".to_string())?;
        Ok(entry.get(keepass::db::fields::TITLE).unwrap_or_default().to_string())
    }).map_err(|e| e.to_string())?;

    engine.record_history(&window.app_name, &req.entry_id, &entry_title, OperationResult::Success, ExecutionMethod::Manual);

    Ok("Preenchimento executado com sucesso.".to_string())
}

#[tauri::command]
pub fn auto_type_get_default_sequence(state: State<'_, AutoTypeState>) -> Result<String, String> {
    Ok(state.engine.get_default_sequence())
}

#[tauri::command]
pub fn auto_type_set_default_sequence(state: State<'_, AutoTypeState>, sequence: String) -> Result<String, String> {
    // Valida a sintaxe da sequência sem executar.
    let _ = Sequence::new(&sequence).map_err(|e| e.to_string())?;
    state.engine.set_default_sequence(sequence.clone());
    Ok(sequence)
}

#[tauri::command]
pub fn auto_type_get_execution_delay_ms(state: State<'_, AutoTypeState>) -> Result<u64, String> {
    Ok(state.engine.get_execution_delay_ms())
}

#[tauri::command]
pub fn auto_type_set_execution_delay_ms(state: State<'_, AutoTypeState>, ms: u64) -> Result<u64, String> {
    state.engine.set_execution_delay_ms(ms);
    Ok(ms)
}

#[tauri::command]
pub fn auto_type_get_require_confirmation(state: State<'_, AutoTypeState>) -> Result<bool, String> {
    Ok(state.engine.get_require_confirmation())
}

#[tauri::command]
pub fn auto_type_set_require_confirmation(state: State<'_, AutoTypeState>, v: bool) -> Result<bool, String> {
    state.engine.set_require_confirmation(v);
    Ok(v)
}

#[tauri::command]
pub fn auto_type_get_match_rules(state: State<'_, AutoTypeState>) -> Result<Vec<MatchRuleDto>, String> {
    Ok(state.engine.list_match_rules().into_iter().map(|r| MatchRuleDto {
        entry_id: r.entry_id,
        app_name: r.app_name,
        executable: r.executable,
        bundle_identifier: r.bundle_identifier,
        window_title_pattern: r.window_title_pattern,
        enabled: r.enabled,
    }).collect())
}

#[tauri::command]
pub fn auto_type_set_match_rule(state: State<'_, AutoTypeState>, rule: MatchRuleDto) -> Result<(), String> {
    let r = crate::auto_type::matching::MatchRule {
        entry_id: rule.entry_id,
        app_name: rule.app_name,
        executable: rule.executable,
        bundle_identifier: rule.bundle_identifier,
        window_title_pattern: rule.window_title_pattern,
        enabled: rule.enabled,
    };
    state.engine.add_match_rule(r);
    Ok(())
}

#[tauri::command]
pub fn auto_type_remove_match_rule(state: State<'_, AutoTypeState>, entry_id: String) -> Result<(), String> {
    state.engine.matcher.lock().unwrap().remove_rule(&entry_id);
    Ok(())
}

#[tauri::command]
pub fn auto_type_get_app_policies(state: State<'_, AutoTypeState>) -> Result<Vec<AppPolicyDto>, String> {
    Ok(state.engine.list_app_policies().into_iter().map(|p| AppPolicyDto {
        app_name: p.app_name,
        require_confirmation: p.require_confirmation,
        allow_automatic: p.allow_automatic,
        blocked: p.blocked,
        trusted: p.trusted,
    }).collect())
}

#[tauri::command]
pub fn auto_type_set_app_policy(state: State<'_, AutoTypeState>, policy: AppPolicyDto) -> Result<(), String> {
    let p = AppPolicy {
        app_name: policy.app_name,
        require_confirmation: policy.require_confirmation,
        allow_automatic: policy.allow_automatic,
        blocked: policy.blocked,
        trusted: policy.trusted,
    };
    let app_name = p.app_name.clone();
    state.engine.set_app_policy(&app_name, p);
    Ok(())
}

#[tauri::command]
pub fn auto_type_remove_app_policy(state: State<'_, AutoTypeState>, app_name: String) -> Result<(), String> {
    state.engine.authorization.lock().unwrap().remove_policy(&app_name);
    Ok(())
}

#[tauri::command]
pub fn auto_type_evaluate_policy(state: State<'_, AutoTypeState>, app_name: String) -> Result<PolicyDecisionDto, String> {
    let decision = state.engine.evaluate_policy(&app_name);
    Ok(PolicyDecisionDto {
        allowed: decision.is_allowed(),
        require_confirmation: decision.require_confirmation(),
        blocked: matches!(decision, PolicyDecision::Blocked),
    })
}

#[tauri::command]
pub fn auto_type_get_history(state: State<'_, AutoTypeState>) -> Result<Vec<HistoryRecordDto>, String> {
    let history = state.engine.get_history();
    Ok(history.list().into_iter().map(|r| HistoryRecordDto {
        timestamp: r.timestamp,
        app_name: r.app_name,
        entry_id: r.entry_id,
        entry_title: r.entry_title,
        result: format!("{:?}", r.result),
        method: format!("{:?}", r.method),
    }).collect())
}

#[tauri::command]
pub fn auto_type_clear_history(state: State<'_, AutoTypeState>) -> Result<(), String> {
    state.engine.history.lock().unwrap().clear();
    Ok(())
}

#[tauri::command]
pub fn auto_type_set_history_enabled(state: State<'_, AutoTypeState>, enabled: bool) -> Result<bool, String> {
    state.engine.set_history_enabled(enabled);
    Ok(state.engine.get_history().is_enabled())
}

#[tauri::command]
pub fn auto_type_parse_sequence(state: State<'_, AutoTypeState>, sequence: String) -> Result<Vec<String>, String> {
    let seq = Sequence::new(&sequence).map_err(|e| e.to_string())?;
    Ok(seq.tokens.into_iter().map(|t| format!("{:?}", t)).collect())
}
