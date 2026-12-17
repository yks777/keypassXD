//! Entradas e grupos: CRUD completo, histórico, anexos, favoritos, pesquisa.
//!
//! Toda mutação passa por `vault::after_mutation`, que marca o cofre como
//! sujo e salva atomicamente quando o autosave está ligado.

use std::collections::HashSet;
use std::path::Path;

use base64::{engine::general_purpose::STANDARD as BASE64, Engine};
use keepass::db::{
    fields, CustomDataItem, CustomDataValue, Database, EntryId, EntryMut, EntryRef, GroupId,
    GroupRef, Times, Value,
};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::dto::*;
use crate::state::AppState;
use crate::vault;

pub fn parse_entry_id(s: &str) -> Result<EntryId, String> {
    Uuid::parse_str(s)
        .map(EntryId::from_uuid)
        .map_err(|_| "Identificador de entrada inválido.".to_string())
}

pub fn parse_group_id(s: &str) -> Result<GroupId, String> {
    Uuid::parse_str(s)
        .map(GroupId::from_uuid)
        .map_err(|_| "Identificador de grupo inválido.".to_string())
}

// ---------------------------------------------------------------------------
// Snapshot profundo (para duplicar e importar sem manter referências vivas)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeepEntry {
    pub group_path: Vec<String>,
    pub title: String,
    pub username: String,
    pub password: String,
    pub url: String,
    pub notes: String,
    pub tags: Vec<String>,
    pub entry_type: String,
    pub favorite: bool,
    pub icon_builtin: Option<usize>,
    pub expires: bool,
    pub expiry: Option<chrono::NaiveDateTime>,
    pub fields: Vec<FieldDto>,
    pub custom_data: Vec<FieldDto>,
    pub otp: Option<String>,
    pub attachments: Vec<(String, Vec<u8>, bool)>,
}

pub fn snapshot_entry(entry: &EntryRef<'_>) -> DeepEntry {
    let d = detail_of(entry);
    // Segredos crypto ficam fora do detalhe, mas o snapshot interno (duplicar,
    // restaurar histórico, importar) precisa deles — senão duplicar uma
    // carteira perderia a frase silenciosamente.
    let mut fields = d.fields.clone();
    for name in [CRYPTO_RECOVERY_PHRASE_KEY, CRYPTO_PASSPHRASE_KEY] {
        if let Some(v) = entry.get(name) {
            if !v.is_empty() {
                fields.push(FieldDto {
                    name: name.to_string(),
                    value: v.to_string(),
                    protected: true,
                });
            }
        }
    }
    let path = crate::dto::group_path_of(entry);
    DeepEntry {
        group_path: if path.is_empty() {
            Vec::new()
        } else {
            path.split(" / ").map(|s| s.to_string()).collect()
        },
        title: d.title,
        username: d.username,
        password: entry.get(fields::PASSWORD).unwrap_or("").to_string(),
        url: d.url,
        notes: d.notes,
        tags: d.tags,
        entry_type: d.entry_type,
        favorite: d.favorite,
        icon_builtin: d.icon_builtin,
        expires: d.times.expires,
        expiry: d.times.expiry.as_deref().and_then(parse_time),
        fields,
        custom_data: d.custom_data,
        otp: entry.get_raw_otp_value().map(|s| s.to_string()),
        attachments: entry
            .attachments_named()
            .map(|(name, att)| {
                (
                    name.to_string(),
                    att.data.get().clone(),
                    att.data.is_protected(),
                )
            })
            .collect(),
    }
}

pub struct ApplyData {
    pub title: String,
    pub username: String,
    pub password: String,
    pub url: String,
    pub notes: String,
    pub tags: Vec<String>,
    pub entry_type: String,
    pub favorite: bool,
    pub icon_builtin: Option<usize>,
    pub expires: bool,
    pub expiry: Option<chrono::NaiveDateTime>,
    pub otp: Option<String>,
    pub fields: Vec<FieldDto>,
    pub custom_data: Vec<FieldDto>,
    /// `Some` = seção crypto substitui os campos crypto; `None` = preserva os
    /// campos crypto existentes intocados (edição genérica).
    pub crypto: Option<crate::crypto::NormalizedCrypto>,
}

fn set_or_remove_field(entry: &mut EntryMut<'_>, key: &str, value: &str, protected: bool) {
    if value.is_empty() {
        entry.fields.remove(key);
    } else if protected {
        entry.set_protected(key, value.to_string());
    } else {
        entry.set_unprotected(key, value.to_string());
    }
}

