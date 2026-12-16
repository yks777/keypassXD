//! Armazenamento, importação e geração de chaves SSH no cofre KDBX.
//!
//! A chave privada fica em um campo protegido (mesmo padrão de senhas/OTP),
//! nunca exposta ao frontend salvo sob demanda explícita, nunca gravada em
//! logs nem em arquivos temporários permanentes. Metadados vão para custom
//! data. Nomes de campos/chaves custom SSH são reservados: o editor genérico
//! não deve tocá-los (ver `entries.rs` e `dto.rs`).

use chrono::Utc;
use keepass::db::{CustomDataItem, CustomDataValue, EntryMut, Times};
use openssl::pkey::PKey;
use sha2::{Digest, Sha256};

use crate::integrations::ssh::errors::SshError;

/// Tipo de entrada custom usado para chaves SSH.
pub const SSH_ENTRY_TYPE: &str = "ssh";

/// Nomes de campos protegidos (reservados — o editor genérico os ignora).
pub const SSH_PRIVATE_KEY_FIELD: &str = "KeyPassXD.SSH.PrivateKey";
pub const SSH_PUBLIC_KEY_FIELD: &str = "KeyPassXD.SSH.PublicKey";
/// Nomes de chaves de custom data (reservados).
pub const SSH_FINGERPRINT_CD: &str = "KeyPassXD.SSH.Fingerprint";
pub const SSH_ALGORITHM_CD: &str = "KeyPassXD.SSH.Algorithm";
pub const SSH_COMMENT_CD: &str = "KeyPassXD.SSH.Comment";
pub const SSH_EXPIRES_CD: &str = "KeyPassXD.SSH.Expires";
pub const SSH_AUTO_LOAD_CD: &str = "KeyPassXD.SSH.AutoLoad";
pub const SSH_LIFETIME_SECS_CD: &str = "KeyPassXD.SSH.LifetimeSecs";
pub const SSH_CREATED_CD: &str = "KeyPassXD.SSH.Created";
pub const SSH_DESCRIPTION_CD: &str = "KeyPassXD.SSH.Description";

/// Metadados de uma chave SSH (sem material privado).
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct SshKeyMetadata {
    pub id: String,
    pub title: String,
    pub description: String,
    pub public_key: Option<String>,
    pub fingerprint: Option<String>,
    pub algorithm: Option<String>,
    pub comment: Option<String>,
    pub expires: Option<String>,
    pub auto_load: bool,
    pub lifetime_secs: Option<u64>,
    pub created: Option<String>,
    pub group_path: String,
}

/// Resultado de uma importação/geração de chave SSH.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct SshKeyResult {
    pub public_key_pem: String,
    pub fingerprint: String,
    pub algorithm: String,
    pub comment: String,
}

/// Converte um `EntryRef` do KDBX em metadados de chave SSH.
pub fn metadata_of(entry: &keepass::db::EntryRef<'_>) -> Option<SshKeyMetadata> {
    let etype = crate::dto::entry_type(&entry.custom_data);
    if etype != SSH_ENTRY_TYPE {
        return None;
    }
    let id = entry.id().uuid().to_string();
    let title = entry.get(keepass::db::fields::TITLE).unwrap_or_default().to_string();
    let description = entry
        .custom_data
        .get(SSH_DESCRIPTION_CD)
        .and_then(|i| i.value.as_ref())
        .and_then(|v| match v {
            CustomDataValue::String(s) => Some(s.clone()),
            _ => None,
        })
        .unwrap_or_default();
    let public_key = entry.get(SSH_PUBLIC_KEY_FIELD).map(|s| s.to_string());
    let fingerprint = entry
        .custom_data
        .get(SSH_FINGERPRINT_CD)
        .and_then(|i| i.value.as_ref())
        .and_then(|v| match v {
            CustomDataValue::String(s) => Some(s.clone()),
            _ => None,
        });
    let algorithm = entry
        .custom_data
        .get(SSH_ALGORITHM_CD)
        .and_then(|i| i.value.as_ref())
        .and_then(|v| match v {
            CustomDataValue::String(s) => Some(s.clone()),
            _ => None,
        });
    let comment = entry
        .custom_data
        .get(SSH_COMMENT_CD)
        .and_then(|i| i.value.as_ref())
        .and_then(|v| match v {
            CustomDataValue::String(s) => Some(s.clone()),
            _ => None,
        });
    let expires = entry
        .custom_data
        .get(SSH_EXPIRES_CD)
        .and_then(|i| i.value.as_ref())
        .and_then(|v| match v {
            CustomDataValue::String(s) => Some(s.clone()),
            _ => None,
        });
    let auto_load = entry
        .custom_data
        .get(SSH_AUTO_LOAD_CD)
        .and_then(|i| i.value.as_ref())
        .and_then(|v| match v {
            CustomDataValue::String(s) => Some(s == "1"),
            _ => None,
        })
        .unwrap_or(false);
    let lifetime_secs = entry
        .custom_data
        .get(SSH_LIFETIME_SECS_CD)
        .and_then(|i| i.value.as_ref())
        .and_then(|v| match v {
            CustomDataValue::String(s) => s.parse::<u64>().ok(),
            _ => None,
        });
    let created = entry
        .custom_data
        .get(SSH_CREATED_CD)
        .and_then(|i| i.value.as_ref())
        .and_then(|v| match v {
            CustomDataValue::String(s) => Some(s.clone()),
            _ => None,
        });
    let group_path = crate::dto::group_path_of(entry);

    Some(SshKeyMetadata {
        id,
        title,
        description,
        public_key,
        fingerprint,
        algorithm,
        comment,
        expires,
        auto_load,
        lifetime_secs,
        created,
        group_path,
    })
}

