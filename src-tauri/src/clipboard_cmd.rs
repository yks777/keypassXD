//! Área de transferência segura: copia e limpa automaticamente após o prazo
//! configurado (apenas se o conteúdo ainda for o texto copiado).

use std::time::Duration;

use tauri_plugin_clipboard_manager::ClipboardExt;

#[tauri::command]
pub fn copy_secret(
    app: tauri::AppHandle,
    text: String,
    clear_after_secs: Option<u64>,
) -> Result<(), String> {
    app.clipboard()
        .write_text(text.clone())
        .map_err(|_| "Não foi possível copiar para a área de transferência.".to_string())?;
    let secs = clear_after_secs.unwrap_or(0);
    if secs > 0 {
        let handle = app.clone();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_secs(secs));
            if let Ok(current) = handle.clipboard().read_text() {
                if current == text {
                    let _ = handle.clipboard().clear();
                }
            }
        });
    }
    Ok(())
}
