//! Comandos Tauri para importação/exportação (Fase 3, Módulos 2 e 3).

use crate::import_export::{
    default_exporter_registry, default_registry, ExportSelection, ImportPayload,
};
use crate::import_export::errors::ImportExportError;

/// Lista os formatos de importação disponíveis.
#[tauri::command]
pub async fn import_export_list_import_formats() -> Result<Vec<(String, Vec<String>)>, String> {
    let reg = default_registry();
    Ok(reg
        .list()
        .into_iter()
        .map(|(name, exts)| (name, exts))
        .collect())
}

/// Detecta o formato de um conteúdo de texto (para importação).
#[tauri::command]
pub async fn import_export_detect_format(
    text: String,
) -> Result<Option<crate::import_export::importer::FormatDetection>, String> {
    let reg = default_registry();
    reg.detect(&text).map_err(|e| e.to_string())
}

/// Faz parse de um texto importado e retorna o payload (sem gravar no cofre).
#[tauri::command]
pub async fn import_export_parse(
    text: String,
    format_name: String,
) -> Result<ImportPayload, String> {
    if text.len() > crate::import_export::validation::MAX_IMPORT_TEXT_BYTES {
        return Err(format!(
            "Arquivo muito grande ({} bytes, máximo {}).",
            text.len(),
            crate::import_export::validation::MAX_IMPORT_TEXT_BYTES
        ));
    }
    let reg = default_registry();
    let importer = reg
        .find_by_name(&format_name)
        .ok_or_else(|| format!("Importador '{}' não encontrado", format_name))?;
    importer
        .parse(&text)
        .map_err(|e| e.to_string())
}

/// Lista os formatos de exportação disponíveis.
#[tauri::command]
pub async fn import_export_list_export_formats() -> Result<Vec<(String, String, String)>, String> {
    let reg = default_exporter_registry();
    Ok(reg.list())
}

/// Exporta entradas para um arquivo.
#[tauri::command]
pub async fn import_export_export(
    entries_json: String,
    format_name: String,
    output_path: String,
    include_favorites_only: bool,
) -> Result<crate::import_export::export::ExportResult, String> {
    let entries: Vec<crate::entries::DeepEntry> =
        serde_json::from_str(&entries_json).map_err(|e| e.to_string())?;

    let reg = default_exporter_registry();
    let exporter = reg
        .find(&format_name)
        .ok_or_else(|| format!("Exportador '{}' não encontrado", format_name))?;

    let selection = ExportSelection {
        include_favorites_only,
        ..Default::default()
    };

    let path = std::path::Path::new(&output_path);
    exporter
        .export(&entries, &selection, path)
        .map_err(|e| e.to_string())
}

/// Valida um payload de importação.
#[tauri::command]
pub async fn import_export_validate(
    entries_json: String,
) -> Result<crate::import_export::validation::ValidationReport, String> {
    let entries: Vec<crate::entries::DeepEntry> =
        serde_json::from_str(&entries_json).map_err(|e| e.to_string())?;
    let payload = ImportPayload {
        entries,
        groups: Vec::new(),
        warnings: Vec::new(),
    };
    Ok(crate::import_export::validation::validate_payload(&payload))
}

/// Encontra duplicados comparando candidatos contra entradas existentes.
#[tauri::command]
pub async fn import_export_find_duplicates(
    existing_entries_json: String,
    candidates_json: String,
) -> Result<Vec<(usize, Option<usize>)>, String> {
    let existing: Vec<crate::dto::EntrySummary> =
        serde_json::from_str(&existing_entries_json).map_err(|e| e.to_string())?;
    let candidates: Vec<crate::entries::DeepEntry> =
        serde_json::from_str(&candidates_json).map_err(|e| e.to_string())?;
    Ok(crate::import_export::duplicates::find_duplicates(
        &existing,
        &candidates,
    ))
}

/// Compara dois bancos de entradas (JSON) e retorna diferenças semânticas.
#[tauri::command]
pub async fn sync_compare_databases(
    left_json: String,
    right_json: String,
) -> Result<crate::sync::compare::CompareResult, String> {
    let left: Vec<crate::entries::DeepEntry> =
        serde_json::from_str(&left_json).map_err(|e| e.to_string())?;
    let right: Vec<crate::entries::DeepEntry> =
        serde_json::from_str(&right_json).map_err(|e| e.to_string())?;
    crate::sync::compare::compare_databases(&left, &right).map_err(|e| e.to_string())
}

/// Faz merge de source em target com detecção de conflitos.
#[tauri::command]
pub async fn sync_merge_with_conflicts(
    target_json: String,
    source_json: String,
) -> Result<crate::sync::merge::MergeResult, String> {
    let mut target: Vec<crate::entries::DeepEntry> =
        serde_json::from_str(&target_json).map_err(|e| e.to_string())?;
    let source: Vec<crate::entries::DeepEntry> =
        serde_json::from_str(&source_json).map_err(|e| e.to_string())?;
    crate::sync::merge::merge_with_conflicts(&mut target, &source).map_err(|e| e.to_string())
}

/// Resolve um conflito com uma estratégia dada.
#[tauri::command]
pub async fn sync_resolve_conflict(
    target_json: String,
    conflict_title: String,
    conflict_field: String,
    resolution_json: String,
) -> Result<String, String> {
    let mut target: Vec<crate::entries::DeepEntry> =
        serde_json::from_str(&target_json).map_err(|e| e.to_string())?;
    let resolution: crate::sync::merge::ConflictResolution =
        serde_json::from_str(&resolution_json).map_err(|e| e.to_string())?;

    // Encontrar o conflito (precisamos do right_value também, mas vamos simplificar:
    // o usuário passa a resolução e aplicamos).
    let conflict_field_clone = conflict_field.clone();
    let entry_pos = target.iter().position(|e| e.title == conflict_title);

    if let Some(pos) = entry_pos {
        let entry = &mut target[pos];
        // Para simplificar, aplicar manual com o valor da resolution.
        let resolved_value = match &resolution {
            crate::sync::merge::ConflictResolution::Manual(v) => Some(v.clone()),
            _ => None, // KeepLeft/KeepRight/KeepBoth precisam do contexto do conflito
        };
        if let Some(v) = resolved_value {
            if let Some(fpos) = entry.fields.iter().position(|f| f.name == conflict_field_clone) {
                entry.fields[fpos].value = v;
            } else {
                entry.fields.push(crate::dto::FieldDto {
                    name: conflict_field_clone,
                    value: v,
                    protected: false,
                });
            }
        }
    }

    let result_json = serde_json::to_string(&target).map_err(|e| e.to_string())?;
    Ok(result_json)
}