/// Lista todas as entradas de chave SSH do banco aberto.
pub fn list_ssh_keys(db: &keepass::db::Database) -> Vec<SshKeyMetadata> {
    let mut out = Vec::new();
    collect_ssh_keys(db, db.root(), &mut out);
    out
}

fn collect_ssh_keys(
    db: &keepass::db::Database,
    group: keepass::db::GroupRef<'_>,
    out: &mut Vec<SshKeyMetadata>,
) {
    for entry in group.entries() {
        if let Some(meta) = metadata_of(&entry) {
            out.push(meta);
        }
    }
    for subgroup in group.groups() {
        collect_ssh_keys(db, subgroup, out);
    }
}

/// Importa uma chave privada SSH a partir de bytes PEM.
pub fn import_ssh_key(
    private_key_pem: &str,
    passphrase: Option<&str>,
    title: &str,
) -> Result<SshKeyResult, SshError> {
    let pkey = if let Some(pass) = passphrase {
        PKey::private_key_from_pem_passphrase(private_key_pem.as_bytes(), pass.as_bytes())
            .map_err(|e| SshError::ImportFailed(format!("Passphrase inválida: {}", e)))?
    } else {
        PKey::private_key_from_pem(private_key_pem.as_bytes())
            .map_err(|e| SshError::ImportFailed(format!("Chave privada inválida: {}", e)))?
    };

    let public_key_pem = String::from_utf8(export_public_key_pem(&pkey)?)
        .map_err(|_| SshError::Internal("Chave pública não é UTF-8.".to_string()))?;
    let fingerprint = compute_fingerprint_pem(public_key_pem.as_bytes())?;    let algorithm = detect_algorithm(&pkey);
    let comment = extract_comment(private_key_pem).unwrap_or_default();

    Ok(SshKeyResult {
        public_key_pem,
        fingerprint,
        algorithm,
        comment,
    })
}

/// Gera um novo par de chaves SSH.
pub fn generate_ssh_key(
    algorithm: &str,
    bits: Option<u32>,
    comment: &str,
    _passphrase: Option<&str>,
) -> Result<SshKeyResult, SshError> {
    let (public_key_pem, algo) = match algorithm {
        "ed25519" => {
            let pkey = PKey::generate_ed25519()
                .map_err(|e| SshError::ImportFailed(format!("Falha ao gerar Ed25519: {}", e)))?;
            let pub_pem = pkey.public_key_to_pem()
                .map_err(|e| SshError::ImportFailed(e.to_string()))?;
            (String::from_utf8(pub_pem).unwrap(), "ed25519".to_string())
        }
        "rsa" => {
            let bits = bits.unwrap_or(3072);
            use openssl::rsa::Rsa;
            let rsa = Rsa::generate(bits)
                .map_err(|e| SshError::ImportFailed(format!("Falha ao gerar RSA: {}", e)))?;
            let pkey = PKey::from_rsa(rsa)
                .map_err(|e| SshError::ImportFailed(e.to_string()))?;
            let pub_pem = pkey.public_key_to_pem()
                .map_err(|e| SshError::ImportFailed(e.to_string()))?;
            (String::from_utf8(pub_pem).unwrap(), "rsa".to_string())
        }
        _ => return Err(SshError::UnsupportedFormat(algorithm.to_string())),
    };

    let fingerprint = compute_fingerprint_pem(public_key_pem.as_bytes())?;

    Ok(SshKeyResult {
        public_key_pem,
        fingerprint,
        algorithm: algo,
        comment: comment.to_string(),
    })
}

/// Exporta a chave pública de um PKey em PEM (SubjectPublicKeyInfo).
fn export_public_key_pem(pkey: &PKey<openssl::pkey::Private>) -> Result<Vec<u8>, SshError> {
    pkey.public_key_to_pem()
        .map_err(|e| SshError::ImportFailed(e.to_string()))
}

