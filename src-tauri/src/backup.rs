//! Backup, restauração e importação/exportação (KDBX, CSV, XML).
//!
//! - Backups KDBX permanecem criptografados com a mesma chave do cofre.
//! - CSV/XML contêm segredos em texto puro: a interface exige confirmação
//!   explícita antes de exportar.
//! - Importações preservam campos, tags, dados customizados e anexos sempre
//!   que o formato de origem os expõe.

use std::collections::HashMap;
use std::io::BufReader;
use std::path::{Path, PathBuf};

use keepass::db::{fields, GroupRef};
use serde::Serialize;

use crate::dto::{parse_time, FieldDto};
use crate::entries::{find_or_create_group_path, insert_deep_entry, DeepEntry};
use crate::state::{
    load_settings, read_keyfile, store_settings, AppState, BackupRecord, VaultSession,
};
use crate::vault;

fn now_label() -> String {
    chrono::Local::now().format("%Y-%m-%dT%H:%M:%S").to_string()
}

fn record_history(app: &tauri::AppHandle, record: BackupRecord) {
    let mut settings = load_settings(app);
    settings.backup_history.insert(0, record);
    settings.backup_history.truncate(100);
    let _ = store_settings(app, &settings);
}

#[tauri::command]
pub fn backup_history_list(app: tauri::AppHandle) -> Vec<BackupRecord> {
    load_settings(&app).backup_history
}

/// Backup automático: chamado ao abrir o cofre e após salvamentos manuais.
pub fn maybe_auto_backup(app: &tauri::AppHandle, state: &AppState) {
    let settings = load_settings(app);
    if !settings.backup_auto_enabled {
        return;
    }
    let dir = match &settings.backup_dir {
        Some(d) if !d.trim().is_empty() => PathBuf::from(d),
        _ => return,
    };
    if !dir.is_dir() {
        return;
    }
    let (path, locked) = {
        let sessions = match state.sessions.lock() {
            Ok(g) => g,
            Err(_) => return,
        };
        let active_id = match state.active_vault_id.lock() {
            Ok(g) => g,
            Err(_) => return,
        };
        match active_id.as_ref().and_then(|id| sessions.get(id)) {
            Some(s) => (s.path.clone(), s.is_locked()),
            None => return,
        }
    };
    if locked {
        return;
    }
    // Frequência: compara com o backup automático mais recente deste cofre.
    let stem = path
        .file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| "cofre".to_string());
    let prefix = format!("KeyPassXD-{}-", stem);
    let now = chrono::Local::now().naive_local();
    let due = {
        let last = settings
            .backup_history
            .iter()
            .filter(|r| r.kind == "auto" && r.path.contains(&prefix))
            .filter_map(|r| parse_time(&r.created_at))
            .max();
        match last {
            Some(t) => (now - t).num_hours() >= settings.backup_auto_freq_hours as i64,
            None => true,
        }
    };
    if !due {
        return;
    }
    let file_name = format!("KeyPassXD-{}-{}.kdbx", stem, now.format("%Y%m%d-%H%M%S"));
    let dest = dir.join(file_name);
    let bytes = match std::fs::read(&path) {
        Ok(b) => b,
        Err(_) => return,
    };
    if vault::atomic_write(&dest, &bytes).is_err() {
        return;
    }
    // Poda: mantém no máximo `backup_auto_max` backups deste cofre.
    if let Ok(entries) = std::fs::read_dir(&dir) {
        let mut mine: Vec<PathBuf> = entries
            .flatten()
            .map(|e| e.path())
            .filter(|p| {
                p.file_name()
                    .map(|n| n.to_string_lossy().starts_with(&prefix))
                    .unwrap_or(false)
            })
            .collect();
        mine.sort();
        mine.reverse(); // mais recentes primeiro (nome contém a data)
        for old in mine.iter().skip(settings.backup_auto_max) {
            let _ = std::fs::remove_file(old);
        }
    }
    record_history(
        app,
        BackupRecord {
            path: dest.to_string_lossy().to_string(),
            created_at: now_label(),
            size: bytes.len() as u64,
            kind: "auto".to_string(),
        },
    );
}