fn apply_to_entry(entry: &mut EntryMut<'_>, data: &ApplyData) {
    entry.set_unprotected(fields::TITLE, data.title.clone());
    entry.set_unprotected(fields::USERNAME, data.username.clone());
    entry.set_unprotected(fields::URL, data.url.clone());
    entry.set_unprotected(fields::NOTES, data.notes.clone());
    if data.password.is_empty() {
        entry.fields.remove(fields::PASSWORD);
    } else {
        entry.set_protected(fields::PASSWORD, data.password.clone());
    }
    entry.tags = data.tags.clone();

    match data.otp.as_deref() {
        Some(otp) if !otp.trim().is_empty() => {
            entry.set_protected(fields::OTP, otp.trim().to_string());
        }
        _ => {
            entry.fields.remove(fields::OTP);
        }
    }

    // Campos extras: remove os que não vieram na lista e aplica os novos.
    // Campos crypto são reservados: o loop genérico nunca os remove nem edita;
    // quem os trata é o bloco dedicado abaixo (data.crypto).
    let wanted: HashSet<String> = data.fields.iter().map(|f| f.name.clone()).collect();
    let existing: Vec<String> = entry
        .fields
        .keys()
        .filter(|k| {
            !fields::KNOWN_FIELDS.contains(&k.as_str()) && *k != fields::OTP && !is_crypto_field(k)
        })
        .cloned()
        .collect();
    for key in existing {
        if !wanted.contains(&key) {
            entry.fields.remove(&key);
        }
    }
    for f in &data.fields {
        if f.name.trim().is_empty()
            || fields::KNOWN_FIELDS.contains(&f.name.as_str())
            || f.name == fields::OTP
            || is_crypto_field(&f.name)
            || is_ssh_field(&f.name)
        {
            continue;
        }
        if f.protected {
            entry.set_protected(f.name.clone(), f.value.clone());
        } else {
            entry.set_unprotected(f.name.clone(), f.value.clone());
        }
    }

    // Campos crypto dedicados: segredos protegidos, públicos não protegidos;
    // vazio remove. Com crypto=None nada aqui é tocado (preserva o existente).
    if let Some(c) = &data.crypto {
        set_or_remove_field(entry, CRYPTO_RECOVERY_PHRASE_KEY, &c.recovery_phrase, true);
        set_or_remove_field(entry, CRYPTO_PASSPHRASE_KEY, &c.wallet_passphrase, true);
        set_or_remove_field(entry, CRYPTO_NETWORK_KEY, &c.network, false);
        set_or_remove_field(entry, CRYPTO_WALLET_SOFTWARE_KEY, &c.wallet_software, false);
        set_or_remove_field(entry, CRYPTO_PUBLIC_ADDRESS_KEY, &c.public_address, false);
        set_or_remove_field(
            entry,
            CRYPTO_EXTENDED_PUBLIC_KEY,
            &c.extended_public_key,
            false,
        );
        set_or_remove_field(entry, CRYPTO_DERIVATION_PATH_KEY, &c.derivation_path, false);
    }

    // Dados customizados próprios (favorito/tipo) + dados preservados da origem.
    let now = Times::now();
    let set_cd = |entry: &mut EntryMut<'_>, key: &str, value: &str| {
        entry.custom_data.insert(
            key.to_string(),
            CustomDataItem {
                value: Some(CustomDataValue::String(value.to_string())),
                last_modification_time: Some(now),
            },
        );
    };
    if data.favorite {
        set_cd(entry, FAVORITE_KEY, "1");
    } else {
        entry.custom_data.remove(FAVORITE_KEY);
    }
    if data.entry_type.is_empty() || data.entry_type == "login" {
        entry.custom_data.remove(ENTRY_TYPE_KEY);
    } else {
        set_cd(entry, ENTRY_TYPE_KEY, &data.entry_type);
    }
    let wanted_cd: HashSet<String> = data.custom_data.iter().map(|f| f.name.clone()).collect();
    let existing_cd: Vec<String> = entry
        .custom_data
        .keys()
        .filter(|k| *k != FAVORITE_KEY && *k != ENTRY_TYPE_KEY && !is_ssh_custom_data_key(k))
        .cloned()
        .collect();
    for key in existing_cd {
        if !wanted_cd.contains(&key) {
            entry.custom_data.remove(&key);
        }
    }
    for f in &data.custom_data {
        if f.name.trim().is_empty()
            || f.name == FAVORITE_KEY
            || f.name == ENTRY_TYPE_KEY
            || is_ssh_custom_data_key(&f.name)
        {
            continue;
        }
        set_cd(entry, &f.name, &f.value);
    }

    match data.icon_builtin {
        Some(n) => entry.set_icon_builtin(n),
        None => entry.set_icon_none(),
    }

    entry.times.expires = Some(data.expires);
    if data.expires {
        entry.times.expiry = data.expiry.unwrap_or_else(Times::now);
    }
}

fn deep_to_apply(deep: &DeepEntry) -> ApplyData {
    // Snapshots (duplicar/importar/restaurar) trazem os campos crypto em
    // `fields`; extrai-los para o bloco dedicado preserva os segredos sem
    // passar pela validação de salvamento (origem já gravou assim).
    let get_field = |name: &str| {
        deep.fields
            .iter()
            .find(|f| f.name == name)
            .map(|f| f.value.clone())
            .unwrap_or_default()
    };
    let has_crypto_field = deep.fields.iter().any(|f| is_crypto_field(&f.name));
    let crypto = if deep.entry_type == "crypto" || has_crypto_field {
        Some(crate::crypto::NormalizedCrypto {
            recovery_phrase: get_field(CRYPTO_RECOVERY_PHRASE_KEY),
            wallet_passphrase: get_field(CRYPTO_PASSPHRASE_KEY),
            network: get_field(CRYPTO_NETWORK_KEY),
            wallet_software: get_field(CRYPTO_WALLET_SOFTWARE_KEY),
            public_address: get_field(CRYPTO_PUBLIC_ADDRESS_KEY),
            extended_public_key: get_field(CRYPTO_EXTENDED_PUBLIC_KEY),
            derivation_path: get_field(CRYPTO_DERIVATION_PATH_KEY),
        })
    } else {
        None
    };
    ApplyData {
        title: deep.title.clone(),
        username: deep.username.clone(),
        password: deep.password.clone(),
        url: deep.url.clone(),
        notes: deep.notes.clone(),
        tags: deep.tags.clone(),
        entry_type: deep.entry_type.clone(),
        favorite: deep.favorite,
        icon_builtin: deep.icon_builtin,
        expires: deep.expires,
        expiry: deep.expiry,
        otp: deep.otp.clone(),
        fields: deep.fields.clone(),
        custom_data: deep.custom_data.clone(),
        crypto,
    }
}

fn input_to_apply(input: &EntryInput) -> Result<ApplyData, String> {
    let crypto = match &input.crypto {
        Some(c) => Some(crate::crypto::validate_for_save(c)?),
        None => None,
    };
    Ok(ApplyData {
        title: input.title.clone(),
        username: input.username.clone(),
        password: input.password.clone(),
        url: input.url.clone(),
        notes: input.notes.clone(),
        tags: parse_tags(&input.tags),
        entry_type: input.entry_type.clone(),
        favorite: input.favorite,
        icon_builtin: input.icon_builtin,
        expires: input.expires,
        expiry: input.expiry.as_deref().and_then(parse_time),
        otp: if input.otp.trim().is_empty() {
            None
        } else {
            Some(input.otp.clone())
        },
        fields: input
            .fields
            .iter()
            .map(|f| FieldDto {
                name: f.name.clone(),
                value: f.value.clone(),
                protected: f.protected,
            })
            .collect(),
        custom_data: input
            .custom_data
            .iter()
            .map(|f| FieldDto {
                name: f.name.clone(),
                value: f.value.clone(),
                protected: f.protected,
            })
            .collect(),
        crypto,
    })
}