/// Computa o fingerprint SHA-256 de uma chave pública em PEM (OpenSSH style).
fn compute_fingerprint_pem(public_key_pem: &[u8]) -> Result<String, SshError> {
    let text = std::str::from_utf8(public_key_pem)
        .map_err(|_| SshError::InvalidKey("Chave pública não é UTF-8.".to_string()))?;
    let b64 = text
        .lines()
        .find(|l| !l.starts_with("-----") && !l.trim().is_empty())
        .ok_or_else(|| SshError::InvalidKey("Chave pública sem dados base64.".to_string()))?
        .trim();
    let decoded = base64::Engine::decode(
        &base64::engine::general_purpose::STANDARD,
        b64,
    )
    .map_err(|_| SshError::InvalidKey("Falha ao decodificar chave pública base64.".to_string()))?;
    let digest = Sha256::digest(&decoded);
    let encoded = base64::Engine::encode(&base64::engine::general_purpose::STANDARD, &digest);
    Ok(format!("SHA256:{}", encoded))
}

/// Detecta o algoritmo de um PKey.
fn detect_algorithm(pkey: &PKey<openssl::pkey::Private>) -> String {
    let id = pkey.id();
    match id {
        openssl::pkey::Id::ED25519 => "ed25519".to_string(),
        openssl::pkey::Id::RSA => "rsa".to_string(),
        openssl::pkey::Id::EC => "ecdsa".to_string(),
        _ => "desconhecido".to_string(),
    }
}

/// Extrai o comentário de uma chave privada OpenSSH.
fn extract_comment(private_key_pem: &str) -> Option<String> {
    let line = private_key_pem.lines().next()?;
    let parts: Vec<&str> = line.split_whitespace().collect();
    if parts.len() >= 3
        && (parts[0] == "ssh-ed25519"
            || parts[0] == "ssh-rsa"
            || parts[0] == "ecdsa-sha2-nistp256")
    {
        return Some(parts[2..].join(" "));
    }
    None
}

/// Aplica os dados de uma chave SSH a um `EntryMut` recém-criado.
pub fn apply_ssh_to_entry_mut(
    entry: &mut EntryMut<'_>,
    title: &str,
    description: &str,
    private_key_pem: &str,
    public_key_pem: &str,
    fingerprint: &str,
    algorithm: &str,
    comment: &str,
    auto_load: bool,
    lifetime_secs: Option<u64>,
) {
    let now = Utc::now().naive_utc();
    let mut times = Times::now();

    entry.set_unprotected(keepass::db::fields::TITLE, title.to_string());
    if !description.is_empty() {
        entry.set_unprotected(keepass::db::fields::NOTES, description.to_string());
    }
    entry.set_protected(SSH_PRIVATE_KEY_FIELD.to_string(), private_key_pem.to_string());
    entry.set_protected(SSH_PUBLIC_KEY_FIELD.to_string(), public_key_pem.to_string());

    let set_cd = |entry: &mut EntryMut<'_>, key: &str, value: &str| {
        entry.custom_data.insert(
            key.to_string(),
            CustomDataItem {
                value: Some(CustomDataValue::String(value.to_string())),
                last_modification_time: Some(now),
            },
        );
    };
    set_cd(entry, crate::dto::ENTRY_TYPE_KEY, SSH_ENTRY_TYPE);
    set_cd(entry, SSH_FINGERPRINT_CD, fingerprint);
    set_cd(entry, SSH_ALGORITHM_CD, algorithm);
    set_cd(entry, SSH_COMMENT_CD, comment);
    set_cd(entry, SSH_EXPIRES_CD, "");
    set_cd(entry, SSH_AUTO_LOAD_CD, if auto_load { "1" } else { "0" });
    if let Some(lt) = lifetime_secs {
        set_cd(entry, SSH_LIFETIME_SECS_CD, &lt.to_string());
    }
    set_cd(entry, SSH_CREATED_CD, &now.format("%Y-%m-%dT%H:%M:%S").to_string());
    if !description.is_empty() {
        set_cd(entry, SSH_DESCRIPTION_CD, description);
    }
}

/// Extrai a chave privada protegida de uma entrada SSH (sob demanda).
pub fn get_private_key(entry: &keepass::db::EntryRef<'_>) -> Result<String, SshError> {
    entry
        .get(SSH_PRIVATE_KEY_FIELD)
        .map(|s| s.to_string())
        .ok_or_else(|| SshError::KeyNotFound("Chave privada não encontrada.".to_string()))
}

/// Verifica se uma entrada SSH expirou.
pub fn is_expired(entry: &keepass::db::EntryRef<'_>) -> bool {
    entry.times.expires.unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_extract_comment_openssh() {
        let pem = "ssh-ed25519 AAAAC3NzaC1lZDI1NTE5 me@host";
        assert_eq!(extract_comment(pem), Some("me@host".to_string()));
    }

    #[test]
    fn test_extract_comment_no_comment() {
        let pem = "-----BEGIN OPENSSH PRIVATE KEY-----";
        assert_eq!(extract_comment(pem), None);
    }
}