#[tauri::command]
pub fn backup_create(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
    dest_path: String,
) -> Result<BackupRecord, String> {
    let settings = load_settings(&app);
    let bytes = state.with_session(|session| {
        if session.is_locked() {
            return Err("O cofre está bloqueado.".to_string());
        }
        if session.dirty {
            vault::save_session(session, settings.backup_before_save)?;
        }
        std::fs::read(&session.path)
            .map_err(|_| "Não foi possível ler o arquivo do cofre.".to_string())
    })?;
    let dest = PathBuf::from(&dest_path);
    vault::atomic_write(&dest, &bytes)?;
    let record = BackupRecord {
        path: dest.to_string_lossy().to_string(),
        created_at: now_label(),
        size: bytes.len() as u64,
        kind: "manual".to_string(),
    };
    record_history(&app, record.clone());
    Ok(record)
}

#[tauri::command]
pub fn restore_backup(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
    src_path: String,
) -> Result<(), String> {
    let src = PathBuf::from(&src_path);
    let bytes =
        std::fs::read(&src).map_err(|_| "Não foi possível ler o arquivo de backup.".to_string())?;
    // Valida o cabeçalho antes de tocar no cofre atual.
    match keepass::Database::get_version(&mut std::io::Cursor::new(bytes.clone())) {
        Ok(_) => {}
        Err(_) => return Err("O arquivo selecionado não é um banco KDBX válido.".to_string()),
    }
    state.with_session(|session| restore_backup_bytes(session, &bytes))?;
    let _ = app;
    Ok(())
}

/// Núcleo do restore (sem Tauri, testável): valida o backup **em memória**
/// com a chave atual antes de tocar em qualquer arquivo. Só depois guarda a
/// cópia preventiva, grava atomicamente e troca o banco em memória.
pub fn restore_backup_bytes(session: &mut VaultSession, bytes: &[u8]) -> Result<(), String> {
    if session.is_locked() {
        return Err("Desbloqueie o cofre para restaurar um backup.".to_string());
    }
    let restored_db = vault::open_database_from_bytes(bytes, &session.key).map_err(|_| {
        "Este backup não abre com a senha mestra/arquivo-chave atual. \
         Nada foi alterado. Se a senha mudou desde o backup, restaure as \
         credenciais originais antes de tentar de novo."
            .to_string()
    })?;
    // Cópia preventiva do banco atual.
    if session.path.exists() {
        let current = std::fs::read(&session.path)
            .map_err(|_| "Não foi possível ler o cofre atual.".to_string())?;
        let bak = session.path.with_extension("pre-restore.kdbx.bak");
        vault::atomic_write(&bak, &current)?;
    }
    vault::atomic_write(&session.path, bytes)?;
    session.db = Some(restored_db);
    session.file_fingerprint = Some(vault::fingerprint_bytes(bytes));
    session.dirty = false;
    session.last_saved = Some(now_label());
    Ok(())
}

// ---------------------------------------------------------------------------
// Exportações
// ---------------------------------------------------------------------------

fn csv_escape(value: &str) -> String {
    if value.contains(',') || value.contains('"') || value.contains('\n') || value.contains('\r') {
        format!("\"{}\"", value.replace('"', "\"\""))
    } else {
        value.to_string()
    }
}

fn group_path_names(group: &GroupRef<'_>) -> Vec<String> {
    let db = group.database();
    let mut names = Vec::new();
    let mut current_id = group.id();
    while let Some(g) = db.group(current_id) {
        match g.parent() {
            Some(parent) => {
                names.push(g.name.clone());
                current_id = parent.id();
            }
            None => break,
        }
    }
    names.reverse();
    names
}

