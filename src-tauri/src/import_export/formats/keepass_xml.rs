//! Importador KeePass XML (.xml do KeePass 1.x/2.x e KeePassXC).
//!
//! Formato esperado: KeePassFile XML com grupos e entradas (String, Tags).

use crate::entries::DeepEntry;
use crate::import_export::errors::ImportExportError;
use crate::import_export::importer::{FormatDetection, ImportPayload, Importer};
use crate::import_export::validation::sanitize_group_path;
use base64::Engine;

/// Importador KeePass XML.
pub struct KeePassXmlImporter;

impl Importer for KeePassXmlImporter {
    fn name(&self) -> &str {
        "KeePass XML"
    }

    fn extensions(&self) -> Vec<&str> {
        vec!["xml"]
    }

    fn detect(&self, text: &str) -> Result<FormatDetection, ImportExportError> {
        let trimmed = text.trim();
        if trimmed.starts_with("<?xml") || trimmed.starts_with("<KeePassFile>") {
            if trimmed.contains("KeePassFile") {
                return Ok(FormatDetection {
                    format: "KeePass XML".to_string(),
                    confidence: 0.9,
                    entry_count: None,
                    notes: Some("XML do KeePass/KeePassXC".to_string()),
                });
            }
        }
        Ok(FormatDetection {
            format: "KeePass XML".to_string(),
            confidence: 0.0,
            entry_count: None,
            notes: None,
        })
    }

    fn parse(&self, text: &str) -> Result<ImportPayload, ImportExportError> {
        // Reutiliza o parseador DOM XML existente de backup.rs via cópia local
        // para não criar dependência circular.
        let doc = quick_xml_parse(text)?;
        let root = find_child(&doc, "Root").ok_or_else(|| {
            ImportExportError::InvalidFile("Elemento <Root> não encontrado no KeePass XML.".to_string())
        })?;

        let mut entries: Vec<DeepEntry> = Vec::new();
        let mut groups: Vec<Vec<String>> = Vec::new();
        let mut warnings: Vec<String> = Vec::new();

        process_xml_group(root, &[], &mut entries, &mut groups, &mut warnings, 0)?;

        Ok(ImportPayload {
            entries,
            groups,
            warnings,
        })
    }
}

/// Nó DOM simples para parse XML.
#[derive(Debug, Clone)]
struct XmlNode {
    name: String,
    text: String,
    children: Vec<XmlNode>,
}

fn quick_xml_parse(text: &str) -> Result<XmlNode, ImportExportError> {
    use quick_xml::events::Event;
    use quick_xml::Reader;

    let mut reader = Reader::from_str(text);
    reader.config_mut().trim_text(false);
    let mut stack: Vec<XmlNode> = vec![XmlNode {
        name: "#document".to_string(),
        text: String::new(),
        children: Vec::new(),
    }];
    let mut node_count = 0usize;
    const MAX_NODES: usize = 1_000_000;
    const MAX_DEPTH: usize = 256;

    loop {
        match reader.read_event() {
            Ok(Event::Start(e)) => {
                node_count += 1;
                if node_count > MAX_NODES {
                    return Err(ImportExportError::InvalidFile(
                        "XML excede o limite de 1 milhão de nós.".to_string(),
                    ));
                }
                if stack.len() > MAX_DEPTH {
                    return Err(ImportExportError::InvalidFile(
                        "XML excede a profundidade máxima de 256.".to_string(),
                    ));
                }
                let name = String::from_utf8_lossy(e.name().as_ref()).to_string();
                stack.push(XmlNode {
                    name,
                    text: String::new(),
                    children: Vec::new(),
                });
            }
            Ok(Event::Empty(e)) => {
                node_count += 1;
                if node_count > MAX_NODES {
                    return Err(ImportExportError::InvalidFile(
                        "XML excede o limite de 1 milhão de nós.".to_string(),
                    ));
                }
                let name = String::from_utf8_lossy(e.name().as_ref()).to_string();
                if let Some(parent) = stack.last_mut() {
                    parent.children.push(XmlNode {
                        name,
                        text: String::new(),
                        children: Vec::new(),
                    });
                }
            }
            Ok(Event::Text(e)) => {
                let text = e.xml10_content().map(|c| c.to_string()).unwrap_or_default();
                if let Some(top) = stack.last_mut() {
                    top.text.push_str(&text);
                }
            }
            Ok(Event::End(_)) => {
                if stack.len() > 1 {
                    let node = stack.pop().expect("nó presente");
                    if let Some(parent) = stack.last_mut() {
                        parent.children.push(node);
                    }
                }
            }
            Ok(Event::Eof) => break,
            Ok(_) => {}
            Err(_) => return Err(ImportExportError::InvalidFile("XML inválido ou corrompido.".to_string())),
        }
    }

    Ok(stack
        .into_iter()
        .next()
        .unwrap_or_else(|| XmlNode {
            name: "#document".to_string(),
            text: String::new(),
            children: Vec::new(),
        }))
}