/// Insere um snapshot como nova entrada (com anexos) no grupo informado.
pub fn insert_deep_entry(
    db: &mut Database,
    parent: GroupId,
    deep: &DeepEntry,
) -> Result<EntryId, String> {
    let apply = deep_to_apply(deep);
    let entry_id = {
        let mut group = db
            .group_mut(parent)
            .ok_or_else(|| "Grupo de destino não encontrado.".to_string())?;
        let mut entry = group.add_entry();
        apply_to_entry(&mut entry, &apply);
        for (name, bytes, protected) in &deep.attachments {
            if *protected {
                entry.add_attachment(name.clone(), Value::protected(bytes.clone()));
            } else {
                entry.add_attachment(name.clone(), Value::unprotected(bytes.clone()));
            }
        }
        entry.id()
    };
    Ok(entry_id)
}

/// Localiza (ou cria) o grupo indicado pelo caminho de nomes a partir da raiz.
pub fn find_or_create_group_path(db: &mut Database, path: &[String]) -> Result<GroupId, String> {
    let mut current_id = db.root().id();
    for name in path {
        let existing = {
            let root_ref = db.root();
            // Busca no subtree atual pelo nome (nível direto).
            let current_ref = root_ref.group(current_id);
            match current_ref {
                Some(g) => g.group_by_name(name).map(|s| s.id()),
                None => None,
            }
        };
        current_id = match existing {
            Some(id) => id,
            None => {
                let mut parent = db
                    .group_mut(current_id)
                    .ok_or_else(|| "Grupo pai não encontrado.".to_string())?;
                let mut g = parent.add_group();
                g.name = name.clone();
                g.id()
            }
        };
    }
    Ok(current_id)
}

// ---------------------------------------------------------------------------
// Comandos de entradas
// ---------------------------------------------------------------------------

#[tauri::command]
pub fn entries_tree(state: tauri::State<'_, AppState>) -> Result<GroupNode, String> {
    state.with_session(|session| {
        let db = session.db()?;
        Ok(group_node(&db.root(), true))
    })
}

#[tauri::command]
pub fn entry_detail(
    state: tauri::State<'_, AppState>,
    entry_id: String,
) -> Result<EntryDetail, String> {
    let id = parse_entry_id(&entry_id)?;
    state.with_session(|session| {
        let db = session.db()?;
        let entry = db
            .entry(id)
            .ok_or_else(|| "Entrada não encontrada.".to_string())?;
        Ok(detail_of(&entry))
    })
}

#[tauri::command]
pub fn entry_password(
    state: tauri::State<'_, AppState>,
    entry_id: String,
) -> Result<String, String> {
    let id = parse_entry_id(&entry_id)?;
    state.with_session(|session| {
        let db = session.db()?;
        let entry = db
            .entry(id)
            .ok_or_else(|| "Entrada não encontrada.".to_string())?;
        Ok(entry.get(fields::PASSWORD).unwrap_or("").to_string())
    })
}

#[tauri::command]
pub fn entry_create(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
    input: EntryInput,
) -> Result<EntryDetail, String> {
    let group_id = parse_group_id(&input.group_id)?;
    let apply = input_to_apply(&input)?;
    let detail = state.with_session(|session| {
        let db = session.db_mut()?;
        let mut group = db
            .group_mut(group_id)
            .ok_or_else(|| "Grupo não encontrado.".to_string())?;
        let mut entry = group.add_entry();
        apply_to_entry(&mut entry, &apply);
        let id = entry.id();
        let created = db
            .entry(id)
            .ok_or_else(|| "Entrada não encontrada.".to_string())?;
        Ok(detail_of(&created))
    })?;
    vault::after_mutation(&app, &state)?;
    Ok(detail)
}

#[tauri::command]
pub fn entry_update(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
    entry_id: String,
    input: EntryInput,
) -> Result<EntryDetail, String> {
    let id = parse_entry_id(&entry_id)?;
    let group_id = parse_group_id(&input.group_id)?;
    let apply = input_to_apply(&input)?;
    let detail = state.with_session(|session| {
        let db = session.db_mut()?;
        let current_parent = db
            .entry(id)
            .ok_or_else(|| "Entrada não encontrada.".to_string())?
            .parent()
            .id();
        {
            let mut entry = db
                .entry_mut(id)
                .ok_or_else(|| "Entrada não encontrada.".to_string())?;
            entry.track_changes().edit(|tracked| {
                let mut m = tracked.as_mut();
                apply_to_entry(&mut m, &apply);
                m.times.last_modification = Some(Times::now());
            });
        }
        if current_parent != group_id {
            db.entry_mut(id)
                .ok_or_else(|| "Entrada não encontrada.".to_string())?
                .move_to(group_id)
                .map_err(|_| "Grupo de destino não encontrado.".to_string())?;
        }
        let updated = db
            .entry(id)
            .ok_or_else(|| "Entrada não encontrada.".to_string())?;
        Ok(detail_of(&updated))
    })?;
    vault::after_mutation(&app, &state)?;
    Ok(detail)
}

