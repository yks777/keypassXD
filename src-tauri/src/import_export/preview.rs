//! Pré-visualização de importação: mostra o que será importado antes de confirmar.

use crate::import_export::duplicates::find_duplicates;
use crate::import_export::importer::ImportPayload;

/// Resumo da pré-visualização (não contém segredos).
#[derive(Debug, Clone, serde::Serialize)]
pub struct ImportPreview {
    pub total_candidates: usize,
    pub groups_detected: Vec<String>,
    pub duplicates: Vec<DuplicatePreview>,
    pub will_skip: usize,
    pub will_import: usize,
}

/// Uma entrada candidata com indicação de duplicado.
#[derive(Debug, Clone, serde::Serialize)]
pub struct CandidatePreview {
    pub index: usize,
    pub title: String,
    pub username: String,
    pub url: String,
    pub group_path: String,
    pub is_duplicate: bool,
    pub existing_title: Option<String>,
}

/// Detalhe de um duplicado encontrado.
#[derive(Debug, Clone, serde::Serialize)]
pub struct DuplicatePreview {
    pub candidate_index: usize,
    pub candidate_title: String,
    pub existing_title: String,
    pub existing_username: String,
    pub existing_url: String,
}

/// Gera a pré-visualização de um payload de importação.
pub fn build_preview(
    payload: &ImportPayload,
    existing: &[crate::dto::EntrySummary],
) -> ImportPreview {
    let dup_matches = find_duplicates(existing, &payload.entries);

    let mut candidates = Vec::new();
    let mut will_skip = 0usize;
    let mut duplicates = Vec::new();

    for (ci, (cand_idx, existing_idx)) in dup_matches.iter().enumerate() {
        let entry = &payload.entries[*cand_idx];
        let is_dup = existing_idx.is_some();
        if is_dup {
            will_skip += 1;
        }
        if let Some(ei) = existing_idx {
            duplicates.push(DuplicatePreview {
                candidate_index: ci,
                candidate_title: entry.title.clone(),
                existing_title: existing[*ei].title.clone(),
                existing_username: existing[*ei].username.clone(),
                existing_url: existing[*ei].url.clone(),
            });
        }
        candidates.push(CandidatePreview {
            index: ci,
            title: entry.title.clone(),
            username: entry.username.clone(),
            url: entry.url.clone(),
            group_path: entry.group_path.join(" / "),
            is_duplicate: is_dup,
            existing_title: existing_idx.map(|ei| existing[ei].title.clone()),
        });
    }

    // Caminhos de grupo únicos.
    let mut groups: Vec<String> = payload.entries.iter()
        .flat_map(|e| e.group_path.iter().cloned())
        .collect();
    groups.sort();
    groups.dedup();

    ImportPreview {
        total_candidates: payload.entries.len(),
        groups_detected: groups,
        duplicates,
        will_skip,
        will_import: payload.entries.len() - will_skip,
    }
}