fn find_child<'a>(node: &'a XmlNode, name: &str) -> Option<&'a XmlNode> {
    node.children.iter().find(|c| c.name == name)
}

fn child_text(node: &XmlNode, name: &str) -> String {
    node.children
        .iter()
        .find(|c| c.name == name)
        .map(|c| c.text.trim().to_string())
        .unwrap_or_default()
}

fn process_xml_group(
    node: &XmlNode,
    path: &[String],
    entries: &mut Vec<DeepEntry>,
    groups: &mut Vec<Vec<String>>,
    warnings: &mut Vec<String>,
    depth: usize,
) -> Result<(), ImportExportError> {
    if depth > 256 {
        return Err(ImportExportError::InvalidFile("XML muito profundamente aninhado.".to_string()));
    }

    let name = child_text(node, "Name");
    let mut own_path = path.to_vec();
    if !name.is_empty() {
        own_path.push(name.clone());
    }

    if !own_path.is_empty() && !groups.contains(&own_path) {
        groups.push(own_path.clone());
    }

    for child in &node.children {
        match child.name.as_str() {
            "Group" => {
                process_xml_group(child, &own_path, entries, groups, warnings, depth + 1)?;
            }
            "Entry" => {
                let deep = convert_xml_entry(child, &own_path);
                if deep.title.is_empty() && deep.username.is_empty() && deep.password.is_empty() {
                    continue;
                }
                entries.push(deep);
            }
            _ => {}
        }
    }
    Ok(())
}

fn convert_xml_entry(node: &XmlNode, path: &[String]) -> DeepEntry {
    let mut fields_out: Vec<crate::dto::FieldDto> = Vec::new();
    let mut deep = DeepEntry {
        group_path: sanitize_group_path(path),
        title: String::new(),
        username: String::new(),
        password: String::new(),
        url: String::new(),
        notes: String::new(),
        tags: Vec::new(),
        entry_type: "login".to_string(),
        favorite: false,
        icon_builtin: child_text(node, "IconID").parse::<usize>().ok(),
        expires: false,
        expiry: None,
        fields: Vec::new(),
        custom_data: Vec::new(),
        otp: None,
        attachments: Vec::new(),
    };

    for child in &node.children {
        match child.name.as_str() {
            "String" => {
                let key = child_text(child, "Key");
                let value_node = child.children.iter().find(|c| c.name == "Value");
                let (value, _protected) = match value_node {
                    Some(v) => {
                        let is_protected = v
                            .children
                            .iter()
                            .find(|c| c.name == "Protected")
                            .map(|c| c.text.trim() == "true")
                            .unwrap_or(false);
                        let val = if is_protected {
                            // Base64 decodificado.
                            match base64::engine::general_purpose::STANDARD.decode(child.text.trim()) {
                                Ok(b) => String::from_utf8_lossy(&b).to_string(),
                                _ => child.text.trim().to_string(),
                            }
                        } else {
                            child.text.clone()
                        };
                        (val, is_protected)
                    }
                    None => (String::new(), false),
                };
                match key.as_str() {
                    "Title" => deep.title = value,
                    "UserName" => deep.username = value,
                    "Password" => deep.password = value,
                    "URL" => deep.url = value,
                    "Notes" => deep.notes = value,
                    "OTP" => deep.otp = Some(value),
                    _ => {
                        fields_out.push(crate::dto::FieldDto {
                            name: key,
                            value,
                            protected: _protected,
                        });
                    }
                }
            }
            "Tags" => {
                deep.tags = child
                    .text
                    .split([';', ','])
                    .map(|s| s.trim().to_string())
                    .filter(|s| !s.is_empty())
                    .collect();
            }
            _ => {}
        }
    }
    deep.fields = fields_out;
    deep
}
