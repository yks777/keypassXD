//! DTOs (structs de transporte) entre o backend Rust e o frontend.
//!
//! Princípio de segurança: resumos de entradas (listas/pesquisa/dashboard)
//! nunca incluem senhas nem valores de campos protegidos. Senhas só trafegam
//! sob demanda (`entry_detail`/`entry_password`) dentro do canal IPC local.

use chrono::NaiveDateTime;
use keepass::db::{fields, CustomDataValue, EntryRef, GroupRef, Icon, Times};
use serde::{Deserialize, Serialize};

pub const FAVORITE_KEY: &str = "KeyPassXD.Favorite";
pub const ENTRY_TYPE_KEY: &str = "KeyPassXD.Type";
pub const CATEGORY_KEY: &str = "KeyPassXD.Category";

/// Campos de carteiras crypto (nomes legíveis também no KeePassXC).
/// Segredos são protegidos e reservados: nunca aparecem em resumos, detalhe,
/// pesquisa ou relatórios — só sob demanda (`crypto::entry_crypto_secret`).
pub const CRYPTO_RECOVERY_PHRASE_KEY: &str = "Recovery Phrase";
pub const CRYPTO_PASSPHRASE_KEY: &str = "Wallet Passphrase";
pub const CRYPTO_NETWORK_KEY: &str = "Network";
pub const CRYPTO_WALLET_SOFTWARE_KEY: &str = "Wallet Software";
pub const CRYPTO_PUBLIC_ADDRESS_KEY: &str = "Public Address";
pub const CRYPTO_EXTENDED_PUBLIC_KEY: &str = "Extended Public Key";
pub const CRYPTO_DERIVATION_PATH_KEY: &str = "Derivation Path";

/// Nomes de campos reservados para chaves SSH (Fase 1).
pub const SSH_PRIVATE_KEY_FIELD: &str = "KeyPassXD.SSH.PrivateKey";
pub const SSH_PUBLIC_KEY_FIELD: &str = "KeyPassXD.SSH.PublicKey";
pub const SSH_FINGERPRINT_CD: &str = "KeyPassXD.SSH.Fingerprint";
pub const SSH_ALGORITHM_CD: &str = "KeyPassXD.SSH.Algorithm";
pub const SSH_COMMENT_CD: &str = "KeyPassXD.SSH.Comment";
pub const SSH_EXPIRES_CD: &str = "KeyPassXD.SSH.Expires";
pub const SSH_AUTO_LOAD_CD: &str = "KeyPassXD.SSH.AutoLoad";
pub const SSH_LIFETIME_SECS_CD: &str = "KeyPassXD.SSH.LifetimeSecs";
pub const SSH_CREATED_CD: &str = "KeyPassXD.SSH.Created";
pub const SSH_DESCRIPTION_CD: &str = "KeyPassXD.SSH.Description";

/// Nomes reservados que o editor genérico e o `detail_of` nunca expõem/editam.
pub fn is_crypto_secret_field(name: &str) -> bool {
    matches!(name, CRYPTO_RECOVERY_PHRASE_KEY | CRYPTO_PASSPHRASE_KEY)
}

/// Todos os nomes crypto (segredos + públicos) tratados pela seção dedicada.
pub fn is_crypto_field(name: &str) -> bool {
    matches!(
        name,
        CRYPTO_RECOVERY_PHRASE_KEY
            | CRYPTO_PASSPHRASE_KEY
            | CRYPTO_NETWORK_KEY
            | CRYPTO_WALLET_SOFTWARE_KEY
            | CRYPTO_PUBLIC_ADDRESS_KEY
            | CRYPTO_EXTENDED_PUBLIC_KEY
            | CRYPTO_DERIVATION_PATH_KEY
    )
}

/// Campos de chave SSH (Fase 1): o editor genérico nunca os toca.
pub fn is_ssh_field(name: &str) -> bool {
    matches!(
        name,
        SSH_PRIVATE_KEY_FIELD | SSH_PUBLIC_KEY_FIELD
    )
}

/// Chaves de custom data reservadas para chaves SSH (Fase 1).
pub fn is_ssh_custom_data_key(key: &str) -> bool {
    matches!(
        key,
        crate::dto::ENTRY_TYPE_KEY
            | SSH_FINGERPRINT_CD
            | SSH_ALGORITHM_CD
            | SSH_COMMENT_CD
            | SSH_EXPIRES_CD
            | SSH_AUTO_LOAD_CD
            | SSH_LIFETIME_SECS_CD
            | SSH_CREATED_CD
            | SSH_DESCRIPTION_CD
    )
}

