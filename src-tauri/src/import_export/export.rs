//! Exportação avançada (Fase 3, Módulo 3).
//!
//! Suporta exportadores independentes por formato (CSV, JSON, HTML, KDBX)
//! com seleção seletiva (grupos, entradas, favoritos) e aviso de segurança.

use serde::Serialize;

use crate::entries::DeepEntry;
use crate::import_export::errors::ImportExportError;

/// Resultado de uma exportação.
#[derive(Debug, Clone, serde::Serialize)]
pub struct ExportResult {
    pub format: String,
    pub path: std::path::PathBuf,
    pub entry_count: usize,
    pub bytes: u64,
}

/// Critérios de seleção para exportação seletiva.
#[derive(Debug, Clone, Default)]
pub struct ExportSelection {
    pub include_favorites_only: bool,
    pub group_paths: Vec<Vec<String>>,
    pub entry_types: Vec<String>,
    pub include_attachments: bool,
    pub include_history: bool,
    pub exclude_empty_passwords: bool,
}

/// Trait para exportadores de formato específico.
pub trait Exporter: Send + Sync {
    fn name(&self) -> &str;
    fn extension(&self) -> &str;
    fn mime_type(&self) -> &str;
    fn export(
        &self,
        entries: &[DeepEntry],
        selection: &ExportSelection,
        output_path: &std::path::Path,
    ) -> Result<ExportResult, ImportExportError>;
}

/// Exportador CSV.
pub struct CsvExporter;

impl Exporter for CsvExporter {
    fn name(&self) -> &str {
        "CSV"
    }
    fn extension(&self) -> &str {
        "csv"
    }
    fn mime_type(&self) -> &str {
        "text/csv"
    }
    fn export(
        &self,
        entries: &[DeepEntry],
        selection: &ExportSelection,
        output_path: &std::path::Path,
    ) -> Result<ExportResult, ImportExportError> {
        let filtered = filter_entries(entries, selection);
        let mut content = String::from(
            "title,username,password,url,notes,tags,group,type\n",
        );
        for e in &filtered {
            content.push_str(&csv_field(&e.title));
            content.push(',');
            content.push_str(&csv_field(&e.username));
            content.push(',');
            content.push_str(&csv_field(&e.password));
            content.push(',');
            content.push_str(&csv_field(&e.url));
            content.push(',');
            content.push_str(&csv_field(&e.notes));
            content.push(',');
            content.push_str(&csv_field(&e.tags.join("; ")));
            content.push(',');
            content.push_str(&csv_field(&e.group_path.join("/")));
            content.push(',');
            content.push_str(&csv_field(&e.entry_type));
            content.push('\n');
        }
        std::fs::write(output_path, content.as_bytes()).map_err(|e| {
            ImportExportError::IoError(format!("Falha ao escrever CSV: {}", e))
        })?;
        let bytes = std::fs::metadata(output_path)
            .map(|m| m.len())
            .unwrap_or(0);
        Ok(ExportResult {
            format: "CSV".to_string(),
            path: output_path.to_path_buf(),
            entry_count: filtered.len(),
            bytes,
        })
    }
}

/// Exportador JSON.
pub struct JsonExporter;

impl Exporter for JsonExporter {
    fn name(&self) -> &str {
        "JSON"
    }
    fn extension(&self) -> &str {
        "json"
    }
    fn mime_type(&self) -> &str {
        "application/json"
    }
    fn export(
        &self,
        entries: &[DeepEntry],
        selection: &ExportSelection,
        output_path: &std::path::Path,
    ) -> Result<ExportResult, ImportExportError> {
        let filtered = filter_entries(entries, selection);
        #[derive(Serialize)]
        struct JsonEntry {
            title: String,
            username: String,
            password: String,
            url: String,
            notes: String,
            tags: Vec<String>,
            group: Vec<String>,
            r#type: String,
            fields: Vec<crate::dto::FieldDto>,
            otp: Option<String>,
        }
        let data: Vec<JsonEntry> = filtered
            .iter()
            .map(|e| JsonEntry {
                title: e.title.clone(),
                username: e.username.clone(),
                password: e.password.clone(),
                url: e.url.clone(),
                notes: e.notes.clone(),
                tags: e.tags.clone(),
                group: e.group_path.clone(),
                r#type: e.entry_type.clone(),
                fields: e.fields.clone(),
                otp: e.otp.clone(),
            })
            .collect();
        let content =
            serde_json::to_string_pretty(&data).map_err(|e| {
                ImportExportError::SerializeError(format!("Falha ao serializar JSON: {}", e))
            })?;
        std::fs::write(output_path, content.as_bytes()).map_err(|e| {
            ImportExportError::IoError(format!("Falha ao escrever JSON: {}", e))
        })?;
        let bytes = std::fs::metadata(output_path)
            .map(|m| m.len())
            .unwrap_or(0);
        Ok(ExportResult {
            format: "JSON".to_string(),
            path: output_path.to_path_buf(),
            entry_count: filtered.len(),
            bytes,
        })
    }
}

