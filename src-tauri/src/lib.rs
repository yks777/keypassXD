//! KeyPassXD — ponto de entrada do backend Tauri.
//!
//! Comandos expostos ao frontend são mínimos e validados; toda operação
//! sensível (criptografia, KDBX, gerador, TOTP, backup) acontece aqui.

pub mod backup;
pub mod crypto;
pub mod dto;
pub mod entries;
pub mod generator;
pub mod reports;
pub mod state;
pub mod totp_cmd;
pub mod vault;

mod clipboard_cmd;

use tauri::Manager;

use state::{load_settings, AppState};

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_clipboard_manager::init())
        .manage(AppState::default())
        .setup(|app| {
            // Ao fechar/minimizar a janela: salvar se necessário e bloquear
            // conforme as configurações de segurança.
            if let Some(window) = app.get_webview_window("main") {
                let handle = app.handle().clone();
                window.on_window_event(move |event| {
                    let settings = load_settings(&handle);
                    let state = handle.state::<AppState>();
                    match event {
                        tauri::WindowEvent::CloseRequested { .. } => {
                            let mut guard = match state.session.lock() {
                                Ok(g) => g,
                                Err(_) => return,
                            };
                            if let Some(session) = guard.as_mut() {
                                if session.dirty && !session.is_locked() && settings.autosave {
                                    let _ = vault::save_session(
                                        session,
                                        settings.backup_before_save,
                                    );
                                }
                            }
                        }
                        tauri::WindowEvent::Resized(_) => {
                            // Sem ação: mantido para extensões futuras de layout.
                        }
                        _ => {}
                    }
                });
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            // Estado / configurações
            state::settings_get,
            state::settings_update,
            clipboard_cmd::copy_secret,
            vault::get_app_info,
            // Cofre
            vault::vault_create,
            vault::vault_open,
            vault::vault_lock,
            vault::vault_unlock,
            vault::vault_close,
            vault::vault_save,
            vault::vault_info,
            vault::vault_stats,
            vault::vault_change_credentials,
            vault::vault_probe_file,
            vault::vaults_ensure_dir,
            vault::vault_list,
            // Entradas e grupos
            entries::entries_tree,
            entries::entry_detail,
            entries::entry_password,
            entries::entry_create,
            entries::entry_update,
            entries::entry_delete,
            entries::entry_duplicate,
            entries::entry_move,
            entries::entry_set_favorite,
            entries::entry_history,
            entries::entry_history_detail,
            entries::entry_restore_history,
            entries::entry_delete_history,
            entries::attachment_add,
            entries::attachment_remove,
            entries::attachment_save_to,
            entries::group_create,
            entries::group_update,
            entries::group_delete,
            entries::group_move,
            entries::group_duplicate,
            entries::search_entries,
            // Gerador
            generator::generator_password,
            generator::generator_passphrase,
            generator::generator_pronounceable,
            generator::password_strength,
            // TOTP
            totp_cmd::totp_get,
            totp_cmd::totp_set,
            totp_cmd::totp_remove,
            totp_cmd::totp_qr,
            // Carteiras crypto (frase BIP39 sob demanda)
            crypto::crypto_phrase_status,
            crypto::entry_crypto_secret,
            // Relatórios
            reports::reports_get,
            // Backup / importação / exportação
            backup::backup_create,
            backup::backup_history_list,
            backup::restore_backup,
            backup::export_csv,
            backup::export_xml,
            backup::export_kdbx,
            backup::import_csv,
            backup::import_xml,
            backup::import_kdbx,
        ])
        .run(tauri::generate_context!())
        .expect("KeyPassXD: falha ao iniciar o aplicativo");
}
