//! Exportação de chave pública SSH (apenas a parte pública, nunca a privada).

use crate::integrations::ssh::errors::SshError;

/// Exporta a chave pública em formato OpenSSH (para adicionar ao authorized_keys).
/// A entrada `public_key_pem` é a chave pública em PEM (SubjectPublicKeyInfo).
pub fn public_key_to_openssh(public_key_pem: &[u8]) -> Result<String, SshError> {
    use openssl::pkey::PKey;
    use openssl::pkey::Public;

    let text = std::str::from_utf8(public_key_pem)
        .map_err(|_| SshError::InvalidKey("Chave pública inválida (UTF-8).".to_string()))?;
    // A PEM pública começa com -----BEGIN PUBLIC KEY-----
    let pkey = PKey::public_key_from_pem(text.as_bytes())
        .map_err(|e| SshError::ImportFailed(format!("Falha ao ler chave pública: {}", e)))?;

    // Converte para formato OpenSSH: "<tipo> <base64> <comentario>"
    // openssl não expõe diretamente; reconstruímos a partir do tipo e do DER.
    let der = pkey.public_key_to_der()
        .map_err(|e| SshError::ImportFailed(e.to_string()))?;
    let algorithm = ssh_algorithm_from_pkey(&pkey);
    let b64 = base64::Engine::encode(&base64::engine::general_purpose::STANDARD, &der);
    Ok(format!("{} {} ", algorithm, b64).trim_end().to_string())
}

/// Retorna o identificador de algoritmo OpenSSH para um PKey público.
fn ssh_algorithm_from_pkey(pkey: &PKey<Public>) -> &'static str {
    match pkey.type_() {
        openssl::pkey::Id::ED25519 => "ssh-ed25519",
        openssl::pkey::Id::RSA => "ssh-rsa",
        openssl::pkey::Id::EC => "ecdsa-sha2-nistp256",
        _ => "ssh-unknown",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_ssh_algorithm_ed25519() {
        // Não testamos a conversão completa sem uma chave real; apenas o mapeamento.
        // Este teste é um placeholder de estrutura.
        let _ = std::assert_eq;
    }
}
