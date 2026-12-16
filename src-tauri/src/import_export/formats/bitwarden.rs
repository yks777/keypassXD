//! Importador Bitwarden (.json exportado do Bitwarden).
//!
//! Formato esperado: exportação JSON do Bitwarden com coleções, pastas,
//! itens (login, secure note, card, identity).

use serde::Deserialize;

use crate::entries::DeepEntry;
use crate::import_export::errors::ImportExportError;
use crate::import_export::importer::{FormatDetection, ImportPayload, Importer};
use crate::import_export::mapping::bitwarden_mapping;
use crate::import_export::validation::sanitize_group_path;

/// Estrutura do export JSON do Bitwarden.
#[derive(Debug, Deserialize)]
struct BitwardenExport {
    #[serde(default)]
    folders: Vec<BitwardenFolder>,
    #[serde(default)]
    collections: Vec<BitwardenCollection>,
    #[serde(default)]
    items: Vec<BitwardenItem>,
}

#[derive(Debug, Deserialize)]
struct BitwardenFolder {
    id: String,
    name: String,
}

#[derive(Debug, Deserialize)]
struct BitwardenCollection {
    id: String,
    name: String,
}

#[derive(Debug, Deserialize)]
struct BitwardenItem {
    #[serde(default)]
    id: Option<String>,
    name: String,
    #[serde(default)]
    r#type: u32, // 1=login, 2=secure note, 3=card, 4=identity
    #[serde(default)]
    folder_id: Option<String>,
    #[serde(default)]
    collection_ids: Option<Vec<String>>,
    #[serde(default)]
    login: Option<BitwardenLogin>,
    #[serde(default)]
    secure_note: Option<BitwardenSecureNote>,
    #[serde(default)]
    card: Option<BitwardenCard>,
    #[serde(default)]
    identity: Option<BitwardenIdentity>,
    #[serde(default)]
    notes: String,
    #[serde(default)]
    revision_date: String,
}

#[derive(Debug, Deserialize)]
struct BitwardenLogin {
    #[serde(default)]
    username: String,
    #[serde(default)]
    password: String,
    #[serde(default)]
    uris: Option<Vec<BitwardenUri>>,
    #[serde(default)]
    totp: Option<String>,
}

#[derive(Debug, Deserialize)]
struct BitwardenUri {
    #[serde(default)]
    uri: String,
}

#[derive(Debug, Deserialize)]
struct BitwardenSecureNote {
    #[serde(default)]
    content: String,
}

#[derive(Debug, Deserialize)]
struct BitwardenCard {
    #[serde(default)]
    cardholder_name: String,
    #[serde(default)]
    brand: String,
    #[serde(default)]
    number: String,
    #[serde(default)]
    exp_month: String,
    #[serde(default)]
    exp_year: String,
    #[serde(default)]
    code: String,
}

#[derive(Debug, Deserialize)]
struct BitwardenIdentity {
    #[serde(default)]
    first_name: String,
    #[serde(default)]
    last_name: String,
    #[serde(default)]
    email: String,
    #[serde(default)]
    address1: String,
    #[serde(default)]
    address2: String,
    #[serde(default)]
    city: String,
    #[serde(default)]
    state: String,
    #[serde(default)]
    postal_code: String,
    #[serde(default)]
    country: String,
    #[serde(default)]
    phone: String,
    #[serde(default)]
    ssn: String,
    #[serde(default)]
    username: String,
    #[serde(default)]
    passport_number: String,
    #[serde(default)]
    license_number: String,
}

/// Importador Bitwarden.
pub struct BitwardenImporter;

impl Importer for BitwardenImporter {
    fn name(&self) -> &str {
        "Bitwarden"
    }

    fn extensions(&self) -> Vec<&str> {
        vec!["json"]
    }

    fn detect(&self, text: &str) -> Result<FormatDetection, ImportExportError> {
        let trimmed = text.trim();
        if !trimmed.starts_with('{') {
            return Ok(FormatDetection {
                format: "Bitwarden".to_string(),
                confidence: 0.0,
                entry_count: None,
                notes: None,
            });
        }
        let has_folders = trimmed.contains("\"folders\"");
        let has_items = trimmed.contains("\"items\"");
        let has_type_field = trimmed.contains("\"type\":1") || trimmed.contains("\"type\": 1");
        let has_login = trimmed.contains("\"login\"");

        if has_items && (has_login || has_type_field) {
            let entry_count = count_bitwarden_items(trimmed);
            Ok(FormatDetection {
                format: "Bitwarden".to_string(),
                confidence: 0.85,
                entry_count,
                notes: if has_folders {
                    Some("Com coleções/pastas".to_string())
                } else {
                    None
                },
            })
        } else {
            Ok(FormatDetection {
                format: "Bitwarden".to_string(),
                confidence: 0.0,
                entry_count: None,
                notes: None,
            })
        }
    }

