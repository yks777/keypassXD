//! Importação de chaves SSH de arquivos (OpenSSH, PEM, PKCS#8).

use crate::integrations::ssh::errors::SshError;
use crate::integrations::ssh::keys::import_ssh_key;

/// Identifica o formato de uma chave privada SSH a partir dos bytes brutos.
pub fn detect_format(pem_bytes: &[u8]) -> Result<SshFormat, SshError> {
    let text = std::str::from_utf8(pem_bytes)
        .map_err(|_| SshError::UnsupportedFormat("Arquivo não é texto UTF-8.".to_string()))?;
    let trimmed = text.trim();

    if trimmed.starts_with("ssh-ed25519 ") || trimmed.starts_with("ssh-rsa ") || trimmed.starts_with("ecdsa-sha2-") {
        return Ok(SshFormat::OpenSsh);
    }
    if trimmed.starts_with("-----BEGIN ") {
        let header = trimmed.lines().next().unwrap_or("");
        if header.contains("OPENSSH PRIVATE KEY") {
            return Ok(SshFormat::OpenSsh);
        }
        if header.contains("PRIVATE KEY") {
            return Ok(SshFormat::Pkcs8);
        }
        if header.contains("RSA PRIVATE KEY") {
            return Ok(SshFormat::Pkcs1);
        }
        if header.contains("EC PRIVATE KEY") {
            return Ok(SshFormat::Ec);
        }
        return Ok(SshFormat::PemGeneric);
    }
    Err(SshError::UnsupportedFormat("Formato de chave SSH não reconhecido.".to_string()))
}

/// Formato detectado de uma chave privada SSH.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SshFormat {
    OpenSsh,
    Pkcs8,
    Pkcs1,
    Ec,
    PemGeneric,
}

/// Importa uma chave privada a partir de um arquivo lido.
/// Retorna os metadados da importação (sem o material privado).
pub fn import_from_pem(
    private_key_pem: &str,
    passphrase: Option<&str>,
    title: &str,
) -> Result<crate::integrations::ssh::keys::SshKeyResult, SshError> {
    // Valida o formato antes de prosseguir.
    let _ = detect_format(private_key_pem.as_bytes())?;
    import_ssh_key(private_key_pem, passphrase, title)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_detect_openssh() {
        let pem = "ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAI comment";
        assert_eq!(detect_format(pem.as_bytes()).unwrap(), SshFormat::OpenSsh);
    }

    #[test]
    fn test_detect_pkcs8() {
        let pem = "-----BEGIN PRIVATE KEY-----\n...\n-----END PRIVATE KEY-----";
        assert_eq!(detect_format(pem.as_bytes()).unwrap(), SshFormat::Pkcs8);
    }
}