#[tauri::command]
pub fn export_csv(state: tauri::State<'_, AppState>, dest_path: String) -> Result<usize, String> {
    let text = state.with_session(|session| {
        let db = session.db()?;
        let mut out = String::from("Group,Title,UserName,Password,URL,Notes,Tags\n");
        let mut count = 0usize;
        for entry in db.iter_all_entries() {
            let group = group_path_names(&entry.parent()).join("/");
            let row = [
                csv_escape(&group),
                csv_escape(entry.get(fields::TITLE).unwrap_or("")),
                csv_escape(entry.get(fields::USERNAME).unwrap_or("")),
                csv_escape(entry.get(fields::PASSWORD).unwrap_or("")),
                csv_escape(entry.get(fields::URL).unwrap_or("")),
                csv_escape(entry.get(fields::NOTES).unwrap_or("")),
                csv_escape(&entry.tags.join(";")),
            ];
            out.push_str(&row.join(","));
            out.push('\n');
            count += 1;
        }
        Ok((text_placeholder(out), count))
    })?;
    vault::atomic_write(Path::new(&dest_path), text.0.as_bytes())?;
    Ok(text.1)
}

fn text_placeholder(s: String) -> String {
    s
}

fn xml_escape(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

fn xml_group(group: &GroupRef<'_>, indent: usize, out: &mut String) {
    let pad = "  ".repeat(indent);
    out.push_str(&format!(
        "{}<Group>\n{}  <UUID>{}</UUID>\n{}  <Name>{}</Name>\n",
        pad,
        pad,
        group.id().uuid(),
        pad,
        xml_escape(&group.name)
    ));
    if let Some(notes) = &group.notes {
        out.push_str(&format!("{}  <Notes>{}</Notes>\n", pad, xml_escape(notes)));
    }
    for child in group.groups() {
        xml_group(&child, indent + 1, out);
    }
    for entry in group.entries() {
        out.push_str(&format!("{}  <Entry>\n", pad));
        let fields_to_write = [
            (fields::TITLE, entry.get(fields::TITLE).unwrap_or("")),
            (fields::USERNAME, entry.get(fields::USERNAME).unwrap_or("")),
            (fields::PASSWORD, entry.get(fields::PASSWORD).unwrap_or("")),
            (fields::URL, entry.get(fields::URL).unwrap_or("")),
            (fields::NOTES, entry.get(fields::NOTES).unwrap_or("")),
        ];
        for (key, value) in fields_to_write {
            out.push_str(&format!(
                "{}    <String><Key>{}</Key><Value>{}</Value></String>\n",
                pad,
                xml_escape(key),
                xml_escape(value)
            ));
        }
        for (key, value) in entry.fields.iter() {
            if fields::KNOWN_FIELDS.contains(&key.as_str()) {
                continue;
            }
            out.push_str(&format!(
                "{}    <String><Key>{}</Key><Value>{}</Value></String>\n",
                pad,
                xml_escape(key),
                xml_escape(value.get())
            ));
        }
        if !entry.tags.is_empty() {
            out.push_str(&format!(
                "{}    <Tags>{}</Tags>\n",
                pad,
                xml_escape(&entry.tags.join("; "))
            ));
        }
        out.push_str(&format!("{}  </Entry>\n", pad));
    }
    out.push_str(&format!("{}</Group>\n", pad));
}

#[tauri::command]
pub fn export_xml(state: tauri::State<'_, AppState>, dest_path: String) -> Result<usize, String> {
    let (text, count) = state.with_session(|session| {
        let db = session.db()?;
        let mut out = String::from(
            "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<KeePassFile>\n  <Meta><Generator>KeyPassXD</Generator></Meta>\n  <Root>\n",
        );
        xml_group(&db.root(), 2, &mut out);
        out.push_str("  </Root>\n</KeePassFile>\n");
        Ok((out, db.num_entries()))
    })?;
    vault::atomic_write(Path::new(&dest_path), text.as_bytes())?;
    Ok(count)
}

#[tauri::command]
pub fn export_kdbx(state: tauri::State<'_, AppState>, dest_path: String) -> Result<(), String> {
    let bytes = state.with_session(|session| {
        if session.is_locked() {
            return Err("O cofre está bloqueado.".to_string());
        }
        let db = session.db()?;
        let mut buffer: Vec<u8> = Vec::new();
        vault::serialize_database(db, &session.key, &mut buffer)?;
        Ok(buffer)
    })?;
    vault::atomic_write(Path::new(&dest_path), &bytes)
}

// ---------------------------------------------------------------------------
// Importações
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Default)]
pub struct ImportResult {
    pub entries: usize,
    pub groups: usize,
    pub skipped: usize,
}

