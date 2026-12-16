//! Importador 1Password (.csv exportado do 1Password).
//!
//! Colunas esperadas: title, username, password, website, notes, etc.

use crate::entries::DeepEntry;
use crate::import_export::errors::ImportExportError;
use crate::import_export::importer::{FormatDetection, ImportPayload, Importer};
use crate::import_export::mapping::onepassword_mapping;
use crate::import_export::validation::sanitize_group_path;

/// Importador 1Password CSV.
pub struct OnePasswordImporter;

impl Importer for OnePasswordImporter {
    fn name(&self) -> &str {
        "1Password"
    }

    fn extensions(&self) -> Vec<&str> {
        vec!["csv", "1pif", "txt"]
    }

    fn detect(&self, text: &str) -> Result<FormatDetection, ImportExportError> {
        let trimmed = text.trim();
        if trimmed.starts_with('{') || trimmed.starts_with('[') {
            return Ok(FormatDetection {
                format: "1Password".to_string(),
                confidence: 0.0,
                entry_count: None,
                notes: None,
            });
        }
        // 1Password CSV começa com "title,username,password,website,notes"
        let first_line = trimmed.lines().next().unwrap_or("");
        let lower = first_line.to_ascii_lowercase();
        if lower.contains("title") && lower.contains("username") && lower.contains("password") {
            let confidence = if lower.contains("1password") || lower.contains("website") {
                0.8
            } else {
                0.5
            };
            let entry_count = count_csv_rows(trimmed);
            Ok(FormatDetection {
                format: "1Password".to_string(),
                confidence,
                entry_count,
                notes: Some("CSV do 1Password".to_string()),
            })
        } else {
            Ok(FormatDetection {
                format: "1Password".to_string(),
                confidence: 0.0,
                entry_count: None,
                notes: None,
            })
        }
    }

    fn parse(&self, text: &str) -> Result<ImportPayload, ImportExportError> {
        let rows = parse_csv_loose(text);
        if rows.is_empty() {
            return Err(ImportExportError::InvalidFile("CSV vazio.".to_string()));
        }

        let headers: Vec<String> = rows[0]
            .iter()
            .map(|h| h.trim().to_ascii_lowercase())
            .collect();
        let mapping = onepassword_mapping();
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

            if entries.len() > 50_000 {
                break;
            }
        }

        Ok(ImportPayload {
            entries,
            groups,
            warnings: Vec::new(),
        })
    }
}

/// Parsing CSV simples (sem dependência externa de CSV crate).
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

fn count_csv_rows(text: &str) -> Option<usize> {
    let count = text.lines().count().saturating_sub(1); // subtrai cabeçalho
    if count > 0 { Some(count) } else { None }
}
