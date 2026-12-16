//! Mesclagem de cofres KDBX com resolução de conflitos (Fase 3, Módulo 5).

use crate::dto::FieldDto;
use crate::entries::DeepEntry;
use crate::import_export::ImportExportError;
use crate::sync::compare::{CompareResult, FieldChange, ModifiedEntry};
use super::SyncResult;

/// Estratégia de resolução de conflito para um campo.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, PartialEq)]
pub enum ConflictResolution {
    /// Manter a versão da esquerda (banco alvo).
    KeepLeft,
    /// Manter a versão da direita (banco de origem).
    KeepRight,
    /// Manter ambas (para campos como notas, concatena).
    KeepBoth,
    /// Mesclar manualmente (valor fornecido pelo usuário).
    Manual(String),
}

/// Conflito detectado para uma entrada.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct Conflict {
    pub title: String,
    pub group_path: Vec<String>,
    pub field: String,
    pub left_value: Option<String>,
    pub right_value: Option<String>,
    pub resolution: Option<ConflictResolution>,
}

/// Resultado de um merge com conflitos.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct MergeResult {
    pub applied: SyncResult,
    pub conflicts: Vec<Conflict>,
    pub auto_resolved: usize,
}

/// Realiza um merge de `source` em `target`, detectando conflitos.
/// Campos em conflito são marcados e precisam de resolução manual.
pub fn merge_with_conflicts(
    target: &mut Vec<DeepEntry>,
    source: &[DeepEntry],
) -> Result<MergeResult, ImportExportError> {
    let comparison = crate::sync::compare::compare_databases(target, source)?;

    let mut conflicts: Vec<Conflict> = Vec::new();
    let mut auto_resolved = 0usize;

    // Adicionar entradas novas (sem conflito).
    for entry in &comparison.added {
        target.push(entry.clone());
    }

    // Processar modificações - detectar conflitos campo a campo.
    for mod_entry in &comparison.modified {
        let target_pos = target.iter().position(|e| {
            e.title == mod_entry.title
                && e.username == mod_entry.username
                && e.group_path == mod_entry.group_path
        });

        if let Some(pos) = target_pos {
            let target_entry = &mut target[pos];
            let mut has_conflict = false;

            for change in &mod_entry.field_changes {
                let left_val = match change.field_name.as_str() {
                    "title" => Some(target_entry.title.clone()),
                    "username" => Some(target_entry.username.clone()),
                    "password" => Some(target_entry.password.clone()),
                    "url" => Some(target_entry.url.clone()),
                    "notes" => Some(target_entry.notes.clone()),
                    "entry_type" => Some(target_entry.entry_type.clone()),
                    "otp" => target_entry.otp.clone(),
                    "tags" => Some(target_entry.tags.join(", ")),
                    _ => target_entry
                        .fields
                        .iter()
                        .find(|f| f.name == change.field_name)
                        .map(|f| f.value.clone()),
                };

                // Se ambos têm valor e são diferentes, é conflito.
                if left_val.is_some()
                    && change.new_value.is_some()
                    && left_val != change.new_value
                {
                    has_conflict = true;
                    conflicts.push(Conflict {
                        title: mod_entry.title.clone(),
                        group_path: mod_entry.group_path.clone(),
                        field: change.field_name.clone(),
                        left_value: left_val,
                        right_value: change.new_value.clone(),
                        resolution: None,
                    });
                } else {
                    // Sem conflito - aplicar versão da direita.
                    apply_field_change(target_entry, change);
                    auto_resolved += 1;
                }
            }

            if !has_conflict {
                // Marcar como modificado sem conflito.
            }
        }
    }

    // Remover entradas.
    let removed_count = comparison.removed.len();
    target.retain(|e| {
        !comparison.removed.iter().any(|r| {
            r.title == e.title && r.username == e.username && r.group_path == e.group_path
        })
    });

    let applied = SyncResult {
        added: comparison.added.len(),
        modified: comparison.modified.len(),
        removed: removed_count,
        conflicts: conflicts.len(),
        unchanged: comparison.unchanged_count,
    };

    Ok(MergeResult {
        applied,
        conflicts,
        auto_resolved,
    })
}

