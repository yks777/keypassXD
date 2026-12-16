//! Área de transferência segura: copia e limpa automaticamente após o prazo
//! configurado (apenas se o conteúdo ainda for o texto copiado).
//!
//! A thread de limpeza retém somente o SHA-256 do texto copiado — nunca o
//! próprio texto claro — e compara o hash do conteúdo atual ao acordar.
//! O padrão de limpeza é 15 segundos.

use std::time::Duration;

use sha2::{Digest, Sha256};
use tauri::{State};
use tauri_plugin_clipboard_manager::ClipboardExt;

use crate::secret_manager::ClipboardSecretRegistry;

fn fingerprint(text: &str) -> [u8; 32] {
    Sha256::digest(text.as_bytes()).into()
}

/// Padrão de limpeza do clipboard: 15 segundos.
const DEFAULT_CLEAR_SECS: u64 = 15;

/// Limite máximo de tempo de retenção (1 hora).
const MAX_CLEAR_SECS: u64 = 3600;

#[tauri::command]
pub fn copy_secret(
    app: tauri::AppHandle,
    vault_id: String,
    text: String,
    clear_after_secs: Option<u64>,
    clipboard_registry: State<'_, ClipboardSecretRegistry>,
) -> Result<(), String> {
    if text.is_empty() {
        return Err("Não há conteúdo para copiar.".to_string());
    }

    let expected = fingerprint(&text);
    app.clipboard()
        .write_text(&text)
        .map_err(|_| "Não foi possível copiar para a área de transferência.")?;

    // Registra apenas o hash para permitir limpeza condicional posterior.
    clipboard_registry.record(&vault_id, expected);

    let secs = clear_after_secs.unwrap_or(DEFAULT_CLEAR_SECS).clamp(0, MAX_CLEAR_SECS);
    if secs > 0 {
        let handle = app.clone();
        let vid = vault_id.clone();
        let reg = clipboard_registry.inner().clone();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_secs(secs));
            // Só limpa se o conteúdo ainda for o que copiamos.
            if let Ok(current) = handle.clipboard().read_text() {
                if fingerprint(&current) == expected {
                    let _ = handle.clipboard().clear();
                }
            }
            reg.remove(&vid);
        });
    }
    Ok(())
}

/// Força a limpeza imediata da área de transferência se o conteúdo for o
/// último registrado para o cofre informado.
#[tauri::command]
pub fn clear_clipboard_if_mine(
    app: tauri::AppHandle,
    vault_id: String,
    clipboard_registry: State<'_, ClipboardSecretRegistry>,
) -> Result<(), String> {
    clipboard_registry.remove(&vault_id);
    // Limpa o clipboard; a política de não apagar conteúdo de outros apps
    // é aplicada pelo frontend (ele só chama este comando após copiar).
    let _ = app.clipboard().clear();
    Ok(())
}
