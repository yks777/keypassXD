//! Detecção de entradas duplicadas durante a importação.
//!
//! Duplicados são identificados por título + usuário + URL (não somente
//! título, pois entradas distintas podem compartilhar o título).

use crate::entries::DeepEntry;

/// Resultado da comparação de duplicados para uma entrada candidata.
#[derive(Debug, Clone)]
pub struct DuplicateMatch {
    /// Entrada existente no cofre (resumo).
    pub existing_title: String,
    pub existing_username: String,
    pub existing_url: String,
    /// Candidata sendo importada.
    pub candidate_title: String,
    pub candidate_username: String,
    pub candidate_url: String,
}

/// Chave normalizada para comparação de duplicados.
fn norm_key(title: &str, username: &str, url: &str) -> String {
    format!(
        "{}|{}|{}",
        title.trim().to_ascii_lowercase(),
        username.trim().to_ascii_lowercase(),
        url.trim().to_ascii_lowercase()
    )
}

/// Detecta duplicados entre entradas já no cofre e candidatos de importação.
/// Retorna, para cada candidato, se há duplicado (chave normalizada igual).
pub fn find_duplicates(
    existing: &[crate::dto::EntrySummary],
    candidates: &[DeepEntry],
) -> Vec<(usize, Option<usize>)> {
    // Índice de entradas existentes por chave normalizada.
    let mut idx: std::collections::HashMap<String, usize> = std::collections::HashMap::new();
    for (i, e) in existing.iter().enumerate() {
        let key = norm_key(&e.title, &e.username, &e.url);
        idx.entry(key).or_insert(i);
    }

    let mut result: Vec<(usize, Option<usize>)> = Vec::new();
    for (ci, cand) in candidates.iter().enumerate() {
        let key = norm_key(&cand.title, &cand.username, &cand.url);
        match idx.get(&key) {
            Some(&ei) => result.push((ci, Some(ei))),
            None => result.push((ci, None)),
        }
    }
    result
}
