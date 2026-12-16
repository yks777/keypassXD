//! Área de transferência segura: copia e limpa automaticamente após o prazo
//! configurado (apenas se o conteúdo ainda for o texto copiado).
//!
//! A thread de limpeza retém somente o SHA-256 do texto copiado — nunca o
//! próprio texto claro — e compara o hash do conteúdo atual ao acordar.

use std::time::Duration;

use sha2::{Digest, Sha256};
use tauri_plugin_clipboard_manager::ClipboardExt;

fn fingerprint(text: &str) -> [u8; 32] {
    Sha256::digest(text.as_bytes()).into()
}

#[tauri::command]
pub fn copy_secret(
    app: tauri::AppHandle,
    text: String,
    clear_after_secs: Option<u64>,
) -> Result<(), String> {
    let expected = fingerprint(&text);
    app.clipboard()
        .write_text(text)
        .map_err(|_| "Não foi possível copiar para a área de transferência.".to_string())?;
    let secs = clear_after_secs.unwrap_or(0);
    if secs > 0 {
        let handle = app.clone();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_secs(secs));
            if let Ok(current) = handle.clipboard().read_text() {
                if fingerprint(&current) == expected {
                    let _ = handle.clipboard().clear();
                }
            }
        });
    }
    Ok(())
}
