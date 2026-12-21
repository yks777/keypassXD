//! Relatórios locais de saúde das senhas.
//!
//! Tudo é calculado no backend, sem enviar senhas ao frontend e sem qualquer
//! consulta externa (nada de APIs de vazamentos): reutilização é detectada
//! apenas comparando as senhas entre si dentro do próprio cofre aberto.

use std::collections::HashMap;

use keepass::db::{fields, Database, Times};
use serde::{Deserialize, Serialize};

use crate::dto::{entry_type, fmt_time, ActivityItem, CRYPTO_RECOVERY_PHRASE_KEY};
use crate::generator::evaluate_strength;
use crate::state::AppState;

#[derive(Debug, Clone, Serialize)]
pub struct ReportItem {
    pub entry_id: String,
    pub title: String,
    pub username: String,
    pub group_path: String,
}

pub struct Analysis {
    pub favorites: usize,
    pub weak: Vec<ReportItem>,
    pub weak_count: usize,
    pub reused: Vec<ReportItem>,
    pub old: Vec<ReportItem>,
    pub expired: Vec<ReportItem>,
    pub no_password: Vec<ReportItem>,
    pub no_user: Vec<ReportItem>,
    pub no_url: Vec<ReportItem>,
    pub recent: Vec<ActivityItem>,
}

fn item_of(entry: &keepass::db::EntryRef<'_>) -> ReportItem {
    ReportItem {
        entry_id: entry.id().uuid().to_string(),
        title: entry.get(fields::TITLE).unwrap_or("").to_string(),
        username: entry.get(fields::USERNAME).unwrap_or("").to_string(),
        group_path: crate::dto::group_path_of(entry),
    }
}

fn normalized_core(password: &str) -> String {
    // Núcleo "semelhante": minúsculas, apenas letras/dígitos, sem sufixo numérico final.
    let mut s: String = password
        .to_ascii_lowercase()
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .collect();
    while s.ends_with(|c: char| c.is_ascii_digit()) {
        s.pop();
    }
    s
}

