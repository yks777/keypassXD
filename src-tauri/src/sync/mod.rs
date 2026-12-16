//! Sincronização e merge de cofres KDBX (Fase 3, Módulos 4 e 5).

pub mod compare;
pub mod merge;

use crate::entries::DeepEntry;
use crate::import_export::ImportExportError;

/// Resultado de uma operação de sync/merge.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct SyncResult {
    pub added: usize,
    pub modified: usize,
    pub removed: usize,
    pub conflicts: usize,
    pub unchanged: usize,
}

/// Aplica um CompareResult ao banco de destino (mesclagem simples sem conflito).
pub fn apply_merge(
    target: &mut Vec<DeepEntry>,
    comparison: &crate::sync::compare::CompareResult,
) -> SyncResult {
    let mut added = 0usize;
    let mut modified = 0usize;
    let mut removed = 0usize;

    // Adicionar entradas novas.
    for entry in &comparison.added {
        target.push(entry.clone());
        added += 1;
    }

    // Modificar entradas existentes (por chave).
    for mod_entry in &comparison.modified {
        if let Some(pos) = target.iter().position(|e| {
            e.title == mod_entry.title && e.username == mod_entry.username && e.group_path == mod_entry.group_path
        }) {
            // Mesclar campos alterados (versão da direita prevalece).
            let target_entry = &mut target[pos];
            for change in &mod_entry.field_changes {
                match change.field_name.as_str() {
                    "title" => target_entry.title = change.new_value.clone().unwrap_or_default(),
                    "username" => target_entry.username = change.new_value.clone().unwrap_or_default(),
                    "password" => target_entry.password = change.new_value.clone().unwrap_or_default(),
                    "url" => target_entry.url = change.new_value.clone().unwrap_or_default(),
                    "notes" => target_entry.notes = change.new_value.clone().unwrap_or_default(),
                    "entry_type" => target_entry.entry_type = change.new_value.clone().unwrap_or_default(),
                    "otp" => target_entry.otp = change.new_value.clone(),
                    "tags" => {
                        target_entry.tags = change
                            .new_value
                            .as_deref()
                            .map(|v| v.split(',').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect())
                            .unwrap_or_default();
                    }
                    _ => {
                        // Campo personalizado.
                        if let Some(new_val) = &change.new_value {
                            if let Some(pos) = target_entry.fields.iter().position(|f| f.name == change.field_name) {
                                target_entry.fields[pos].value = new_val.clone();
                            } else {
                                target_entry.fields.push(crate::dto::FieldDto {
                                    name: change.field_name.clone(),
                                    value: new_val.clone(),
                                    protected: false,
                                });
                            }
                        } else {
                            target_entry.fields.retain(|f| f.name != change.field_name);
                        }
                    }
                }
            }
            modified += 1;
        }
    }

    // Remover entradas.
    target.retain(|e| {
        let is_removed = comparison.removed.iter().any(|r| {
            r.title == e.title && r.username == e.username && r.group_path == e.group_path
        });
        if is_removed {
            removed += 1;
        }
        !is_removed
    });

    SyncResult {
        added,
        modified,
        removed,
        conflicts: 0,
        unchanged: comparison.unchanged_count,
    }
}

/// Compara dois bancos KDBX e retorna o resultado da comparação.
pub fn compare_databases(
    left: &[DeepEntry],
    right: &[DeepEntry],
) -> Result<crate::sync::compare::CompareResult, ImportExportError> {
    crate::sync::compare::compare_databases(left, right)
}