/// Exportador HTML (para impressão).
pub struct HtmlExporter;

impl Exporter for HtmlExporter {
    fn name(&self) -> &str {
        "HTML"
    }
    fn extension(&self) -> &str {
        "html"
    }
    fn mime_type(&self) -> &str {
        "text/html"
    }
    fn export(
        &self,
        entries: &[DeepEntry],
        selection: &ExportSelection,
        output_path: &std::path::Path,
    ) -> Result<ExportResult, ImportExportError> {
        let filtered = filter_entries(entries, selection);
        let mut html = String::new();
        html.push_str("<!DOCTYPE html>\n<html lang=\"pt-BR\">\n<head>\n");
        html.push_str("<meta charset=\"UTF-8\">\n");
        html.push_str("<title>KeyPassXD - Exportação</title>\n");
        html.push_str("<style>\n");
        html.push_str("body{font-family:monospace;background:#1a1a1a;color:#e0e0e0;padding:2rem;}\n");
        html.push_str("h1{color:#c0c0c0;border-bottom:1px solid #333;padding-bottom:0.5rem;}\n");
        html.push_str("table{border-collapse:collapse;width:100%;margin-top:1rem;}\n");
        html.push_str("th,td{border:1px solid #333;padding:0.5rem;text-align:left;}\n");
        html.push_str("th{background:#2a2a2a;color:#c0c0c0;}\n");
        html.push_str("tr:nth-child(even){background:#222;}\n");
        html.push_str(".pwd{color:#a0a0a0;user-select:none;cursor:pointer;}\n");
        html.push_str(".pwd:hover{color:#00ff00;}\n");
        html.push_str(".group{font-weight:bold;color:#808080;}\n");
        html.push_str("</style>\n</head>\n<body>\n");
        html.push_str("<h1>KeyPassXD - Exportação de Entradas</h1>\n");
        html.push_str(
            &format!(
                "<p>Total de entradas: {}</p>\n",
                filtered.len()
            )
        );
        html.push_str("<table>\n");
        html.push_str(
            "<tr><th>Grupo</th><th>Título</th><th>Usuário</th><th>Senha</th><th>URL</th><th>Notas</th><th>Tags</th></tr>\n",
        );
        for e in &filtered {
            html.push_str("<tr>\n");
            html.push_str(&format!(
                "<td class=\"group\">{}</td>",
                escape_html(&e.group_path.join("/"))
            ));
            html.push_str(&format!("<td>{}</td>", escape_html(&e.title)));
            html.push_str(&format!("<td>{}</td>", escape_html(&e.username)));
            html.push_str(&format!(
                "<td class=\"pwd\" onclick=\"this.style.color=this.style.color==='#00ff00'?'#a0a0a0':'#00ff00'\">{}</td>",
                mask_password(&e.password)
            ));
            html.push_str(&format!("<td>{}</td>", escape_html(&e.url)));
            html.push_str(&format!("<td>{}</td>", escape_html(&e.notes)));
            html.push_str(&format!("<td>{}</td>", escape_html(&e.tags.join(", "))));
            html.push_str("</tr>\n");
        }
        html.push_str("</table>\n");
        html.push_str("<p style=\"margin-top:2rem;color:#808080;\">Exportado pelo KeyPassXD</p>\n");
        html.push_str("</body>\n</html>\n");
        std::fs::write(output_path, html.as_bytes()).map_err(|e| {
            ImportExportError::IoError(format!("Falha ao escrever HTML: {}", e))
        })?;
        let bytes = std::fs::metadata(output_path)
            .map(|m| m.len())
            .unwrap_or(0);
        Ok(ExportResult {
            format: "HTML".to_string(),
            path: output_path.to_path_buf(),
            entry_count: filtered.len(),
            bytes,
        })
    }
}