pub fn analyze(db: &Database) -> Analysis {
    let now = Times::now();
    let one_year_ago = now - chrono::Duration::days(365);

    let mut favorites = 0usize;
    let mut weak: Vec<ReportItem> = Vec::new();
    let mut old: Vec<ReportItem> = Vec::new();
    let mut expired: Vec<ReportItem> = Vec::new();
    let mut no_password: Vec<ReportItem> = Vec::new();
    let mut no_user: Vec<ReportItem> = Vec::new();
    let mut no_url: Vec<ReportItem> = Vec::new();

    let mut password_owners: HashMap<String, Vec<ReportItem>> = HashMap::new();
    let mut core_owners: HashMap<String, Vec<(String, ReportItem)>> = HashMap::new();
    let mut recent: Vec<ActivityItem> = Vec::new();
    // Carteiras crypto com frase: pares (entry_id, chave normalizada) para
    // detectar a mesma frase em carteiras distintas (só títulos vazam p/ UI).
    let mut phrase_pairs: Vec<(String, String)> = Vec::new();
    let mut phrase_items: Vec<ReportItem> = Vec::new();

    for entry in db.iter_all_entries() {
        let item = item_of(&entry);
        if crate::dto::is_favorite(&entry.custom_data) {
            favorites += 1;
        }
        let is_crypto = entry_type(&entry.custom_data) == "crypto";
        let password = entry.get(fields::PASSWORD).unwrap_or("");
        if password.is_empty() {
            // Carteira crypto pode legitimamente não ter senha/PIN do app.
            if !is_crypto {
                no_password.push(item.clone());
            }
        } else {
            if evaluate_strength(password).score <= 1 {
                weak.push(item.clone());
            }
            password_owners
                .entry(password.to_string())
                .or_default()
                .push(item.clone());
            let core = normalized_core(password);
            if core.len() >= 4 {
                core_owners
                    .entry(core)
                    .or_default()
                    .push((password.to_string(), item.clone()));
            }
        }
        // Carteiras crypto não usam usuário/URL: não penalizar como incompletas.
        if !is_crypto && entry.get(fields::USERNAME).unwrap_or("").is_empty() {
            no_user.push(item.clone());
        }
        if !is_crypto && entry.get(fields::URL).unwrap_or("").is_empty() {
            no_url.push(item.clone());
        }
        if is_crypto {
            let phrase = entry.get(CRYPTO_RECOVERY_PHRASE_KEY).unwrap_or("");
            if !phrase.trim().is_empty() {
                phrase_pairs.push((
                    item.entry_id.clone(),
                    crate::crypto::normalized_phrase_key(phrase),
                ));
                phrase_items.push(item.clone());
            }
        }
        let reference = entry.times.last_modification.or(entry.times.creation);
        if let Some(t) = reference {
            if t < one_year_ago {
                old.push(item.clone());
            }
            recent.push(ActivityItem {
                entry_id: item.entry_id.clone(),
                title: item.title.clone(),
                username: item.username.clone(),
                group_path: item.group_path.clone(),
                entry_type: crate::dto::entry_type(&entry.custom_data),
                modified: fmt_time(Some(t)),
            });
        }
        if entry.times.expires.unwrap_or(false) && entry.times.expiry < now {
            expired.push(item);
        }
    }

    // Senhas repetidas: mesmo valor exato usado por mais de uma entrada.
    let mut reused: Vec<ReportItem> = Vec::new();
    for owners in password_owners.values() {
        if owners.len() > 1 {
            reused.extend(owners.iter().cloned());
        }
    }
    // Senhas semelhantes: mesmo núcleo com valores distintos (ex.: Senha2024 / senha2025).
    for group in core_owners.values() {
        let distinct: std::collections::HashSet<&str> =
            group.iter().map(|(pw, _)| pw.as_str()).collect();
        if group.len() > 1 && distinct.len() > 1 {
            for (_, item) in group {
                if !reused.iter().any(|r| r.entry_id == item.entry_id) {
                    reused.push(item.clone());
                }
            }
        }
    }

    // Mesma frase de recuperação em carteiras distintas: risco crítico,
    // entra em "repetidas" só com títulos/ids (a frase nunca é exposta).
    let dup_phrase_ids = crate::crypto::duplicated_entry_ids(&phrase_pairs);
    if !dup_phrase_ids.is_empty() {
        for item in &phrase_items {
            if dup_phrase_ids.contains(&item.entry_id)
                && !reused.iter().any(|r| r.entry_id == item.entry_id)
            {
                reused.push(item.clone());
            }
        }
    }

    recent.sort_by(|a, b| b.modified.cmp(&a.modified));
    recent.truncate(8);

    Analysis {
        favorites,
        weak_count: weak.len(),
        weak,
        reused,
        old,
        expired,
        no_password,
        no_user,
        no_url,
        recent,
    }
}

#[derive(Debug, Clone, Serialize, Default)]
pub struct ReportsDto {
    pub weak: Vec<ReportItem>,
    pub reused: Vec<ReportItem>,
    pub old: Vec<ReportItem>,
    pub expired: Vec<ReportItem>,
    pub no_password: Vec<ReportItem>,
    pub no_user: Vec<ReportItem>,
    pub no_url: Vec<ReportItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AnalyzeInput {
    pub dummy: Option<String>,
}

#[tauri::command]
pub fn reports_get(state: tauri::State<'_, AppState>) -> Result<ReportsDto, String> {
    state.with_session(|session| {
        let db = session.db()?;
        let a = analyze(db);
        Ok(ReportsDto {
            weak: a.weak,
            reused: a.reused,
            old: a.old,
            expired: a.expired,
            no_password: a.no_password,
            no_user: a.no_user,
            no_url: a.no_url,
        })
    })
}
