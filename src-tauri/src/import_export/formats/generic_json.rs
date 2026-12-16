//! Importador JSON genérico.
//!
//! Aceita um array de objetos com campos arbitrários. Cada objeto vira uma
//! entrada; campos mapeados por convenção (title/username/password/url/notes).

use crate::entries::DeepEntry;
use crate::import_export::errors::ImportExportError;
use crate::import_export::importer::{FormatDetection, ImportPayload, Importer};
use crate::import_export::validation::sanitize_group_path;

/// Importador JSON genérico.
pub struct GenericJsonImporter;

impl Importer for GenericJsonImporter {
    fn name(&self) -> &str {
        "JSON genérico"
    }

    fn extensions(&self) -> Vec<&str> {
        vec!["json"]
    }

    fn detect(&self, text: &str) -> Result<FormatDetection, ImportExportError> {
        let trimmed = text.trim();
        if !trimmed.starts_with('[') && !trimmed.starts_with('{') {
            return Ok(FormatDetection {
                format: "JSON genérico".to_string(),
                confidence: 0.0,
                entry_count: None,
                notes: None,
            });
        }
        // JSON genérico só é detectado se não foi reconhecido por outro importador
        // mais específico (Bitwarden, Proton Pass). Confiança baixa para não
        // bloquear formatos conhecidos.
        let looks_like_entries = trimmed.contains("\"title\"")
            || trimmed.contains("\"username\"")
            || trimmed.contains("\"password\"");
        if looks_like_entries {
            Ok(FormatDetection {
                format: "JSON genérico".to_string(),
                confidence: 0.3,
                entry_count: None,
                notes: Some("JSON genérico".to_string()),
            })
        } else {
            Ok(FormatDetection {
                format: "JSON genérico".to_string(),
                confidence: 0.0,
                entry_count: None,
                notes: None,
            })
        }
    }

    fn parse(&self, text: &str) -> Result<ImportPayload, ImportExportError> {
        let trimmed = text.trim();
        let entries: Vec<DeepEntry>;

        if trimmed.starts_with('[') {
            let arr: Vec<serde_json::Value> = serde_json::from_str(trimmed)
                .map_err(|e| ImportExportError::ParseError(format!("JSON inválido: {}", e)))?;
            entries = arr
                .iter()
                .filter_map(|v| value_to_entry(v))
                .collect();
        } else if trimmed.starts_with('{') {
            let val: serde_json::Value = serde_json::from_str(trimmed)
                .map_err(|e| ImportExportError::ParseError(format!("JSON inválido: {}", e)))?;
            // Pode ser um único objeto ou um objeto com chave "entries".
            if let Some(arr) = val.get("entries").and_then(|v| v.as_array()) {
                entries = arr.iter().filter_map(|v| value_to_entry(v)).collect();
            } else {
                let e = value_to_entry(&val);
                if e.is_some() {
                    entries = vec![e.unwrap()];
                } else {
                    entries = Vec::new();
                }
            }
        } else {
            entries = Vec::new();
        }

        let mut groups: Vec<Vec<String>> = Vec::new();
        for e in &entries {
            if !groups.contains(&e.group_path) && !e.group_path.is_empty() {
                groups.push(e.group_path.clone());
            }
        }

        Ok(ImportPayload {
            entries,
            groups,
            warnings: Vec::new(),
        })
    }
}

fn value_to_entry(v: &serde_json::Value) -> Option<DeepEntry> {
    let obj = v.as_object()?;
    let first = |keys: &[&str]| -> String {
        for k in keys {
            if let Some(s) = obj.get(*k).and_then(|v| v.as_str()) {
                if !s.is_empty() {
                    return s.to_string();
                }
            }
        }
        String::new()
    };

    let title = first(&["title", "name", "label"]);
    if title.is_empty() {
        return None;
    }

    let username = first(&["username", "user", "login"]);
    let password = first(&["password", "pass", "senha"]);
    let url = first(&["url", "website", "site"]);
    let notes = first(&["notes", "comment", "description"]);

    let mut tags: Vec<String> = Vec::new();
    if let Some(tags_arr) = obj.get("tags").and_then(|v| v.as_array()) {
        for t in tags_arr {
            if let Some(s) = t.as_str() {
                if !s.is_empty() {
                    tags.push(s.to_string());
                }
            }
        }
    }

    let group_path: Vec<String> = if let Some(gp) = obj.get("group").and_then(|v| v.as_str()) {
        if !gp.is_empty() {
            gp.split(['/', '\\']).map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect()
        } else {
            Vec::new()
        }
    } else {
        Vec::new()
    };

    let mut fields: Vec<crate::dto::FieldDto> = Vec::new();
    let known = [
        "title", "name", "label", "username", "user", "login", "password", "pass",
        "senha", "url", "website", "site", "notes", "comment", "description",
        "tags", "group",
    ];
    for (k, v) in obj {
        if known.contains(&k.as_str()) {
            continue;
        }
        if let Some(s) = v.as_str() {
            if !s.is_empty() {
                fields.push(crate::dto::FieldDto {
                    name: k.clone(),
                    value: s.to_string(),
                    protected: false,
                });
            }
        }
    }

    Some(DeepEntry {
        group_path: sanitize_group_path(&group_path),
        title,
        username,
        password,
        url,
        notes,
        tags,
        entry_type: "login".to_string(),
        favorite: false,
        icon_builtin: None,
        expires: false,
        expiry: None,
        fields,
        custom_data: Vec::new(),
        otp: None,
        attachments: Vec::new(),
    })
}