/// Resolver um conflito específico com a estratégia dada.
pub fn resolve_conflict(
    target: &mut Vec<DeepEntry>,
    conflict: &Conflict,
    resolution: ConflictResolution,
) -> Result<(), ImportExportError> {
    let entry_pos = target.iter().position(|e| {
        e.title == conflict.title && e.group_path == conflict.group_path
    });

    if let Some(pos) = entry_pos {
        let entry = &mut target[pos];
        let resolved_value = match &resolution {
            ConflictResolution::KeepLeft => conflict.left_value.clone(),
            ConflictResolution::KeepRight => conflict.right_value.clone(),
            ConflictResolution::KeepBoth => {
                match (conflict.left_value.as_deref(), conflict.right_value.as_deref()) {
                    (Some(l), Some(r)) => Some(format!("{}\n\n{}", l, r)),
                    (Some(l), None) => Some(l.to_string()),
                    (None, Some(r)) => Some(r.to_string()),
                    (None, None) => None,
                }
            }
            ConflictResolution::Manual(v) => Some(v.clone()),
        };

        apply_resolved_value(entry, &conflict.field, resolved_value.as_deref());
    }

    Ok(())
}

/// Aplica uma mudança de campo a uma entrada alvo.
fn apply_field_change(entry: &mut DeepEntry, change: &FieldChange) {
    match change.field_name.as_str() {
        "title" => {
            if let Some(v) = &change.new_value {
                entry.title = v.clone();
            }
        }
        "username" => {
            if let Some(v) = &change.new_value {
                entry.username = v.clone();
            }
        }
        "password" => {
            if let Some(v) = &change.new_value {
                entry.password = v.clone();
            }
        }
        "url" => {
            if let Some(v) = &change.new_value {
                entry.url = v.clone();
            }
        }
        "notes" => {
            if let Some(v) = &change.new_value {
                entry.notes = v.clone();
            }
        }
        "entry_type" => {
            if let Some(v) = &change.new_value {
                entry.entry_type = v.clone();
            }
        }
        "otp" => {
            entry.otp = change.new_value.clone();
        }
        "tags" => {
            entry.tags = change
                .new_value
                .as_deref()
                .map(|v| {
                    v.split(',')
                        .map(|s| s.trim().to_string())
                        .filter(|s| !s.is_empty())
                        .collect()
                })
                .unwrap_or_default();
        }
        _ => {
            if let Some(new_val) = &change.new_value {
                if let Some(fpos) = entry.fields.iter().position(|f| f.name == change.field_name) {
                    entry.fields[fpos].value = new_val.clone();
                } else {
                    entry.fields.push(FieldDto {
                        name: change.field_name.clone(),
                        value: new_val.clone(),
                        protected: false,
                    });
                }
            } else {
                entry.fields.retain(|f| f.name != change.field_name);
            }
        }
    }
}

/// Aplica um valor resolvido a um campo da entrada.
fn apply_resolved_value(entry: &mut DeepEntry, field: &str, value: Option<&str>) {
    match field {
        "title" => {
            if let Some(v) = value {
                entry.title = v.to_string();
            }
        }
        "username" => {
            if let Some(v) = value {
                entry.username = v.to_string();
            }
        }
        "password" => {
            if let Some(v) = value {
                entry.password = v.to_string();
            }
        }
        "url" => {
            if let Some(v) = value {
                entry.url = v.to_string();
            }
        }
        "notes" => {
            if let Some(v) = value {
                entry.notes = v.to_string();
            }
        }
        "entry_type" => {
            if let Some(v) = value {
                entry.entry_type = v.to_string();
            }
        }
        "otp" => {
            entry.otp = value.map(|v| v.to_string());
        }
        "tags" => {
            entry.tags = value
                .map(|v| {
                    v.split(',')
                        .map(|s| s.trim().to_string())
                        .filter(|s| !s.is_empty())
                        .collect()
                })
                .unwrap_or_default();
        }
        _ => {
            if let Some(v) = value {
                if let Some(fpos) = entry.fields.iter().position(|f| f.name == field) {
                    entry.fields[fpos].value = v.to_string();
                } else {
                    entry.fields.push(FieldDto {
                        name: field.to_string(),
                        value: v.to_string(),
                        protected: false,
                    });
                }
            } else {
                entry.fields.retain(|f| f.name != field);
            }
        }
    }
}