#[tauri::command]
pub fn entry_delete(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
    entry_id: String,
) -> Result<(), String> {
    let id = parse_entry_id(&entry_id)?;
    state.with_session(|session| {
        let db = session.db_mut()?;
        let recycle_id = db.recycle_bin().map(|g| g.id());
        let entry = db
            .entry(id)
            .ok_or_else(|| "Entrada não encontrada.".to_string())?;
        let parent = entry.parent().id();
        match recycle_id {
            Some(rid) if rid != parent => {
                db.entry_mut(id)
                    .ok_or_else(|| "Entrada não encontrada.".to_string())?
                    .move_to(rid)
                    .map_err(|_| "Não foi possível mover para a lixeira.".to_string())?;
            }
            _ => {
                db.entry_mut(id)
                    .ok_or_else(|| "Entrada não encontrada.".to_string())?
                    .remove();
            }
        }
        Ok(())
    })?;
    vault::after_mutation(&app, &state)
}

#[tauri::command]
pub fn entry_duplicate(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
    entry_id: String,
) -> Result<String, String> {
    let id = parse_entry_id(&entry_id)?;
    let new_id = state.with_session(|session| {
        let db = session.db_mut()?;
        let (deep, parent) = {
            let entry = db
                .entry(id)
                .ok_or_else(|| "Entrada não encontrada.".to_string())?;
            (snapshot_entry(&entry), entry.parent().id())
        };
        insert_deep_entry(db, parent, &deep)
    })?;
    vault::after_mutation(&app, &state)?;
    Ok(new_id.uuid().to_string())
}

#[tauri::command]
pub fn entry_move(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
    entry_id: String,
    group_id: String,
) -> Result<(), String> {
    let id = parse_entry_id(&entry_id)?;
    let gid = parse_group_id(&group_id)?;
    state.with_session(|session| {
        let db = session.db_mut()?;
        db.entry_mut(id)
            .ok_or_else(|| "Entrada não encontrada.".to_string())?
            .move_to(gid)
            .map_err(|_| "Grupo de destino não encontrado.".to_string())?;
        Ok(())
    })?;
    vault::after_mutation(&app, &state)
}

#[tauri::command]
pub fn entry_set_favorite(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
    entry_id: String,
    favorite: bool,
) -> Result<(), String> {
    let id = parse_entry_id(&entry_id)?;
    state.with_session(|session| {
        let db = session.db_mut()?;
        let mut entry = db
            .entry_mut(id)
            .ok_or_else(|| "Entrada não encontrada.".to_string())?;
        let now = Times::now();
        if favorite {
            entry.custom_data.insert(
                FAVORITE_KEY.to_string(),
                CustomDataItem {
                    value: Some(CustomDataValue::String("1".to_string())),
                    last_modification_time: Some(now),
                },
            );
        } else {
            entry.custom_data.remove(FAVORITE_KEY);
        }
        Ok(())
    })?;
    vault::after_mutation(&app, &state)
}

#[tauri::command]
pub fn entry_set_category(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
    entry_id: String,
    category: String,
) -> Result<(), String> {
    let id = parse_entry_id(&entry_id)?;
    let category = category.trim();
    state.with_session(|session| {
        let db = session.db_mut()?;
        let mut entry = db
            .entry_mut(id)
            .ok_or_else(|| "Entrada não encontrada.".to_string())?;
        if category.is_empty() {
            entry.custom_data.remove(CATEGORY_KEY);
        } else {
            entry.custom_data.insert(
                CATEGORY_KEY.to_string(),
                CustomDataItem {
                    value: Some(CustomDataValue::String(category.to_string())),
                    last_modification_time: Some(Times::now()),
                },
            );
        }
        entry.fields.remove(CATEGORY_KEY);
        Ok(())
    })?;
    vault::after_mutation(&app, &state)
}

// ---------------------------------------------------------------------------
// Histórico
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize)]
pub struct HistoryItem {
    pub index: usize,
    pub title: String,
    pub username: String,
    pub modified: Option<String>,
}

#[tauri::command]
pub fn entry_history(
    state: tauri::State<'_, AppState>,
    entry_id: String,
) -> Result<Vec<HistoryItem>, String> {
    let id = parse_entry_id(&entry_id)?;
    state.with_session(|session| {
        let db = session.db()?;
        let entry = db
            .entry(id)
            .ok_or_else(|| "Entrada não encontrada.".to_string())?;
        let count = entry.history.as_ref().map_or(0, |h| h.get_entries().len());
        let mut items = Vec::new();
        for i in 0..count {
            if let Some(hist) = entry.historical(i) {
                items.push(HistoryItem {
                    index: i,
                    title: hist.get(fields::TITLE).unwrap_or("").to_string(),
                    username: hist.get(fields::USERNAME).unwrap_or("").to_string(),
                    modified: fmt_time(hist.times.last_modification.or(hist.times.creation)),
                });
            }
        }
        Ok(items)
    })
}

#[tauri::command]
pub fn entry_history_detail(
    state: tauri::State<'_, AppState>,
    entry_id: String,
    index: usize,
) -> Result<EntryDetail, String> {
    let id = parse_entry_id(&entry_id)?;
    state.with_session(|session| {
        let db = session.db()?;
        let entry = db
            .entry(id)
            .ok_or_else(|| "Entrada não encontrada.".to_string())?;
        let hist = entry
            .historical(index)
            .ok_or_else(|| "Versão não encontrada no histórico.".to_string())?;
        Ok(detail_of(&hist))
    })
}