/// Exportador KDBX.
pub struct KdbxExporter;

impl Exporter for KdbxExporter {
    fn name(&self) -> &str {
        "KDBX"
    }
    fn extension(&self) -> &str {
        "kdbx"
    }
    fn mime_type(&self) -> &str {
        "application/x-keepass"
    }
    fn export(
        &self,
        entries: &[DeepEntry],
        selection: &ExportSelection,
        _output_path: &std::path::Path,
    ) -> Result<ExportResult, ImportExportError> {
        let _filtered = filter_entries(entries, selection);
        // KDBX export requer uma sessão de cofre ativa (chave mestra).
        // Isso é tratado nos comandos de exportação que abrem/criam o KDBX.
        Err(ImportExportError::UnsupportedFormat(
            "Exportação KDBX requer sessão de cofre ativa. Use o comando export_kdbx_comando.".to_string(),
        ))
    }
}

/// Filtra entradas conforme seleção.
fn filter_entries<'a>(
    entries: &'a [DeepEntry],
    selection: &ExportSelection,
) -> Vec<&'a DeepEntry> {
    entries
        .iter()
        .filter(|e| {
            if selection.include_favorites_only && !e.favorite {
                return false;
            }
            if !selection.entry_types.is_empty()
                && !selection.entry_types.contains(&e.entry_type)
            {
                return false;
            }
            if !selection.group_paths.is_empty() {
                let mut match_group = false;
                for gp in &selection.group_paths {
                    if starts_with(&e.group_path, gp) {
                        match_group = true;
                        break;
                    }
                }
                if !match_group {
                    return false;
                }
            }
            if selection.exclude_empty_passwords && e.password.is_empty() {
                return false;
            }
            true
        })
        .collect()
}

fn starts_with(path: &[String], prefix: &[String]) -> bool {
    if prefix.len() > path.len() {
        return false;
    }
    path.iter()
        .zip(prefix.iter())
        .all(|(a, b)| a == b)
}

fn csv_field(s: &str) -> String {
    if s.contains(',') || s.contains('"') || s.contains('\n') {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.to_string()
    }
}

fn escape_html(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

fn mask_password(pwd: &str) -> String {
    if pwd.is_empty() {
        String::new()
    } else {
        "•".repeat(pwd.len().min(32))
    }
}

/// Registro de exportadores disponíveis.
#[derive(Default)]
pub struct ExporterRegistry {
    exporters: Vec<Box<dyn Exporter>>,
}

impl ExporterRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register(&mut self, exporter: Box<dyn Exporter>) {
        self.exporters.push(exporter);
    }

    pub fn list(&self) -> Vec<(String, String, String)> {
        self.exporters
            .iter()
            .map(|e| (e.name().to_string(), e.extension().to_string(), e.mime_type().to_string()))
            .collect()
    }

    pub fn find(&self, name: &str) -> Option<&dyn Exporter> {
        self.exporters.iter().find(|e| e.name() == name).map(|e| e.as_ref())
    }

    pub fn find_by_extension(&self, ext: &str) -> Option<&dyn Exporter> {
        self.exporters
            .iter()
            .find(|e| e.extension() == ext)
            .map(|e| e.as_ref())
    }
}

/// Cria um registro com todos os exportadores nativos disponíveis.
pub fn default_registry() -> ExporterRegistry {
    let mut reg = ExporterRegistry::new();
    reg.register(Box::new(CsvExporter));
    reg.register(Box::new(JsonExporter));
    reg.register(Box::new(HtmlExporter));
    reg.register(Box::new(KdbxExporter));
    reg
}