pub fn fmt_time(t: Option<NaiveDateTime>) -> Option<String> {
    t.map(|v| v.format("%Y-%m-%dT%H:%M:%S").to_string())
}

pub fn parse_time(s: &str) -> Option<NaiveDateTime> {
    NaiveDateTime::parse_from_str(s, "%Y-%m-%dT%H:%M:%S").ok()
}

pub fn is_favorite(
    custom: &std::collections::HashMap<String, keepass::db::CustomDataItem>,
) -> bool {
    matches!(custom.get(FAVORITE_KEY).and_then(|i| i.value.as_ref()), Some(CustomDataValue::String(v)) if v == "1")
}

pub fn custom_string(
    custom: &std::collections::HashMap<String, keepass::db::CustomDataItem>,
    key: &str,
) -> String {
    match custom.get(key).and_then(|i| i.value.as_ref()) {
        Some(CustomDataValue::String(value)) if !value.is_empty() => value.clone(),
        _ => String::new(),
    }
}

pub fn entry_type(
    custom: &std::collections::HashMap<String, keepass::db::CustomDataItem>,
) -> String {
    match custom.get(ENTRY_TYPE_KEY).and_then(|i| i.value.as_ref()) {
        Some(CustomDataValue::String(v)) if !v.is_empty() => v.clone(),
        _ => "login".to_string(),
    }
}

pub fn icon_builtin(icon: Option<&Icon>) -> Option<usize> {
    match icon {
        Some(Icon::BuiltIn(n)) => Some(*n),
        _ => None,
    }
}