#[tauri::command]
pub fn entry_restore_history(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
    entry_id: String,
    index: usize,
) -> Result<EntryDetail, String> {
    let id = parse_entry_id(&entry_id)?;
    let detail = state.with_session(|session| {
        let db = session.db_mut()?;
        let deep = {
            let entry = db
                .entry(id)
                .ok_or_else(|| "Entrada não encontrada.".to_string())?;
            let hist = entry
                .historical(index)
                .ok_or_else(|| "Versão não encontrada no histórico.".to_string())?;
            snapshot_entry(&hist)
        };
        let apply = deep_to_apply(&deep);
        let mut entry = db
            .entry_mut(id)
            .ok_or_else(|| "Entrada não encontrada.".to_string())?;
        entry.track_changes().edit(|tracked| {
            let mut m = tracked.as_mut();
            // Anexos da versão restaurada.
            let wanted: HashSet<String> =
                deep.attachments.iter().map(|(n, _, _)| n.clone()).collect();
            let current: Vec<String> = m
                .as_ref()
                .attachments_named()
                .map(|(n, _)| n.to_string())
                .collect();
            for name in current {
                if !wanted.contains(&name) {
                    m.remove_attachment_by_name(&name);
                }
            }
            apply_to_entry(&mut m, &apply);
            m.times.last_modification = Some(Times::now());
        });
        let mut entry2 = db
            .entry_mut(id)
            .ok_or_else(|| "Entrada não encontrada.".to_string())?;
        for (name, bytes, protected) in &deep.attachments {
            let exists = entry2.as_ref().attachment_by_name(name).is_some();
            if !exists {
                if *protected {
                    entry2.add_attachment(name.clone(), Value::protected(bytes.clone()));
                } else {
                    entry2.add_attachment(name.clone(), Value::unprotected(bytes.clone()));
                }
            }
        }
        let updated = db
            .entry(id)
            .ok_or_else(|| "Entrada não encontrada.".to_string())?;
        Ok(detail_of(&updated))
    })?;
    vault::after_mutation(&app, &state)?;
    Ok(detail)
}

#[tauri::command]
pub fn entry_delete_history(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
    entry_id: String,
    index: usize,
) -> Result<(), String> {
    let id = parse_entry_id(&entry_id)?;
    state.with_session(|session| {
        let db = session.db_mut()?;
        // Coleta clones das versões que permanecem (a API pública de History
        // permite reconstruir a lista via `add_entry`).
        let keep: Vec<keepass::db::Entry> = {
            let entry = db
                .entry(id)
                .ok_or_else(|| "Entrada não encontrada.".to_string())?;
            let count = entry.history.as_ref().map_or(0, |h| h.get_entries().len());
            let mut v = Vec::new();
            for i in 0..count {
                if i == index {
                    continue;
                }
                if let Some(hist) = entry.historical(i) {
                    v.push((*hist).clone());
                }
            }
            v
        };
        let mut new_history = keepass::db::History::default();
        // add_entry insere no início; adiciona em ordem inversa para preservar.
        for e in keep.into_iter().rev() {
            new_history.add_entry(e);
        }
        let mut entry = db
            .entry_mut(id)
            .ok_or_else(|| "Entrada não encontrada.".to_string())?;
        entry.history = Some(new_history);
        Ok(())
    })?;
    vault::after_mutation(&app, &state)
}

// ---------------------------------------------------------------------------
// Anexos
// ---------------------------------------------------------------------------

#[tauri::command]
pub fn attachment_add(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
    entry_id: String,
    file_path: String,
) -> Result<Vec<AttachmentDto>, String> {
    let id = parse_entry_id(&entry_id)?;
    let path = Path::new(&file_path);
    const MAX_ATTACHMENT_BYTES: u64 = 256 * 1024 * 1024;
    if std::fs::metadata(path)
        .map(|m| m.len() > MAX_ATTACHMENT_BYTES)
        .unwrap_or(false)
    {
        return Err("Anexo maior que 256 MiB.".to_string());
    }
    let bytes = std::fs::read(path)
        .map_err(|_| "Não foi possível ler o arquivo selecionado.".to_string())?;
    if bytes.len() as u64 > MAX_ATTACHMENT_BYTES {
        return Err("Anexo maior que 256 MiB.".to_string());
    }
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| "anexo".to_string());
    let list = state.with_session(|session| {
        let db = session.db_mut()?;
        let mut entry = db
            .entry_mut(id)
            .ok_or_else(|| "Entrada não encontrada.".to_string())?;
        entry.remove_attachment_by_name(&name);
        entry.add_attachment(name, Value::unprotected(bytes));
        let updated = db
            .entry(id)
            .ok_or_else(|| "Entrada não encontrada.".to_string())?;
        Ok(detail_of(&updated).attachments)
    })?;
    vault::after_mutation(&app, &state)?;
    Ok(list)
}

#[tauri::command]
pub fn attachment_remove(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
    entry_id: String,
    name: String,
) -> Result<Vec<AttachmentDto>, String> {
    let id = parse_entry_id(&entry_id)?;
    let list = state.with_session(|session| {
        let db = session.db_mut()?;
        let mut entry = db
            .entry_mut(id)
            .ok_or_else(|| "Entrada não encontrada.".to_string())?;
        entry.remove_attachment_by_name(&name);
        let updated = db
            .entry(id)
            .ok_or_else(|| "Entrada não encontrada.".to_string())?;
        Ok(detail_of(&updated).attachments)
    })?;
    vault::after_mutation(&app, &state)?;
    Ok(list)
}

#[tauri::command]
pub fn attachment_save_to(
    state: tauri::State<'_, AppState>,
    entry_id: String,
    name: String,
    dest_path: String,
) -> Result<(), String> {
    let id = parse_entry_id(&entry_id)?;
    let bytes = state.with_session(|session| {
        let db = session.db()?;
        let entry = db
            .entry(id)
            .ok_or_else(|| "Entrada não encontrada.".to_string())?;
        let att = entry
            .attachment_by_name(&name)
            .ok_or_else(|| "Anexo não encontrado.".to_string())?;
        Ok(att.data.get().clone())
    })?;
    // Protege contra path traversal: rejeita caminhos com ".." ou componentes perigosos.
    validate_dest_path(&dest_path)?;
    vault::atomic_write(Path::new(&dest_path), &bytes)
}

/// Valida que o caminho de destino não contenha tentativa de path traversal.
fn validate_dest_path(path: &str) -> Result<(), String> {
    let p = Path::new(path);
    for component in p.components() {
        match component {
            std::path::Component::ParentDir => {
                return Err("Caminho de destino não permitido (path traversal).".to_string());
            }
            std::path::Component::CurDir => {}
            _ => {}
        }
    }
    // Nome do arquivo não pode conter separadores perigosos.
    if let Some(fname) = p.file_name().and_then(|n| n.to_str()) {
        if fname.contains("..") || fname.contains('/') || fname.contains('\\') {
            return Err("Nome de arquivo de destino inválido.".to_string());
        }
    }
    Ok(())
}

