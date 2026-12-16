//! Comparação semântica de dois bancos KDBX (Fase 3, Módulo 4).
//!
//! Identifica entradas novas, modificadas e removidas comparando campo a campo,
//! não apenas hashes de arquivo.

use crate::entries::DeepEntry;
use crate::import_export::ImportExportError;

/// Resultado da comparação entre dois cofres.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct CompareResult {
    pub added: Vec<DeepEntry>,
    pub modified: Vec<ModifiedEntry>,
    pub removed: Vec<DeepEntry>,
    pub unchanged_count: usize,
}

/// Entrada modificada com valores antes e depois.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct ModifiedEntry {
    pub title: String,
    pub username: String,
    pub group_path: Vec<String>,
    pub field_changes: Vec<FieldChange>,
}

/// Mudança de um campo específico.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct FieldChange {
    pub field_name: String,
    pub old_value: Option<String>,
    pub new_value: Option<String>,
}

/// Chave de identidade de uma entrada (título + grupo + usuário).
#[derive(Debug, Clone, Hash, PartialEq, Eq)]
struct EntryKey {
    title: String,
    username: String,
    group_path: Vec<String>,
}

impl EntryKey {
    fn from_deep(e: &DeepEntry) -> Self {
        EntryKey {
            title: e.title.clone(),
            username: e.username.clone(),
            group_path: e.group_path.clone(),
        }
    }
}

/// Normaliza um valor para comparação (ignora diferenças de espaço em branco).
fn normalize(val: &str) -> String {
    val.trim().to_string()
}

/// Compara dois bancos KDBX (representados como vetores de DeepEntry).
pub fn compare_databases(
    left: &[DeepEntry],
    right: &[DeepEntry],
) -> Result<CompareResult, ImportExportError> {
    let mut left_idx: std::collections::HashMap<EntryKey, &DeepEntry> =
        std::collections::HashMap::new();
    for e in left {
        left_idx.insert(EntryKey::from_deep(e), e);
    }

    let mut right_idx: std::collections::HashMap<EntryKey, &DeepEntry> =
        std::collections::HashMap::new();
    for e in right {
        right_idx.insert(EntryKey::from_deep(e), e);
    }

    let mut added: Vec<DeepEntry> = Vec::new();
    let mut modified: Vec<ModifiedEntry> = Vec::new();
    let mut removed: Vec<DeepEntry> = Vec::new();
    let mut unchanged_count = 0usize;

    // Entradas na direita que não estão na esquerda = adicionadas.
    for e in right {
        let key = EntryKey::from_deep(e);
        match left_idx.get(&key) {
            None => added.push(e.clone()),
            Some(left_entry) => {
                let changes = diff_fields(left_entry, e);
                if changes.is_empty() {
                    unchanged_count += 1;
                } else {
                modified.push(ModifiedEntry {
                    title: e.title.clone(),
                    username: e.username.clone(),
                    group_path: e.group_path.clone(),
                    field_changes: changes,
                });
                }
            }
        }
    }

    // Entradas na esquerda que não estão na direita = removidas.
    for e in left {
        let key = EntryKey::from_deep(e);
        if !right_idx.contains_key(&key) {
            removed.push(e.clone());
        }
    }

    Ok(CompareResult {
        added,
        modified,
        removed,
        unchanged_count,
    })
}

/// Compara campos entre duas entradas e retorna as diferenças.
fn diff_fields(a: &DeepEntry, b: &DeepEntry) -> Vec<FieldChange> {
    let mut changes: Vec<FieldChange> = Vec::new();

    let fields_a: Vec<(&str, Option<&str>)> = vec![
        ("title", Some(&a.title)),
        ("username", Some(&a.username)),
        ("password", Some(&a.password)),
        ("url", Some(&a.url)),
        ("notes", Some(&a.notes)),
        ("entry_type", Some(&a.entry_type)),
        ("otp", a.otp.as_deref()),
    ];

    let fields_b: Vec<(&str, Option<&str>)> = vec![
        ("title", Some(&b.title)),
        ("username", Some(&b.username)),
        ("password", Some(&b.password)),
        ("url", Some(&b.url)),
        ("notes", Some(&b.notes)),
        ("entry_type", Some(&b.entry_type)),
        ("otp", b.otp.as_deref()),
    ];

    for ((fa, va), (fb, vb)) in fields_a.iter().zip(fields_b.iter()) {
        if fa != fb {
            continue;
        }
        let na = va.map(|v| normalize(v));
        let nb = vb.map(|v| normalize(v));
        if na != nb {
            changes.push(FieldChange {
                field_name: fa.to_string(),
                old_value: va.map(|v| v.to_string()),
                new_value: vb.map(|v| v.to_string()),
            });
        }
    }

    // Tags.
    let ta: Vec<String> = a.tags.iter().map(|t| normalize(t)).collect();
    let tb: Vec<String> = b.tags.iter().map(|t| normalize(t)).collect();
    if ta != tb {
        changes.push(FieldChange {
            field_name: "tags".to_string(),
            old_value: Some(a.tags.join(", ")),
            new_value: Some(b.tags.join(", ")),
        });
    }

    // Campos personalizados.
    let map_a: std::collections::HashMap<&str, &str> = a
        .fields
        .iter()
        .map(|f| (f.name.as_str(), f.value.as_str()))
        .collect();
    let map_b: std::collections::HashMap<&str, &str> = b
        .fields
        .iter()
        .map(|f| (f.name.as_str(), f.value.as_str()))
        .collect();
    let all_keys: std::collections::HashSet<&str> =
        map_a.keys().chain(map_b.keys()).cloned().collect();
    for key in all_keys {
        let va = map_a.get(key).map(|v| normalize(v));
        let vb = map_b.get(key).map(|v| normalize(v));
        if va != vb {
            changes.push(FieldChange {
                field_name: key.to_string(),
                old_value: map_a.get(key).map(|v| v.to_string()),
                new_value: map_b.get(key).map(|v| v.to_string()),
            });
        }
    }

    changes
}
