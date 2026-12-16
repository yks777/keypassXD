//! Importador Proton Pass (.csv ou .json).

use serde::Deserialize;

use crate::entries::DeepEntry;
use crate::import_export::errors::ImportExportError;
use crate::import_export::importer::{FormatDetection, ImportPayload, Importer};
use crate::import_export::mapping::proton_pass_mapping;
use crate::import_export::validation::sanitize_group_path;

/// Export JSON do Proton Pass.
#[derive(Debug, Deserialize)]
struct ProtonPassExport {
    #[serde(default)]
    data: Vec<ProtonPassItem>,
}

#[derive(Debug, Deserialize)]
struct ProtonPassItem {
    #[serde(default)]
    name: String,
    #[serde(default)]
    username: String,
    #[serde(default)]
    password: String,
    #[serde(default)]
    url: String,
    #[serde(default)]
    notes: String,
    #[serde(default)]
    r#type: String,
}

/// Importador Proton Pass.
pub struct ProtonPassImporter;

impl Importer for ProtonPassImporter {
    fn name(&self) -> &str {
        "Proton Pass"
    }

    fn extensions(&self) -> Vec<&str> {
        vec!["csv", "json"]
    }

    fn detect(&self, text: &str) -> Result<FormatDetection, ImportExportError> {
        let trimmed = text.trim();
        if trimmed.starts_with('{') {
            // JSON: verificar se tem campos Proton Pass.
            if trimmed.contains("\"name\"") && (trimmed.contains("\"username\"") || trimmed.contains("\"password\"")) {
                return Ok(FormatDetection {
                    format: "Proton Pass".to_string(),
                    confidence: 0.75,
                    entry_count: None,
                    notes: Some("JSON do Proton Pass".to_string()),
                });
            }
        } else {
            // CSV: verificar cabeçalho.
            let first_line = trimmed.lines().next().unwrap_or("");
            let lower = first_line.to_ascii_lowercase();
            if lower.contains("name") && lower.contains("username") && lower.contains("password") {
                return Ok(FormatDetection {
                    format: "Proton Pass".to_string(),
                    confidence: 0.7,
                    entry_count: None,
                    notes: Some("CSV do Proton Pass".to_string()),
                });
            }
        }
        Ok(FormatDetection {
            format: "Proton Pass".to_string(),
            confidence: 0.0,
            entry_count: None,
            notes: None,
        })
    }

    fn parse(&self, text: &str) -> Result<ImportPayload, ImportExportError> {
        let trimmed = text.trim();
        if trimmed.starts_with('{') {
            self.parse_json(trimmed)
        } else {
            self.parse_csv(trimmed)
        }
    }
}

impl ProtonPassImporter {
    fn parse_json(&self, text: &str) -> Result<ImportPayload, ImportExportError> {
        let export: ProtonPassExport = serde_json::from_str(text)
            .map_err(|e| ImportExportError::ParseError(format!("JSON inválido: {}", e)))?;

        let mapping = proton_pass_mapping();
        let mut entries: Vec<DeepEntry> = Vec::new();
        let mut groups: Vec<Vec<String>> = Vec::new();

        for item in &export.data {
            let mut record: std::collections::HashMap<String, String> = std::collections::HashMap::new();
            record.insert("name".to_string(), item.name.clone());
            record.insert("username".to_string(), item.username.clone());
            record.insert("password".to_string(), item.password.clone());
            record.insert("url".to_string(), item.url.clone());
            record.insert("notes".to_string(), item.notes.clone());

            let mut deep = mapping.apply(&record);
            let group_path: Vec<String> = sanitize_group_path(&deep.group_path);
            deep.group_path = group_path;

            if deep.title.is_empty() && deep.username.is_empty() && deep.password.is_empty() {
                continue;
            }
            if !groups.contains(&deep.group_path) && !deep.group_path.is_empty() {
                groups.push(deep.group_path.clone());
            }
            entries.push(deep);
        }

        Ok(ImportPayload {
            entries,
            groups,
            warnings: Vec::new(),
        })
    }

    fn parse_csv(&self, text: &str) -> Result<ImportPayload, ImportExportError> {
        let rows = parse_csv_loose(text);
        if rows.is_empty() {
            return Err(ImportExportError::InvalidFile("CSV vazio.".to_string()));
        }

        let headers: Vec<String> = rows[0]
            .iter()
            .map(|h| h.trim().to_ascii_lowercase())
            .collect();
        let mapping = proton_pass_mapping();
        let mut entries: Vec<DeepEntry> = Vec::new();
        let mut groups: Vec<Vec<String>> = Vec::new();

        for row in rows.iter().skip(1) {
            if row.iter().all(|f| f.trim().is_empty()) {
                continue;
            }
            let mut record: std::collections::HashMap<String, String> = std::collections::HashMap::new();
            for (hi, header) in headers.iter().enumerate() {
                if let Some(val) = row.get(hi) {
                    record.insert(header.clone(), val.clone());
                }
            }

            let mut deep = mapping.apply(&record);
            let group_path: Vec<String> = sanitize_group_path(&deep.group_path);
            deep.group_path = group_path;

            if deep.title.is_empty() && deep.username.is_empty() && deep.password.is_empty() {
                continue;
            }
            if !groups.contains(&deep.group_path) && !deep.group_path.is_empty() {
                groups.push(deep.group_path.clone());
            }
            entries.push(deep);
        }

        Ok(ImportPayload {
            entries,
            groups,
            warnings: Vec::new(),
        })
    }
}

fn parse_csv_loose(text: &str) -> Vec<Vec<String>> {
    let mut rows: Vec<Vec<String>> = Vec::new();
    let mut row: Vec<String> = Vec::new();
    let mut field = String::new();
    let mut in_quotes = false;
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if in_quotes {
            if c == '"' {
                if chars.peek() == Some(&'"') {
                    chars.next();
                    field.push('"');
                } else {
                    in_quotes = false;
                }
            } else {
                field.push(c);
            }
        } else if c == '"' && field.is_empty() {
            in_quotes = true;
        } else if c == ',' {
            row.push(std::mem::take(&mut field));
        } else if c == '\n' || c == '\r' {
            if c == '\r' && chars.peek() == Some(&'\n') {
                chars.next();
            }
            row.push(std::mem::take(&mut field));
            rows.push(std::mem::take(&mut row));
        } else {
            field.push(c);
        }
    }
    if !field.is_empty() || !row.is_empty() {
        row.push(field);
        rows.push(row);
    }
    rows.into_iter()
        .filter(|r| !(r.len() == 1 && r[0].trim().is_empty()))
        .collect()
}