#[derive(Debug, Clone, Serialize)]
pub struct AttachmentContent {
    pub name: String,
    pub mime: String,
    pub data_base64: String,
    pub size: usize,
}

/// Conteúdo de um anexo para pré-visualização na UI (imagens/texto, ≤ 2 MiB).
/// Outros tipos devem ser salvos em disco com `attachment_save_to`.
#[tauri::command]
pub fn attachment_content(
    state: tauri::State<'_, AppState>,
    entry_id: String,
    name: String,
) -> Result<AttachmentContent, String> {
    const MAX_PREVIEW: usize = 2 * 1024 * 1024;
    let mime = match Path::new(&name)
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase()
        .as_str()
    {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "svg" => "image/svg+xml",
        "txt" | "log" => "text/plain",
        "md" => "text/markdown",
        "json" => "application/json",
        _ => {
            return Err("Pré-visualização disponível apenas para imagens e texto. \
                 Use \"Salvar\" para baixar este anexo."
                .to_string())
        }
    };
    let id = parse_entry_id(&entry_id)?;
    let bytes = state.with_session(|session| {
        let db = session.db()?;
        let entry = db
            .entry(id)
            .ok_or_else(|| "Entrada não encontrada.".to_string())?;
        let att = entry
            .attachment_by_name(&name)
            .ok_or_else(|| "Anexo não encontrado.".to_string())?;
        Ok(att.data.get().clone())
    })?;
    if bytes.len() > MAX_PREVIEW {
        return Err(
            "Anexo maior que 2 MiB: pré-visualização indisponível. Use \"Salvar\".".to_string(),
        );
    }
    let size = bytes.len();
    Ok(AttachmentContent {
        name,
        mime: mime.to_string(),
        data_base64: BASE64.encode(&bytes),
        size,
    })
}

// ---------------------------------------------------------------------------
// Grupos
// ---------------------------------------------------------------------------

#[tauri::command]
pub fn group_create(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
    parent_id: String,
    name: String,
    notes: Option<String>,
) -> Result<String, String> {
    if name.trim().is_empty() {
        return Err("Informe o nome do grupo.".to_string());
    }
    let parent = parse_group_id(&parent_id)?;
    let new_id = state.with_session(|session| {
        let db = session.db_mut()?;
        let mut parent_group = db
            .group_mut(parent)
            .ok_or_else(|| "Grupo pai não encontrado.".to_string())?;
        let mut group = parent_group.add_group();
        group.name = name.trim().to_string();
        group.notes = notes.filter(|n| !n.trim().is_empty());
        Ok(group.id())
    })?;
    vault::after_mutation(&app, &state)?;
    Ok(new_id.uuid().to_string())
}

#[tauri::command]
pub fn group_update(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
    group_id: String,
    name: String,
    notes: Option<String>,
) -> Result<(), String> {
    if name.trim().is_empty() {
        return Err("Informe o nome do grupo.".to_string());
    }
    let gid = parse_group_id(&group_id)?;
    state.with_session(|session| {
        let db = session.db_mut()?;
        let mut group = db
            .group_mut(gid)
            .ok_or_else(|| "Grupo não encontrado.".to_string())?;
        group.name = name.trim().to_string();
        group.notes = notes.filter(|n| !n.trim().is_empty());
        group.times.last_modification = Some(Times::now());
        Ok(())
    })?;
    vault::after_mutation(&app, &state)
}

/// Modos: "trash" (mover para a lixeira), "promote" (subir entradas e
/// subgrupos para o pai e excluir o grupo vazio), "delete" (excluir a
/// subárvore inteira).
#[tauri::command]
pub fn group_delete(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
    group_id: String,
    mode: String,
) -> Result<(), String> {
    let gid = parse_group_id(&group_id)?;
    state.with_session(|session| {
        let db = session.db_mut()?;
        let (parent_id, is_root) = {
            let g = db
                .group(gid)
                .ok_or_else(|| "Grupo não encontrado.".to_string())?;
            (g.parent().map(|p| p.id()), g.parent().is_none())
        };
        if is_root {
            return Err("O grupo raiz não pode ser excluído.".to_string());
        }
        let parent_id = parent_id.ok_or_else(|| "Grupo pai não encontrado.".to_string())?;
        match mode.as_str() {
            "trash" => {
                let recycle_id = db.recycle_bin().map(|g| g.id());
                match recycle_id {
                    Some(rid) if rid != gid => {
                        db.group_mut(gid)
                            .ok_or_else(|| "Grupo não encontrado.".to_string())?
                            .move_to(rid)
                            .map_err(|e| format!("Não foi possível mover o grupo: {}", e))?;
                    }
                    _ => {
                        db.group_mut(gid)
                            .ok_or_else(|| "Grupo não encontrado.".to_string())?
                            .remove();
                    }
                }
            }
            "promote" => {
                let (entry_ids, subgroup_ids) = {
                    let g = db
                        .group(gid)
                        .ok_or_else(|| "Grupo não encontrado.".to_string())?;
                    (
                        g.entry_ids().collect::<Vec<_>>(),
                        g.group_ids().collect::<Vec<_>>(),
                    )
                };
                for eid in entry_ids {
                    if let Some(mut e) = db.entry_mut(eid) {
                        let _ = e.move_to(parent_id);
                    }
                }
                for sgid in subgroup_ids {
                    if let Some(mut g) = db.group_mut(sgid) {
                        let _ = g.move_to(parent_id);
                    }
                }
                db.group_mut(gid)
                    .ok_or_else(|| "Grupo não encontrado.".to_string())?
                    .remove();
            }
            _ => {
                db.group_mut(gid)
                    .ok_or_else(|| "Grupo não encontrado.".to_string())?
                    .remove();
            }
        }
        Ok(())
    })?;
    vault::after_mutation(&app, &state)
}

