//! Mapeamento de campos entre formatos externos e o modelo interno KeyPassXD.

use crate::entries::DeepEntry;

/// Um mapeamento de campo: origem → destino.
#[derive(Debug, Clone)]
pub struct FieldMapping {
    pub source: String,  // nome do campo no formato de origem
    pub target: String,  // nome do campo no modelo interno (ex.: "title", "username")
}

/// Conjunto completo de mapeamentos para um formato.
#[derive(Debug, Clone, Default)]
pub struct FormatMapping {
    pub fields: Vec<FieldMapping>,
    /// Nome do campo que representa o grupo/caminho, se houver.
    pub group_field: Option<String>,
    /// Separador de níveis de grupo no campo de grupo (ex.: "/").
    pub group_separator: Option<String>,
}

impl FormatMapping {
    /// Aplica o mapeamento a um registro bruto (chave → valor), produzindo um DeepEntry.
    pub fn apply(&self, record: &std::collections::HashMap<String, String>) -> DeepEntry {
        let mut title = String::new();
        let mut username = String::new();
        let mut password = String::new();
        let mut url = String::new();
        let mut notes = String::new();
        let mut tags: Vec<String> = Vec::new();
        let mut entry_type = "login".to_string();
        let mut fields: Vec<crate::dto::FieldDto> = Vec::new();
        let mut custom_data: Vec<crate::dto::FieldDto> = Vec::new();
        let mut otp: Option<String> = None;

        for m in &self.fields {
            let value = match record.get(&m.source) {
                Some(v) => v.clone(),
                None => continue,
            };
            if value.is_empty() {
                continue;
            }
            match m.target.as_str() {
                "title" => title = value,
                "username" => username = value,
                "password" => password = value,
                "url" => url = value,
                "notes" => notes = value,
                "otp" => otp = Some(value),
                "tags" => {
                    tags = value.split([',', ';']).map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect();
                }
                "entry_type" => entry_type = value,
                "favorite" => {
                    custom_data.push(crate::dto::FieldDto {
                        name: crate::dto::FAVORITE_KEY.to_string(),
                        value: if value == "1" || value.eq_ignore_ascii_case("true") { "1".to_string() } else { "0".to_string() },
                        protected: false,
                    });
                }
                other => {
                    fields.push(crate::dto::FieldDto {
                        name: other.to_string(),
                        value,
                        protected: false,
                    });
                }
            }
        }

        // Caminho do grupo a partir do campo de grupo, se definido.
        let group_path = if let Some(ref gf) = self.group_field {
            if let Some(raw) = record.get(gf) {
                let sep = self.group_separator.as_deref().unwrap_or("/");
                raw.split(sep).map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect()
            } else {
                Vec::new()
            }
        } else {
            Vec::new()
        };

        DeepEntry {
            group_path,
            title,
            username,
            password,
            url,
            notes,
            tags,
            entry_type,
            favorite: false,
            icon_builtin: None,
            expires: false,
            expiry: None,
            fields,
            custom_data,
            otp,
            attachments: Vec::new(),
        }
    }
}

/// Mapeamentos pré-definidos por formato conhecido.
pub fn bitwarden_mapping() -> FormatMapping {
    FormatMapping {
        fields: vec![
            FieldMapping { source: "name".to_string(), target: "title".to_string() },
            FieldMapping { source: "login.username".to_string(), target: "username".to_string() },
            FieldMapping { source: "login.password".to_string(), target: "password".to_string() },
            FieldMapping { source: "login.uris".to_string(), target: "url".to_string() },
            FieldMapping { source: "notes".to_string(), target: "notes".to_string() },
            FieldMapping { source: "type".to_string(), target: "entry_type".to_string() },
        ],
        group_field: Some("collection.name".to_string()),
        group_separator: Some("/".to_string()),
    }
}

pub fn onepassword_mapping() -> FormatMapping {
    FormatMapping {
        fields: vec![
            FieldMapping { source: "title".to_string(), target: "title".to_string() },
            FieldMapping { source: "username".to_string(), target: "username".to_string() },
            FieldMapping { source: "password".to_string(), target: "password".to_string() },
            FieldMapping { source: "website".to_string(), target: "url".to_string() },
            FieldMapping { source: "notes".to_string(), target: "notes".to_string() },
        ],
        group_field: None,
        group_separator: None,
    }
}

pub fn proton_pass_mapping() -> FormatMapping {
    FormatMapping {
        fields: vec![
            FieldMapping { source: "name".to_string(), target: "title".to_string() },
            FieldMapping { source: "username".to_string(), target: "username".to_string() },
            FieldMapping { source: "password".to_string(), target: "password".to_string() },
            FieldMapping { source: "url".to_string(), target: "url".to_string() },
            FieldMapping { source: "notes".to_string(), target: "notes".to_string() },
        ],
        group_field: None,
        group_separator: None,
    }
}
