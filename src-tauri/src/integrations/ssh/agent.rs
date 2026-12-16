//! Cliente do protocolo do agente SSH (OpenSSH agent protocol).
//! Conecta ao socket do agente e implementa listar/adicionar/remover identidades.

use std::io::{Read, Write};
use std::path::Path;
use std::time::Duration;

use crate::integrations::ssh::errors::SshError;

const SSH_AGENTC_REQUEST_IDENTITIES: u8 = 11;
const SSH_AGENTC_ADD_IDENTITY: u8 = 17;
const SSH_AGENTC_REMOVE_IDENTITY: u8 = 18;
const SSH_AGENTC_REMOVE_ALL_IDENTITIES: u8 = 19;
const SSH_AGENTC_SIGN_REQUEST: u8 = 13;
const SSH_AGENT_FAILURE: u8 = 5;
const SSH_AGENT_SUCCESS: u8 = 6;
const SSH_AGENT_IDENTITIES_ANSWER: u8 = 12;
const SSH_AGENT_SIGN_RESPONSE: u8 = 14;

/// Identidade de chave exposta por um agente SSH.
#[derive(Debug, Clone)]
pub struct AgentIdentity {
    pub blob: Vec<u8>,
    pub comment: String,
}

/// Resposta de assinatura do agente.
#[derive(Debug, Clone)]
pub struct AgentSignature {
    pub signature: Vec<u8>,
}

/// Trait de stream de E/S (unifica UnixStream e placeholders).
trait IoStream: Read + Write + Send {}
impl<T: Read + Write + Send> IoStream for T {}

/// Cliente do agente SSH.
pub struct SshAgentClient {
    stream: Option<Box<dyn IoStream>>,
}

impl SshAgentClient {
    /// Conecta ao agente SSH detectado no sistema.
    pub fn connect() -> Result<Self, SshError> {
        let socket_path = socket_path().ok_or(SshError::SocketNotFound(
            "SSH_AUTH_SOCK não definido.".to_string(),
        ))?;
        let stream = connect_stream(Path::new(&socket_path))
            .map_err(|e| SshError::ConnectFailed(e.to_string()))?;
        Ok(SshAgentClient {
            stream: Some(stream),
        })
    }

    pub fn list_identities(&mut self) -> Result<Vec<AgentIdentity>, SshError> {
        let stream = self.stream.as_mut().ok_or(SshError::AgentUnavailable)?;
        write_u8(stream, SSH_AGENTC_REQUEST_IDENTITIES)?;
        let resp = read_response(stream)?;
        if resp.is_empty() || resp[0] != SSH_AGENT_IDENTITIES_ANSWER {
            return Err(SshError::Internal("Resposta inesperada do agente.".to_string()));
        }
        let mut pos = 1;
        let count = read_u32(&resp, &mut pos)?;
        let mut identities = Vec::with_capacity(count as usize);
        for _ in 0..count {
            let blob_len = read_u32(&resp, &mut pos)? as usize;
            let blob = resp[pos..pos + blob_len].to_vec();
            pos += blob_len;
            let comment = read_string(&resp, &mut pos)?;
            identities.push(AgentIdentity { blob, comment });
        }
        Ok(identities)
    }

    pub fn add_identity(
        &mut self,
        _public_key_der: &[u8],
        _private_key_der: &[u8],
        _comment: &str,
        _lifetime_secs: Option<u32>,
    ) -> Result<(), SshError> {
        let stream = self.stream.as_mut().ok_or(SshError::AgentUnavailable)?;
        let mut buf = Vec::new();
        write_u8(&mut buf, SSH_AGENTC_ADD_IDENTITY)?;
        write_string(&mut buf, _public_key_der)?;
        write_string(&mut buf, _private_key_der)?;
        write_string(&mut buf, _comment.as_bytes())?;
        stream.write_all(&buf).map_err(|e| SshError::Internal(e.to_string()))?;
        read_status(stream)
    }

    pub fn remove_identity(&mut self, _public_key_der: &[u8]) -> Result<(), SshError> {
        let stream = self.stream.as_mut().ok_or(SshError::AgentUnavailable)?;
        let mut buf = Vec::new();
        write_u8(&mut buf, SSH_AGENTC_REMOVE_IDENTITY)?;
        write_string(&mut buf, _public_key_der)?;
        stream.write_all(&buf).map_err(|e| SshError::Internal(e.to_string()))?;
        read_status(stream)
    }