#[tauri::command]
pub fn group_move(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
    group_id: String,
    parent_id: String,
) -> Result<(), String> {
    let gid = parse_group_id(&group_id)?;
    let parent = parse_group_id(&parent_id)?;
    state.with_session(|session| {
        let db = session.db_mut()?;
        db.group_mut(gid)
            .ok_or_else(|| "Grupo não encontrado.".to_string())?
            .move_to(parent)
            .map_err(|e| format!("Não foi possível mover o grupo: {}", e))?;
        Ok(())
    })?;
    vault::after_mutation(&app, &state)
}

struct DeepGroup {
    name: String,
    notes: Option<String>,
    icon_builtin: Option<usize>,
    entries: Vec<DeepEntry>,
    children: Vec<DeepGroup>,
}

fn snapshot_group(group: &GroupRef<'_>) -> DeepGroup {
    DeepGroup {
        name: group.name.clone(),
        notes: group.notes.clone(),
        icon_builtin: icon_builtin(group.icon()),
        entries: group.entries().map(|e| snapshot_entry(&e)).collect(),
        children: group.groups().map(|g| snapshot_group(&g)).collect(),
    }
}

fn insert_deep_group(
    db: &mut Database,
    parent: GroupId,
    deep: &DeepGroup,
    is_copy: bool,
) -> Result<GroupId, String> {
    let new_id = {
        let mut p = db
            .group_mut(parent)
            .ok_or_else(|| "Grupo pai não encontrado.".to_string())?;
        let mut g = p.add_group();
        g.name = if is_copy {
            format!("{} (cópia)", deep.name)
        } else {
            deep.name.clone()
        };
        g.notes = deep.notes.clone();
        if let Some(icon) = deep.icon_builtin {
            g.set_icon_builtin(icon);
        }
        g.id()
    };
    for entry in &deep.entries {
        insert_deep_entry(db, new_id, entry)?;
    }
    for child in &deep.children {
        insert_deep_group(db, new_id, child, is_copy)?;
    }
    Ok(new_id)
}

#[tauri::command]
pub fn group_duplicate(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
    group_id: String,
) -> Result<String, String> {
    let gid = parse_group_id(&group_id)?;
    let new_id = state.with_session(|session| {
        let db = session.db_mut()?;
        let (deep, parent) = {
            let g = db
                .group(gid)
                .ok_or_else(|| "Grupo não encontrado.".to_string())?;
            let parent = g
                .parent()
                .map(|p| p.id())
                .ok_or_else(|| "O grupo raiz não pode ser duplicado.".to_string())?;
            (snapshot_group(&g), parent)
        };
        insert_deep_group(db, parent, &deep, true)
    })?;
    vault::after_mutation(&app, &state)?;
    Ok(new_id.uuid().to_string())
}

// ---------------------------------------------------------------------------
// Pesquisa global (100% local, no backend)
// ---------------------------------------------------------------------------

/// `q` já normalizada (trim + minúsculas). Segredos crypto nunca casam:
/// nem pelo nome do campo, nem por uma palavra da frase/passphrase.
pub fn entry_matches_query(entry: &EntryRef<'_>, q: &str) -> bool {
    if q.is_empty() {
        return true;
    }
    let haystacks: Vec<String> = vec![
        entry.get(fields::TITLE).unwrap_or("").to_ascii_lowercase(),
        entry
            .get(fields::USERNAME)
            .unwrap_or("")
            .to_ascii_lowercase(),
        entry.get(fields::URL).unwrap_or("").to_ascii_lowercase(),
        entry.get(fields::NOTES).unwrap_or("").to_ascii_lowercase(),
        entry.tags.join(" ").to_ascii_lowercase(),
        crate::dto::group_path_of(entry).to_ascii_lowercase(),
        entry_type(&entry.custom_data).to_ascii_lowercase(),
    ];
    if haystacks.iter().any(|h| h.contains(q)) {
        return true;
    }
    entry.fields.iter().any(|(k, v)| {
        // Senha e segredo TOTP nunca entram no haystack de busca.
        !is_crypto_secret_field(k)
            && k != fields::PASSWORD
            && k != fields::OTP
            && (k.to_ascii_lowercase().contains(q) || v.get().to_ascii_lowercase().contains(q))
    })
}

/// Token da busca avançada. Operadores (todos combinados com E):
/// `tag:<valor>`, `type:<id>`, `fav:true|false`, `has:totp`,
/// `updated:>AAAA-MM-DD` (também `<`, `>=`, `<=`, `=`). O resto é texto livre.
#[derive(Debug, Clone, PartialEq)]
pub enum SearchToken {
    Text(String),
    Tag(String),
    Type(String),
    Fav(bool),
    HasTotp,
    Updated { op: String, date: String },
}

pub fn parse_search_tokens(query: &str) -> Vec<SearchToken> {
    query
        .split_whitespace()
        .map(|raw| raw.to_ascii_lowercase())
        .filter_map(|tok| {
            if let Some(v) = tok.strip_prefix("tag:") {
                (!v.is_empty()).then(|| SearchToken::Tag(v.to_string()))
            } else if let Some(v) = tok.strip_prefix("type:") {
                (!v.is_empty()).then(|| SearchToken::Type(v.to_string()))
            } else if tok == "fav:true" || tok == "fav:sim" || tok == "fav:1" {
                Some(SearchToken::Fav(true))
            } else if tok == "fav:false" || tok == "fav:não" || tok == "fav:0" {
                Some(SearchToken::Fav(false))
            } else if tok == "has:totp" {
                Some(SearchToken::HasTotp)
            } else if let Some(v) = tok.strip_prefix("updated:") {
                let (op, date) = if let Some(d) = v.strip_prefix(">=") {
                    (">=", d)
                } else if let Some(d) = v.strip_prefix("<=") {
                    ("<=", d)
                } else if let Some(d) = v.strip_prefix('>') {
                    (">", d)
                } else if let Some(d) = v.strip_prefix('<') {
                    ("<", d)
                } else if let Some(d) = v.strip_prefix('=') {
                    ("=", d)
                } else {
                    ("=", v)
                };
                let date = date.chars().take(10).collect::<String>();
                let valid = date.len() == 10
                    && date.chars().enumerate().all(|(i, c)| {
                        if i == 4 || i == 7 {
                            c == '-'
                        } else {
                            c.is_ascii_digit()
                        }
                    });
                valid.then(|| SearchToken::Updated {
                    op: op.to_string(),
                    date,
                })
            } else {
                Some(SearchToken::Text(tok))
            }
        })
        .collect()
}