/// Caminho de grupos de uma entrada, ignorando o grupo raiz, ex.: "Internet / E-mail".
pub fn group_path_of(entry: &EntryRef<'_>) -> String {
    let db = entry.database();
    let mut names: Vec<String> = Vec::new();
    let mut current_id = entry.parent().id();
    while let Some(group) = db.group(current_id) {
        match group.parent() {
            Some(parent) => {
                names.push(group.name.clone());
                current_id = parent.id();
            }
            None => break, // grupo raiz: não inclui o nome dela
        }
    }
    names.reverse();
    names.join(" / ")
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EntrySummary {
    pub id: String,
    pub group_id: String,
    pub group_path: String,
    pub title: String,
    pub username: String,
    pub url: String,
    pub tags: Vec<String>,
    pub favorite: bool,
    pub entry_type: String,
    /// Categoria do usuário (campo customizado `KeyPassXD.Category`), vazio se ausente.
    pub category: String,
    /// Rede pública da carteira crypto (vazio fora do tipo crypto).
    pub network: String,
    pub icon_builtin: Option<usize>,
    pub has_totp: bool,
    pub expires: bool,
    pub expired: bool,
    pub last_modification: Option<String>,
}

pub fn summary_of(entry: &EntryRef<'_>) -> EntrySummary {
    let now = Times::now();
    let expires = entry.times.expires.unwrap_or(false);
    let etype = entry_type(&entry.custom_data);
    let network = if etype == "crypto" {
        entry.get(CRYPTO_NETWORK_KEY).unwrap_or("").to_string()
    } else {
        String::new()
    };
    let custom_category = custom_string(&entry.custom_data, CATEGORY_KEY);
    let category = if !custom_category.is_empty() {
        custom_category
    } else {
        entry
            .get(CATEGORY_KEY)
            .map(|value| value.to_string())
            .filter(|value| !value.is_empty())
            .unwrap_or_default()
    };
    EntrySummary {
        id: entry.id().uuid().to_string(),
        group_id: entry.parent().id().uuid().to_string(),
        group_path: group_path_of(entry),
        title: entry.get(fields::TITLE).unwrap_or("").to_string(),
        username: entry.get(fields::USERNAME).unwrap_or("").to_string(),
        url: entry.get(fields::URL).unwrap_or("").to_string(),
        tags: entry.tags.clone(),
        favorite: is_favorite(&entry.custom_data),
        entry_type: etype,
        category,
        network,
        icon_builtin: icon_builtin(entry.icon()),
        has_totp: entry.get_raw_otp_value().is_some(),
        expires,
        expired: expires && entry.times.expiry < now,
        last_modification: fmt_time(entry.times.last_modification),
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FieldDto {
    pub name: String,
    pub value: String,
    pub protected: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AttachmentDto {
    pub name: String,
    pub size: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TimesDto {
    pub creation: Option<String>,
    pub last_modification: Option<String>,
    pub last_access: Option<String>,
    pub expiry: Option<String>,
    pub expires: bool,
}

impl From<&Times> for TimesDto {
    fn from(t: &Times) -> Self {
        Self {
            creation: fmt_time(t.creation),
            last_modification: fmt_time(t.last_modification),
            last_access: fmt_time(t.last_access),
            expiry: Some(t.expiry.format("%Y-%m-%dT%H:%M:%S").to_string()),
            expires: t.expires.unwrap_or(false),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EntryDetail {
    pub id: String,
    pub group_id: String,
    pub group_path: String,
    pub title: String,
    pub username: String,
    // Senha e segredo TOTP NÃO vêm no detalhe: só sob demanda
    // (`entry_password` / `entry_otp`), como a frase crypto.
    pub url: String,
    pub notes: String,
    pub tags: Vec<String>,
    pub favorite: bool,
    pub entry_type: String,
    pub icon_builtin: Option<usize>,
    pub times: TimesDto,
    pub fields: Vec<FieldDto>,
    pub custom_data: Vec<FieldDto>,
    pub attachments: Vec<AttachmentDto>,
    pub has_totp: bool,
    /// Apenas presença dos segredos crypto; os valores nunca vêm no detalhe.
    pub has_recovery_phrase: bool,
    pub has_wallet_passphrase: bool,
    pub history_count: usize,
}

pub fn detail_of(entry: &EntryRef<'_>) -> EntryDetail {
    let mut extra_fields: Vec<FieldDto> = Vec::new();
    for (k, v) in entry.fields.iter() {
        if fields::KNOWN_FIELDS.contains(&k.as_str())
            || k == fields::OTP
            || is_crypto_secret_field(k)
        {
            continue;
        }
        extra_fields.push(FieldDto {
            name: k.clone(),
            value: v.get().clone(),
            protected: v.is_protected(),
        });
    }
    extra_fields.sort_by(|a, b| a.name.cmp(&b.name));

    let mut custom_data: Vec<FieldDto> = Vec::new();
    for (k, item) in entry.custom_data.iter() {
        if k == FAVORITE_KEY || k == ENTRY_TYPE_KEY {
            continue;
        }
        let (value, protected) = match &item.value {
            Some(CustomDataValue::String(s)) => (s.clone(), false),
            Some(CustomDataValue::Binary(b)) => {
                use base64::Engine;
                (base64::engine::general_purpose::STANDARD.encode(b), true)
            }
            None => (String::new(), false),
        };
        custom_data.push(FieldDto {
            name: k.clone(),
            value,
            protected,
        });
    }
    custom_data.sort_by(|a, b| a.name.cmp(&b.name));

    let mut attachments: Vec<AttachmentDto> = entry
        .attachments_named()
        .map(|(name, att)| AttachmentDto {
            name: name.to_string(),
            size: att.data.get().len() as u64,
        })
        .collect();
    attachments.sort_by(|a, b| a.name.cmp(&b.name));

    EntryDetail {
        id: entry.id().uuid().to_string(),
        group_id: entry.parent().id().uuid().to_string(),
        group_path: group_path_of(entry),
        title: entry.get(fields::TITLE).unwrap_or("").to_string(),
        username: entry.get(fields::USERNAME).unwrap_or("").to_string(),
        url: entry.get(fields::URL).unwrap_or("").to_string(),
        notes: entry.get(fields::NOTES).unwrap_or("").to_string(),
        tags: entry.tags.clone(),
        favorite: is_favorite(&entry.custom_data),
        entry_type: entry_type(&entry.custom_data),
        icon_builtin: icon_builtin(entry.icon()),
        times: TimesDto::from(&entry.times),
        fields: extra_fields,
        custom_data,
        attachments,
        has_totp: entry.get_raw_otp_value().is_some(),
        has_recovery_phrase: !entry
            .get(CRYPTO_RECOVERY_PHRASE_KEY)
            .unwrap_or("")
            .is_empty(),
        has_wallet_passphrase: !entry.get(CRYPTO_PASSPHRASE_KEY).unwrap_or("").is_empty(),
        history_count: entry.history.as_ref().map_or(0, |h| h.get_entries().len()),
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GroupNode {
    pub id: String,
    pub name: String,
    pub notes: Option<String>,
    pub icon_builtin: Option<usize>,
    pub is_root: bool,
    /// Total de entradas neste grupo e em todos os subgrupos.
    pub entry_count_total: usize,
    pub entries: Vec<EntrySummary>,
    pub children: Vec<GroupNode>,
}

pub fn group_node(group: &GroupRef<'_>, is_root: bool) -> GroupNode {
    let mut entries: Vec<EntrySummary> = group.entries().map(|e| summary_of(&e)).collect();
    entries.sort_by_key(|a| a.title.to_lowercase());
    let mut children: Vec<GroupNode> = group.groups().map(|g| group_node(&g, false)).collect();
    children.sort_by_key(|a| a.name.to_lowercase());
    let entry_count_total =
        entries.len() + children.iter().map(|c| c.entry_count_total).sum::<usize>();
    GroupNode {
        id: group.id().uuid().to_string(),
        name: group.name.clone(),
        notes: group.notes.clone(),
        icon_builtin: icon_builtin(group.icon()),
        is_root,
        entry_count_total,
        entries,
        children,
    }
}

/// Entrada recebida do frontend para criar/atualizar.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EntryInput {
    pub group_id: String,
    pub title: String,
    #[serde(default)]
    pub username: String,
    #[serde(default)]
    pub password: String,
    #[serde(default)]
    pub url: String,
    #[serde(default)]
    pub notes: String,
    /// Tags separadas por vírgula (como digitadas).
    #[serde(default)]
    pub tags: String,
    #[serde(default = "default_entry_type")]
    pub entry_type: String,
    #[serde(default)]
    pub favorite: bool,
    #[serde(default)]
    pub expires: bool,
    #[serde(default)]
    pub expiry: Option<String>,
    #[serde(default)]
    pub icon_builtin: Option<usize>,
    /// URL otpauth:// ou segredo TOTP (pode vir vazio para remover).
    #[serde(default)]
    pub otp: String,
    #[serde(default)]
    pub fields: Vec<FieldInput>,
    #[serde(default)]
    pub custom_data: Vec<FieldInput>,
    /// Seção dedicada de carteira crypto. `None` = edição genérica (não toca
    /// nos campos crypto existentes); `Some` substitui todos os campos.
    #[serde(default)]
    pub crypto: Option<CryptoInput>,
}

/// Entrada crypto recebida do frontend (ver `crypto::validate_for_save`).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CryptoInput {
    #[serde(default)]
    pub recovery_phrase: String,
    #[serde(default)]
    pub wallet_passphrase: String,
    #[serde(default)]
    pub network: String,
    #[serde(default)]
    pub wallet_software: String,
    #[serde(default)]
    pub public_address: String,
    #[serde(default)]
    pub extended_public_key: String,
    #[serde(default)]
    pub derivation_path: String,
    /// Usuário confirmou salvar frase fora do BIP39 inglês (outro idioma/formato).
    #[serde(default)]
    pub allow_unverified_phrase: bool,
}

fn default_entry_type() -> String {
    "login".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FieldInput {
    pub name: String,
    #[serde(default)]
    pub value: String,
    #[serde(default)]
    pub protected: bool,
}

pub fn parse_tags(raw: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for part in raw.split([',', ';']) {
        let t = part.trim().to_string();
        if !t.is_empty() && !out.contains(&t) {
            out.push(t);
        }
    }
    out
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VaultInfo {
    pub open: bool,
    pub locked: bool,
    pub name: String,
    pub path: String,
    pub format_version: String,
    pub dirty: bool,
    pub last_saved: Option<String>,
    pub entries: usize,
    pub groups: usize,
    /// Rótulos da configuração do banco (KDF/cifra/compressão), vazios quando bloqueado.
    pub kdf_label: String,
    pub cipher_label: String,
    pub compression_label: String,
    /// Impressão digital curta (16 hex de SHA-256) do arquivo-chave, se houver.
    pub keyfile_fingerprint: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Stats {
    pub total_entries: usize,
    pub total_groups: usize,
    pub favorites: usize,
    pub weak: usize,
    pub reused: usize,
    pub old: usize,
    pub expired: usize,
    pub no_password: usize,
    pub last_saved: Option<String>,
    pub activities: Vec<ActivityItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ActivityItem {
    pub entry_id: String,
    pub title: String,
    pub username: String,
    pub modified: Option<String>,
}