    pub fn remove_all_identities(&mut self) -> Result<(), SshError> {
        let stream = self.stream.as_mut().ok_or(SshError::AgentUnavailable)?;
        write_u8(stream, SSH_AGENTC_REMOVE_ALL_IDENTITIES)?;
        read_status(stream)
    }

    pub fn sign(
        &mut self,
        _public_key_der: &[u8],
        _data: &[u8],
    ) -> Result<AgentSignature, SshError> {
        Err(SshError::Internal("Assinatura via agente não implementada.".to_string()))
    }
}

impl Drop for SshAgentClient {
    fn drop(&mut self) {
        let _ = self.stream.take();
    }
}

/// Caminho do socket do agente SSH por plataforma.
pub(crate) fn socket_path() -> Option<String> {
    std::env::var("SSH_AUTH_SOCK").ok().filter(|s| !s.is_empty())
}

fn connect_stream(path: &Path) -> Result<Box<dyn IoStream>, std::io::Error> {
    #[cfg(unix)]
    {
        use std::os::unix::net::UnixStream;
        let stream = UnixStream::connect(path)
            .and_then(|s| {
                s.set_read_timeout(Some(Duration::from_secs(10)))?;
                s.set_write_timeout(Some(Duration::from_secs(10)))?;
                Ok(s)
            })?;
        Ok(Box::new(stream))
    }
    #[cfg(not(unix))]
    {
        let _ = path;
        Err(std::io::Error::new(
            std::io::ErrorKind::Unsupported,
            "Socket do agente SSH não suportado nesta plataforma.",
        ))
    }
}

fn read_response(stream: &mut dyn IoStream) -> Result<Vec<u8>, SshError> {
    let mut header = [0u8; 4];
    stream.read_exact(&mut header).map_err(|e| SshError::Internal(e.to_string()))?;
    let len = u32::from_be_bytes([header[0], header[1], header[2], header[3]]) as usize;
    let mut body = vec![0u8; len.saturating_sub(4)];
    stream.read_exact(&mut body).map_err(|e| SshError::Internal(e.to_string()))?;
    let mut full = header.to_vec();
    full.extend_from_slice(&body);
    Ok(full)
}

fn read_status(stream: &mut dyn IoStream) -> Result<(), SshError> {
    let resp = read_response(stream)?;
    if resp.is_empty() || resp[0] != SSH_AGENT_SUCCESS {
        return Err(SshError::Internal("Agente retornou falha.".to_string()));
    }
    Ok(())
}

fn read_u32(buf: &[u8], pos: &mut usize) -> Result<u32, SshError> {
    if *pos + 4 > buf.len() {
        return Err(SshError::Internal("Buffer truncado.".to_string()));
    }
    let v = u32::from_be_bytes([buf[*pos], buf[*pos + 1], buf[*pos + 2], buf[*pos + 3]]);
    *pos += 4;
    Ok(v)
}

fn read_string(buf: &[u8], pos: &mut usize) -> Result<String, SshError> {
    let len = read_u32(buf, pos)? as usize;
    if *pos + len > buf.len() {
        return Err(SshError::Internal("String truncada.".to_string()));
    }
    let s = String::from_utf8_lossy(&buf[*pos..*pos + len]).to_string();
    *pos += len;
    Ok(s)
}

fn write_u8<W: Write>(w: &mut W, v: u8) -> Result<(), SshError> {
    w.write_all(&[v]).map_err(|e| SshError::Internal(e.to_string()))
}

fn write_u32<W: Write>(w: &mut W, v: u32) -> Result<(), SshError> {
    w.write_all(&v.to_be_bytes()).map_err(|e| SshError::Internal(e.to_string()))
}

fn write_string<W: Write>(w: &mut W, v: &[u8]) -> Result<(), SshError> {
    write_u32(w, v.len() as u32)?;
    w.write_all(v).map_err(|e| SshError::Internal(e.to_string()))
}

impl From<std::io::Error> for SshError {
    fn from(e: std::io::Error) -> SshError {
        SshError::Internal(e.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_write_read_string_roundtrip() {
        let mut buf = Vec::new();
        write_string(&mut buf, b"hello").unwrap();
        write_string(&mut buf, b"world").unwrap();
        let mut pos = 0;
        let s1 = read_string(&buf, &mut pos).unwrap();
        let s2 = read_string(&buf, &mut pos).unwrap();
        assert_eq!(s1, "hello");
        assert_eq!(s2, "world");
    }
}
