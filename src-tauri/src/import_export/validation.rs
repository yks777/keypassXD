//! Validação de dados antes da importação.

/// Limites de segurança para importação.
pub const MAX_IMPORT_ENTRIES: usize = 50_000;
pub const MAX_IMPORT_GROUPS: usize = 5_000;
pub const MAX_IMPORT_TEXT_BYTES: usize = 64 * 1024 * 1024; // 64 MiB
pub const MAX_FIELD_VALUE_BYTES: usize = 1_048_576; // 1 MiB por campo

/// Resultado da validação.
#[derive(Debug, Clone, serde::Serialize)]
pub struct ValidationReport {
    pub valid: bool,
    pub entry_count: usize,
    pub warnings: Vec<String>,
    pub errors: Vec<String>,
}

/// Valida um ImportPayload antes de gravar no cofre.
pub fn validate_payload(payload: &crate::import_export::importer::ImportPayload) -> ValidationReport {
    let mut warnings = Vec::new();
    let mut errors = Vec::new();

    if payload.entries.is_empty() {
        errors.push("Nenhuma entrada encontrada no arquivo.".to_string());
    }

    if payload.entries.len() > MAX_IMPORT_ENTRIES {
        errors.push(format!(
            "Muitas entradas ({}, máximo {}).",
            payload.entries.len(),
            MAX_IMPORT_ENTRIES
        ));
    }

    for (i, entry) in payload.entries.iter().enumerate() {
        if entry.title.is_empty() && entry.username.is_empty() && entry.password.is_empty() {
            warnings.push(format!("Entrada {i} sem título, usuário ou senha será ignorada."));
        }
        for f in &entry.fields {
            if f.value.len() > MAX_FIELD_VALUE_BYTES {
                errors.push(format!("Campo '{}' na entrada {i} excede o limite de tamanho.", f.name));
            }
        }
    }

    ValidationReport {
        valid: errors.is_empty(),
        entry_count: payload.entries.len(),
        warnings,
        errors,
    }
}

/// Sanitiza um caminho de grupo para evitar path traversal.
pub fn sanitize_group_path(parts: &[String]) -> Vec<String> {
    parts.iter().map(|p| {
        // Remove componentes perigosos.
        let cleaned = p.replace("../", "").replace("..\\", "").replace('/', "_").replace('\\', "_");
        if cleaned.is_empty() || cleaned == "." || cleaned == ".." {
            "importado".to_string()
        } else {
            cleaned
        }
    }).collect()
}