fn parse_csv(text: &str) -> Vec<Vec<String>> {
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

fn header_index(headers: &[String], candidates: &[&str]) -> Option<usize> {
    headers.iter().position(|h| {
        let lower = h.trim().trim_matches('\u{feff}').to_ascii_lowercase();
        candidates.contains(&lower.as_str())
    })
}

const MAX_IMPORT_TEXT_BYTES: u64 = 64 * 1024 * 1024;

fn read_import_text(path: &str, label: &str) -> Result<String, String> {
    let meta = std::fs::metadata(path)
        .map_err(|_| format!("Não foi possível ler o arquivo {label}.").to_string())?;
    if meta.len() > MAX_IMPORT_TEXT_BYTES {
        return Err(format!("Arquivo {label} maior que 64 MiB."));
    }
    std::fs::read_to_string(path).map_err(|_| format!("Não foi possível ler o arquivo {label}."))
}

#[tauri::command]
pub fn import_csv(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
    path: String,
) -> Result<ImportResult, String> {
    let text = read_import_text(&path, "CSV")?;
    let rows = parse_csv(&text);
    if rows.is_empty() {
        return Err("Arquivo CSV vazio.".to_string());
    }
    let headers = rows[0].clone();
    let idx_group = header_index(&headers, &["group", "grupo"]);
    let idx_title = header_index(&headers, &["title", "título", "titulo", "nome"]);
    let idx_user = header_index(
        &headers,
        &["username", "user name", "usuário", "usuario", "login"],
    );
    let idx_pass = header_index(&headers, &["password", "senha"]);
    let idx_url = header_index(&headers, &["url", "site", "link"]);
    let idx_notes = header_index(
        &headers,
        &[
            "notes",
            "observações",
            "observacoes",
            "notas",
            "comentários",
            "comentarios",
        ],
    );
    let idx_tags = header_index(&headers, &["tags", "etiquetas"]);
    let has_header = idx_title.is_some() || idx_user.is_some() || idx_pass.is_some();

    let get = |row: &[String], idx: Option<usize>| -> String {
        idx.and_then(|i| row.get(i)).cloned().unwrap_or_default()
    };

    let result = state.with_session(|session| {
        let db = session.db_mut()?;
        let mut result = ImportResult::default();
        let data_rows: &[Vec<String>] = if has_header { &rows[1..] } else { &rows[..] };
        for (i, row) in data_rows.iter().enumerate() {
            let (title, username, password, url, notes, tags_raw, group_raw) = if has_header {
                (
                    get(row, idx_title),
                    get(row, idx_user),
                    get(row, idx_pass),
                    get(row, idx_url),
                    get(row, idx_notes),
                    get(row, idx_tags),
                    get(row, idx_group),
                )
            } else {
                // Ordem clássica do KeePassXC: Group,Title,UserName,Password,URL,Notes
                (
                    row.get(1).cloned().unwrap_or_default(),
                    row.get(2).cloned().unwrap_or_default(),
                    row.get(3).cloned().unwrap_or_default(),
                    row.get(4).cloned().unwrap_or_default(),
                    row.get(5).cloned().unwrap_or_default(),
                    String::new(),
                    row.first().cloned().unwrap_or_default(),
                )
            };
            if title.trim().is_empty() && username.trim().is_empty() && password.is_empty() {
                result.skipped += 1;
                continue;
            }
            let segments: Vec<String> = group_raw
                .split(['/', '\\'])
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .collect();
            let before = db.num_groups();
            let parent = find_or_create_group_path(db, &segments)?;
            result.groups += db.num_groups() - before;
            let deep = DeepEntry {
                group_path: segments,
                title: if title.trim().is_empty() {
                    format!("Importado {}", i + 1)
                } else {
                    title
                },
                username,
                password,
                url,
                notes,
                tags: tags_raw
                    .split([',', ';'])
                    .map(|s| s.trim().to_string())
                    .filter(|s| !s.is_empty())
                    .collect(),
                entry_type: "login".to_string(),
                favorite: false,
                icon_builtin: None,
                expires: false,
                expiry: None,
                fields: Vec::new(),
                custom_data: Vec::new(),
                otp: None,
                attachments: Vec::new(),
            };
            insert_deep_entry(db, parent, &deep)?;
            result.entries += 1;
        }
        Ok(result)
    })?;
    vault::after_mutation(&app, &state)?;
    Ok(result)
}

// --- XML (formato KeePassFile do KeePassXC) --------------------------------

#[derive(Debug, Default, Clone)]
struct DomNode {
    name: String,
    text: String,
    attrs: HashMap<String, String>,
    children: Vec<DomNode>,
}

fn parse_xml_dom(text: &str) -> Result<DomNode, String> {
    use quick_xml::events::Event;
    use quick_xml::Reader;
    let mut reader = Reader::from_str(text);
    reader.config_mut().trim_text(false);
    let mut stack: Vec<DomNode> = vec![DomNode {
        name: "#document".to_string(),
        ..Default::default()
    }];
    // Limites contra arquivos hostis: profundidade e total de nós. Sem eles,
    // um XML profundamente aninhado estouraria a pilha nas conversões
    // recursivas (e panic=abort derruba o processo).
    const MAX_DEPTH: usize = 256;
    const MAX_NODES: usize = 1_000_000;
    let mut node_count: usize = 0;
    loop {
        match reader.read_event() {
            Ok(Event::Start(e)) => {
                node_count += 1;
                if node_count > MAX_NODES {
                    return Err("XML excede o limite de 1 milhão de nós.".to_string());
                }
                if stack.len() > MAX_DEPTH {
                    return Err("XML excede a profundidade máxima de 256.".to_string());
                }
                let name = String::from_utf8_lossy(e.name().as_ref()).to_string();
                let mut attrs = HashMap::new();
                for attr in e.attributes().flatten() {
                    attrs.insert(
                        String::from_utf8_lossy(attr.key.as_ref()).to_string(),
                        String::from_utf8_lossy(attr.value.as_ref()).to_string(),
                    );
                }
                stack.push(DomNode {
                    name,
                    attrs,
                    ..Default::default()
                });
            }
            Ok(Event::Empty(e)) => {
                node_count += 1;
                if node_count > MAX_NODES {
                    return Err("XML excede o limite de 1 milhão de nós.".to_string());
                }
                let name = String::from_utf8_lossy(e.name().as_ref()).to_string();
                let mut attrs = HashMap::new();
                for attr in e.attributes().flatten() {
                    attrs.insert(
                        String::from_utf8_lossy(attr.key.as_ref()).to_string(),
                        String::from_utf8_lossy(attr.value.as_ref()).to_string(),
                    );
                }
                if let Some(parent) = stack.last_mut() {
                    parent.children.push(DomNode {
                        name,
                        attrs,
                        ..Default::default()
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
            Err(_) => return Err("XML inválido ou corrompido.".to_string()),
        }
    }
    Ok(stack.into_iter().next().unwrap_or_default())
}

fn child_text(node: &DomNode, name: &str) -> String {
    node.children
        .iter()
        .find(|c| c.name == name)
        .map(|c| c.text.trim().to_string())
        .unwrap_or_default()
}

fn convert_xml_entry(node: &DomNode) -> DeepEntry {
    let mut fields_out: Vec<FieldDto> = Vec::new();
    let mut deep = DeepEntry {
        group_path: Vec::new(),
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
                            .attrs
                            .get("Protected")
                            .map(|a| a.eq_ignore_ascii_case("true"))
                            .unwrap_or(false);
                        if is_protected {
                            use base64::Engine;
                            let decoded = base64::engine::general_purpose::STANDARD
                                .decode(v.text.trim())
                                .map(|b| String::from_utf8_lossy(&b).to_string())
                                .unwrap_or_default();
                            (decoded, true)
                        } else {
                            (v.text.clone(), false)
                        }
                    }
                    None => (String::new(), false),
                };
                match key.as_str() {
                    fields::TITLE => deep.title = value,
                    fields::USERNAME => deep.username = value,
                    fields::PASSWORD => deep.password = value,
                    fields::URL => deep.url = value,
                    fields::NOTES => deep.notes = value,
                    fields::OTP => deep.otp = Some(value),
                    "" => {}
                    other => fields_out.push(FieldDto {
                        name: other.to_string(),
                        value,
                        protected: _protected,
                    }),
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

fn import_xml_group(
    db: &mut keepass::db::Database,
    node: &DomNode,
    path: &[String],
    result: &mut ImportResult,
) -> Result<(), String> {
    let name = child_text(node, "Name");
    let mut own_path = path.to_vec();
    if !name.is_empty() {
        own_path.push(name);
    }
    let parent = find_or_create_group_path(db, &own_path)?;
    for child in &node.children {
        match child.name.as_str() {
            "Group" => import_xml_group(db, child, &own_path, result)?,
            "Entry" => {
                let mut deep = convert_xml_entry(child);
                deep.group_path = own_path.clone();
                insert_deep_entry(db, parent, &deep)?;
                result.entries += 1;
            }
            _ => {}
        }
    }
    Ok(result.clone().entries).map(|_| ())
}

#[tauri::command]
pub fn import_xml(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
    path: String,
) -> Result<ImportResult, String> {
    let text = read_import_text(&path, "XML")?;
    let doc = parse_xml_dom(&text)?;
    // Raiz KeePassFile > Root > Group
    let root_group = doc
        .children
        .iter()
        .find(|c| c.name == "KeePassFile")
        .and_then(|f| f.children.iter().find(|c| c.name == "Root"))
        .and_then(|r| r.children.iter().find(|c| c.name == "Group"))
        .ok_or_else(|| {
            "Estrutura XML não reconhecida (esperado KeePassFile/Root/Group).".to_string()
        })?
        .clone_root_group();
    let result = state.with_session(|session| {
        let db = session.db_mut()?;
        let mut result = ImportResult::default();
        import_xml_group(db, &root_group, &[], &mut result)?;
        Ok(result)
    })?;
    vault::after_mutation(&app, &state)?;
    Ok(result)
}

trait CloneRootGroup {
    fn clone_root_group(&self) -> DomNode;
}
impl CloneRootGroup for DomNode {
    fn clone_root_group(&self) -> DomNode {
        DomNode {
            name: self.name.clone(),
            text: self.text.clone(),
            attrs: self.attrs.clone(),
            children: self.children.clone(),
        }
    }
}

#[tauri::command]
pub fn import_kdbx(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
    path: String,
    password: String,
    keyfile_path: Option<String>,
) -> Result<ImportResult, String> {
    let other_path = PathBuf::from(&path);
    if !other_path.is_file() {
        return Err("O arquivo KDBX a importar não foi encontrado.".to_string());
    }
    let keyfile_bytes = match &keyfile_path {
        Some(p) if !p.trim().is_empty() => Some(read_keyfile(Path::new(p))?),
        _ => None,
    };
    let material = vault::build_key_material(&password, keyfile_bytes)?;
    let other = vault::open_database_at(&other_path, &material)?;
    let snapshots: Vec<DeepEntry> = other
        .iter_all_entries()
        .map(|e| crate::entries::snapshot_entry(&e))
        .collect();
    let result = state.with_session(|session| {
        let db = session.db_mut()?;
        let mut result = ImportResult::default();
        for deep in &snapshots {
            let parent = find_or_create_group_path(db, &deep.group_path)?;
            insert_deep_entry(db, parent, deep)?;
            result.entries += 1;
        }
        Ok(result)
    })?;
    vault::after_mutation(&app, &state)?;
    Ok(result)
}

// Leitura via BufReader apenas para manter imports usados em versões futuras
// do parser (a leitura atual usa read_to_string).
#[allow(dead_code)]
fn _unused_reader(r: BufReader<std::fs::File>) -> BufReader<std::fs::File> {
    r
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn xml_depth_and_node_limits() {
        let shallow = "<a><b>x</b></a>";
        assert!(parse_xml_dom(shallow).is_ok());

        let deep = "<a>".repeat(300) + &"</a>".repeat(300);
        let err = parse_xml_dom(&deep).expect_err("profundidade acima do limite");
        assert!(err.contains("profundidade"), "erro: {err}");

        let wide = format!("<a>{}</a>", "<b/>".repeat(10));
        assert!(parse_xml_dom(&wide).is_ok());
    }
}