    fn parse(&self, text: &str) -> Result<ImportPayload, ImportExportError> {
        let export: BitwardenExport = serde_json::from_str(text)
            .map_err(|e| ImportExportError::ParseError(format!("JSON inválido: {}", e)))?;

        let mapping = bitwarden_mapping();
        let mut entries: Vec<DeepEntry> = Vec::new();
        let mut groups: Vec<Vec<String>> = Vec::new();

        // Mapa de nomes de pasta/coleção por ID.
        let mut folder_names: std::collections::HashMap<String, String> = std::collections::HashMap::new();
        for f in &export.folders {
            folder_names.insert(f.id.clone(), f.name.clone());
        }
        for c in &export.collections {
            folder_names.insert(c.id.clone(), c.name.clone());
        }

        for item in &export.items {
            let mut record: std::collections::HashMap<String, String> = std::collections::HashMap::new();
            record.insert("name".to_string(), item.name.clone());
            record.insert("notes".to_string(), item.notes.clone());

            // Grupo a partir da pasta ou coleção.
            if let Some(ref fid) = item.folder_id {
                if let Some(name) = folder_names.get(fid) {
                    record.insert("collection.name".to_string(), name.clone());
                }
            }
            if let Some(ref cids) = item.collection_ids {
                if let Some(first) = cids.first() {
                    if let Some(name) = folder_names.get(first) {
                        record.insert("collection.name".to_string(), name.clone());
                    }
                }
            }

            // Campos do login.
            if let Some(ref login) = item.login {
                record.insert("login.username".to_string(), login.username.clone());
                record.insert("login.password".to_string(), login.password.clone());
                if let Some(ref uris) = login.uris {
                    let urls: Vec<String> = uris
                        .iter()
                        .filter_map(|u| {
                            if !u.uri.is_empty() {
                                Some(u.uri.clone())
                            } else {
                                None
                            }
                        })
                        .collect();
                    if !urls.is_empty() {
                        record.insert("login.uris".to_string(), urls.join(" "));
                    }
                }
                if let Some(ref totp) = login.totp {
                    if !totp.is_empty() {
                        record.insert("login.totp".to_string(), totp.clone());
                    }
                }
            }

            // Tipo de entrada.
            let etype = match item.r#type {
                1 => "login",
                2 => "documento",
                3 => "cartao",
                4 => "identidade",
                _ => "outro",
            };
            record.insert("type".to_string(), etype.to_string());

            // Campos específicos de cartão.
            if let Some(ref card) = item.card {
                if !card.cardholder_name.is_empty() {
                    record.insert("cardholder_name".to_string(), card.cardholder_name.clone());
                }
                if !card.brand.is_empty() {
                    record.insert("card_brand".to_string(), card.brand.clone());
                }
                if !card.number.is_empty() {
                    record.insert("card_number".to_string(), card.number.clone());
                }
                if !card.exp_month.is_empty() || !card.exp_year.is_empty() {
                    record.insert(
                        "card_expiry".to_string(),
                        format!("{}/{}", card.exp_month, card.exp_year),
                    );
                }
                if !card.code.is_empty() {
                    record.insert("card_cvv".to_string(), card.code.clone());
                }
            }

            // Campos específicos de identidade.
            if let Some(ref ident) = item.identity {
                if !ident.first_name.is_empty() {
                    record.insert("first_name".to_string(), ident.first_name.clone());
                }
                if !ident.last_name.is_empty() {
                    record.insert("last_name".to_string(), ident.last_name.clone());
                }
                if !ident.email.is_empty() {
                    record.insert("email".to_string(), ident.email.clone());
                }
            }

            let mut deep = mapping.apply(&record);
            let group_path: Vec<String> = sanitize_group_path(&deep.group_path);
            deep.group_path = group_path;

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

fn count_bitwarden_items(text: &str) -> Option<usize> {
    let mut count = 0usize;
    let mut start = 0usize;
    while let Some(pos) = text[start..].find("\"name\"") {
        count += 1;
        start += pos + 6;
        if count > 10_000 {
            break;
        }
    }
    if count > 0 {
        Some(count)
    } else {
        None
    }
}