fn entry_matches_tokens(
    entry: &EntryRef<'_>,
    summary: &EntrySummary,
    tokens: &[SearchToken],
) -> bool {
    tokens.iter().all(|tok| match tok {
        SearchToken::Text(t) => entry_matches_query(entry, t),
        SearchToken::Tag(t) => summary
            .tags
            .iter()
            .any(|tag| tag.to_ascii_lowercase() == *t),
        SearchToken::Type(t) => summary.entry_type.to_ascii_lowercase() == *t,
        SearchToken::Fav(f) => summary.favorite == *f,
        SearchToken::HasTotp => summary.has_totp,
        SearchToken::Updated { op, date } => match &summary.last_modification {
            Some(ts) => {
                let day = &ts[..ts.len().min(10)];
                match op.as_str() {
                    ">" => day > date.as_str(),
                    "<" => day < date.as_str(),
                    ">=" => day >= date.as_str(),
                    "<=" => day <= date.as_str(),
                    _ => day == date.as_str(),
                }
            }
            None => false,
        },
    })
}

#[tauri::command]
pub fn search_entries(
    state: tauri::State<'_, AppState>,
    query: String,
) -> Result<Vec<EntrySummary>, String> {
    let tokens = parse_search_tokens(query.trim());
    state.with_session(|session| {
        let db = session.db()?;
        let mut out: Vec<EntrySummary> = Vec::new();
        for entry in db.iter_all_entries() {
            let summary = summary_of(&entry);
            if entry_matches_tokens(&entry, &summary, &tokens) {
                out.push(summary);
            }
            if out.len() >= 500 {
                break;
            }
        }
        out.sort_by_key(|a| a.title.to_lowercase());
        Ok(out)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn apply_data(crypto: Option<crate::crypto::NormalizedCrypto>) -> ApplyData {
        ApplyData {
            title: "Carteira teste".to_string(),
            username: String::new(),
            password: "pin-teste".to_string(),
            url: String::new(),
            notes: String::new(),
            tags: Vec::new(),
            entry_type: "crypto".to_string(),
            favorite: false,
            icon_builtin: None,
            expires: false,
            expiry: None,
            otp: None,
            fields: Vec::new(),
            custom_data: Vec::new(),
            crypto,
        }
    }

    #[test]
    fn generic_edit_preserves_crypto_fields_and_empty_section_clears() {
        let config = crate::vault::build_config_for_new_vault("argon2id", "aes256", 16, 3, 2, 1000)
            .expect("config");
        let mut db = Database::with_config(config);
        let phrase = "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";
        let id = {
            let mut root = db.root_mut();
            let mut group = root.add_group();
            let mut entry = group.add_entry();
            entry.set_protected(CRYPTO_RECOVERY_PHRASE_KEY, phrase);
            entry.set_protected(CRYPTO_PASSPHRASE_KEY, "pass-teste");
            entry.set_unprotected(CRYPTO_NETWORK_KEY, "Bitcoin");
            entry.id()
        };
        // Edição genérica (crypto=None) preserva os campos reservados.
        {
            let mut entry = db.entry_mut(id).expect("entrada");
            apply_to_entry(&mut entry, &apply_data(None));
        }
        {
            let entry = db.entry(id).expect("entrada");
            assert_eq!(entry.get(CRYPTO_RECOVERY_PHRASE_KEY), Some(phrase));
            assert_eq!(entry.get(CRYPTO_PASSPHRASE_KEY), Some("pass-teste"));
            assert_eq!(entry.get(CRYPTO_NETWORK_KEY), Some("Bitcoin"));
        }
        // Seção crypto vazia (Some) remove os campos.
        {
            let mut entry = db.entry_mut(id).expect("entrada");
            apply_to_entry(
                &mut entry,
                &apply_data(Some(crate::crypto::NormalizedCrypto::default())),
            );
        }
        let entry = db.entry(id).expect("entrada");
        assert_eq!(entry.get(CRYPTO_RECOVERY_PHRASE_KEY), None);
        assert_eq!(entry.get(CRYPTO_NETWORK_KEY), None);
    }

    #[test]
    fn search_token_parsing() {
        let toks = parse_search_tokens(
            "Banco tag:Pessoal type:login fav:true has:totp updated:>2026-01-15 foo:bar",
        );
        assert_eq!(
            toks,
            vec![
                SearchToken::Text("banco".to_string()),
                SearchToken::Tag("pessoal".to_string()),
                SearchToken::Type("login".to_string()),
                SearchToken::Fav(true),
                SearchToken::HasTotp,
                SearchToken::Updated {
                    op: ">".to_string(),
                    date: "2026-01-15".to_string(),
                },
                SearchToken::Text("foo:bar".to_string()),
            ]
        );
        // Operador/data inválidos são descartados, texto livre permanece.
        let toks = parse_search_tokens("updated:>ontem vale");
        assert_eq!(toks, vec![SearchToken::Text("vale".to_string())]);
    }

    #[test]
    fn validate_dest_path_rejects_traversal() {
        assert!(validate_dest_path("/home/user/safe.pdf").is_ok());
        assert!(validate_dest_path("relative/path/file.pdf").is_ok());
        assert!(validate_dest_path("../etc/passwd").is_err());
        assert!(validate_dest_path("/home/user/../../etc/passwd").is_err());
        assert!(validate_dest_path("..\\..\\windows\\system32").is_err());
        assert!(validate_dest_path("file/../name.pdf").is_err());
    }
}
