//! KeyPassXD — ponto de entrada do backend Tauri.
//!
//! Comandos expostos ao frontend são mínimos e validados; toda operação
//! sensível (criptografia, KDBX, gerador, TOTP, backup) acontece aqui.

pub mod backup;
pub mod clipboard_cmd;
pub mod crypto;
pub mod dto;
pub mod entries;
pub mod generator;
#[cfg(feature = "phase-1")]
pub mod integrations;
pub mod quick_unlock;
pub mod reports;
pub mod secret;
pub mod secret_manager;
pub mod state;
pub mod totp_cmd;
pub mod vault;
#[cfg(feature = "phase-2")]
pub mod auto_type;
#[cfg(feature = "phase-3")]
pub mod import_export;
#[cfg(feature = "phase-3")]
pub mod sync;

use tauri::Manager;

use state::{load_settings, AppState};

/// Impede a geração de core dumps com o conteúdo do processo (cofre em
/// memória) no Linux. Falha silenciosa é aceitável (ex.: já sem permissão).
#[cfg(target_os = "linux")]
fn disable_core_dumps() {
    unsafe {
        libc::prctl(libc::PR_SET_DUMPABLE, 0);
    }
}

#[cfg(not(target_os = "linux"))]
fn disable_core_dumps() {}

fn show_main_window(app: &tauri::AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
}

/// Salva a sessão se houver alterações pendentes e autosave estiver ligado.
/// Usado ao sair pelo tray e ao fechar a janela sem tray.
fn save_if_dirty(app: &tauri::AppHandle) {
    let settings = load_settings(app);
    let state = app.state::<AppState>();
    let _ = state.with_session(|session| {
        if session.dirty && !session.is_locked() && settings.autosave {
            let _ = vault::save_session(session, settings.backup_before_save);
        }
        Ok::<(), String>(())
    });
}

fn setup_tray(app: &tauri::AppHandle) -> Result<(), Box<dyn std::error::Error>> {
    use tauri::{
        menu::{Menu, MenuItem},
        tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    };

    let show = MenuItem::with_id(app, "show", "Abrir KeyPassXD", true, None::<&str>)?;
    let lock = MenuItem::with_id(app, "lock", "Bloquear cofre", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Sair", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&show, &lock, &quit])?;

    let mut builder = TrayIconBuilder::with_id("main-tray")
        .tooltip("KeyPassXD — cofre local")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id.as_ref() {
            "show" => show_main_window(app),
            "lock" => {
                // Quem bloqueia é o frontend (salva se dirty, limpa o estado
                // da UI e mostra a tela de bloqueio). Aqui só sinalizamos.
                use tauri::Emitter;
                let _ = app.emit("kpx:request-lock", ());
                show_main_window(app);
            }
            "quit" => {
                save_if_dirty(app);
                app.exit(0);
            }
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                show_main_window(tray.app_handle());
            }
        });
    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    }
    builder.build(app)?;
    Ok(())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    disable_core_dumps();
    let mut builder = tauri::Builder::default()
        // Instância única: a segunda abertura só foca a janela existente —
        // nunca dois processos com o mesmo .kdbx em memória.
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            show_main_window(app);
        }))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_clipboard_manager::init())
        .manage(AppState::default())
        .manage(crate::secret_manager::SecretManager::default())
        .manage(crate::secret_manager::ClipboardSecretRegistry::default());

    #[cfg(feature = "phase-1")]
    {
        builder = builder.manage(crate::integrations::commands::IntegrationsState::default());
    }

    #[cfg(feature = "phase-2")]
    {
        builder = builder.manage(crate::auto_type::commands::AutoTypeState::default());
    }

    // Ao fechar/minimizar a janela: salvar se necessário e bloquear
    // conforme as configurações de segurança.
    builder = builder.setup(|app| {
        // Sem bandeja do sistema o app apenas roda sem tray (nunca impede a abertura).
        let _ = setup_tray(app.handle());
        if let Some(window) = app.get_webview_window("main") {
            let handle = app.handle().clone();
            window.on_window_event(move |event| {
                let settings = load_settings(&handle);
                match event {
                    tauri::WindowEvent::CloseRequested { api, .. } => {
                        if settings.close_to_tray {
                            api.prevent_close();
                            if let Some(w) = handle.get_webview_window("main") {
                                let _ = w.hide();
                            }
                            return;
                        }
                        save_if_dirty(&handle);
                    }
                    tauri::WindowEvent::Resized(_) => {
                        // Sem ação: mantido para extensões futuras de layout.
                    }
                    _ => {}
                }
            });
        }
        Ok(())
    });

    #[cfg(all(not(feature = "phase-1"), not(feature = "phase-2")))]
    {
        builder = builder.invoke_handler(tauri::generate_handler![
            state::settings_get,
            state::settings_update,
            clipboard_cmd::copy_secret,
            clipboard_cmd::clear_clipboard_if_mine,
            vault::get_app_info,
            vault::get_diagnostics,
            quick_unlock::quick_unlock_status,
            quick_unlock::quick_unlock_set,
            quick_unlock::quick_unlock_remove,
            quick_unlock::quick_unlock_unlock,
            vault::vault_create,
            vault::vault_open,
            vault::vault_lock,
            vault::vault_list_open,
            vault::vault_switch_active,
            vault::vault_close_vault,
            vault::vault_lock_vault,
            vault::vault_unlock_vault,
            vault::vault_is_path_open,
            vault::vault_unlock,
            vault::vault_close,
            vault::vault_save,
            vault::vault_reload,
            vault::vault_info,
            vault::vault_stats,
            vault::vault_change_credentials,
            vault::vault_probe_file,
            vault::vaults_ensure_dir,
            vault::vault_list,
            vault::vault_kdf_benchmark,
            vault::vault_update_kdf,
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
            entries::attachment_content,
            entries::group_create,
            entries::group_update,
            entries::group_delete,
            entries::group_move,
            entries::group_duplicate,
            entries::search_entries,
            generator::generator_password,
            generator::generator_passphrase,
            generator::generator_pronounceable,
            generator::password_strength,
            totp_cmd::totp_get,
            totp_cmd::totp_set,
            totp_cmd::totp_remove,
            totp_cmd::totp_qr,
            totp_cmd::qr_svg,
            totp_cmd::entry_otp,
            crypto::crypto_phrase_status,
            crypto::entry_crypto_secret,
            reports::reports_get,
            backup::backup_create,
            backup::backup_history_list,
            backup::restore_backup,
            backup::export_csv,
            backup::export_xml,
            backup::export_kdbx,
            backup::import_csv,
            backup::import_xml,
            backup::import_kdbx,
            secret::commands::secret_lock_all,
            secret::commands::secret_unlock_vault,
            secret::commands::secret_cleanup_clipboard,
            secret::commands::secret_security_status,
            secret::commands::secret_recent_events,
            secret::commands::secret_auto_lock_status,
            secret::commands::secret_record_clipboard_copy,
            secret::commands::secret_clipboard_default_clear_secs,
        ]);
    }

    #[cfg(all(feature = "phase-1", not(feature = "phase-2")))]
    {
        builder = builder.invoke_handler(tauri::generate_handler![
            state::settings_get,
            state::settings_update,
            clipboard_cmd::copy_secret,
            clipboard_cmd::clear_clipboard_if_mine,
            vault::get_app_info,
            vault::get_diagnostics,
            quick_unlock::quick_unlock_status,
            quick_unlock::quick_unlock_set,
            quick_unlock::quick_unlock_remove,
            quick_unlock::quick_unlock_unlock,
            vault::vault_create,
            vault::vault_open,
            vault::vault_lock,
            vault::vault_list_open,
            vault::vault_switch_active,
            vault::vault_close_vault,
            vault::vault_lock_vault,
            vault::vault_unlock_vault,
            vault::vault_is_path_open,
            vault::vault_unlock,
            vault::vault_close,
            vault::vault_save,
            vault::vault_reload,
            vault::vault_info,
            vault::vault_stats,
            vault::vault_change_credentials,
            vault::vault_probe_file,
            vault::vaults_ensure_dir,
            vault::vault_list,
            vault::vault_kdf_benchmark,
            vault::vault_update_kdf,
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
            entries::attachment_content,
            entries::group_create,
            entries::group_update,
            entries::group_delete,
            entries::group_move,
            entries::group_duplicate,
            entries::search_entries,
            generator::generator_password,
            generator::generator_passphrase,
            generator::generator_pronounceable,
            generator::password_strength,
            totp_cmd::totp_get,
            totp_cmd::totp_set,
            totp_cmd::totp_remove,
            totp_cmd::totp_qr,
            totp_cmd::qr_svg,
            totp_cmd::entry_otp,
            crypto::crypto_phrase_status,
            crypto::entry_crypto_secret,
            reports::reports_get,
            backup::backup_create,
            backup::backup_history_list,
            backup::restore_backup,
            backup::export_csv,
            backup::export_xml,
            backup::export_kdbx,
            backup::import_csv,
            backup::import_xml,
            backup::import_kdbx,
            integrations::commands::ssh_status,
            integrations::commands::ssh_enable,
            integrations::commands::ssh_disable,
            integrations::commands::ssh_list_agent_identities,
            integrations::commands::ssh_import_key,
            integrations::commands::ssh_generate_key,
            integrations::commands::ssh_policy_get,
            integrations::commands::ssh_policy_set,
            integrations::commands::ssh_load_key,
            integrations::commands::ssh_unload_key,
            integrations::commands::ssh_unload_all,
            integrations::commands::secret_service_status,
            integrations::commands::secret_service_start,
            integrations::commands::secret_service_stop,
            integrations::commands::secret_service_set_vault_locked,
            integrations::commands::hardware_keys_status,
            integrations::commands::hardware_keys_detect,
            integrations::commands::hardware_keys_configure_yubikey,
            integrations::commands::hardware_keys_configure_onlykey,
            integrations::commands::hardware_keys_clear_configured,
            integrations::commands::hardware_keys_test,
            integrations::commands::hardware_keys_recovery_info,
            secret::commands::secret_lock_all,
            secret::commands::secret_unlock_vault,
            secret::commands::secret_cleanup_clipboard,
            secret::commands::secret_security_status,
            secret::commands::secret_recent_events,
            secret::commands::secret_auto_lock_status,
            secret::commands::secret_record_clipboard_copy,
            secret::commands::secret_clipboard_default_clear_secs,
        ]);
    }

    #[cfg(all(feature = "phase-2", not(feature = "phase-1")))]
    {
        builder = builder.invoke_handler(tauri::generate_handler![
            state::settings_get,
            state::settings_update,
            clipboard_cmd::copy_secret,
            clipboard_cmd::clear_clipboard_if_mine,
            vault::get_app_info,
            vault::get_diagnostics,
            quick_unlock::quick_unlock_status,
            quick_unlock::quick_unlock_set,
            quick_unlock::quick_unlock_remove,
            quick_unlock::quick_unlock_unlock,
            vault::vault_create,
            vault::vault_open,
            vault::vault_lock,
            vault::vault_list_open,
            vault::vault_switch_active,
            vault::vault_close_vault,
            vault::vault_lock_vault,
            vault::vault_unlock_vault,
            vault::vault_is_path_open,
            vault::vault_unlock,
            vault::vault_close,
            vault::vault_save,
            vault::vault_reload,
            vault::vault_info,
            vault::vault_stats,
            vault::vault_change_credentials,
            vault::vault_probe_file,
            vault::vaults_ensure_dir,
            vault::vault_list,
            vault::vault_kdf_benchmark,
            vault::vault_update_kdf,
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
            entries::attachment_content,
            entries::group_create,
            entries::group_update,
            entries::group_delete,
            entries::group_move,
            entries::group_duplicate,
            entries::search_entries,
            generator::generator_password,
            generator::generator_passphrase,
            generator::generator_pronounceable,
            generator::password_strength,
            totp_cmd::totp_get,
            totp_cmd::totp_set,
            totp_cmd::totp_remove,
            totp_cmd::totp_qr,
            totp_cmd::qr_svg,
            totp_cmd::entry_otp,
            crypto::crypto_phrase_status,
            crypto::entry_crypto_secret,
            reports::reports_get,
            backup::backup_create,
            backup::backup_history_list,
            backup::restore_backup,
            backup::export_csv,
            backup::export_xml,
            backup::export_kdbx,
            backup::import_csv,
            backup::import_xml,
            backup::import_kdbx,
            auto_type::commands::auto_type_status,
            auto_type::commands::auto_type_set_enabled,
            auto_type::commands::auto_type_detect_environment,
            auto_type::commands::auto_type_get_active_window,
            auto_type::commands::auto_type_match,
            auto_type::commands::auto_type_execute,
            auto_type::commands::auto_type_get_default_sequence,
            auto_type::commands::auto_type_set_default_sequence,
            auto_type::commands::auto_type_get_execution_delay_ms,
            auto_type::commands::auto_type_set_execution_delay_ms,
            auto_type::commands::auto_type_get_require_confirmation,
            auto_type::commands::auto_type_set_require_confirmation,
            auto_type::commands::auto_type_get_match_rules,
            auto_type::commands::auto_type_set_match_rule,
            auto_type::commands::auto_type_remove_match_rule,
            auto_type::commands::auto_type_get_app_policies,
            auto_type::commands::auto_type_set_app_policy,
            auto_type::commands::auto_type_remove_app_policy,
            auto_type::commands::auto_type_evaluate_policy,
            auto_type::commands::auto_type_get_history,
            auto_type::commands::auto_type_clear_history,
            auto_type::commands::auto_type_set_history_enabled,
            auto_type::commands::auto_type_parse_sequence,
            secret::commands::secret_lock_all,
            secret::commands::secret_unlock_vault,
            secret::commands::secret_cleanup_clipboard,
            secret::commands::secret_security_status,
            secret::commands::secret_recent_events,
            secret::commands::secret_auto_lock_status,
            secret::commands::secret_record_clipboard_copy,
            secret::commands::secret_clipboard_default_clear_secs,
        ]);
    }

    #[cfg(all(feature = "phase-1", feature = "phase-2"))]
    {
        builder = builder.invoke_handler(tauri::generate_handler![
            state::settings_get,
            state::settings_update,
            clipboard_cmd::copy_secret,
            clipboard_cmd::clear_clipboard_if_mine,
            vault::get_app_info,
            vault::get_diagnostics,
            quick_unlock::quick_unlock_status,
            quick_unlock::quick_unlock_set,
            quick_unlock::quick_unlock_remove,
            quick_unlock::quick_unlock_unlock,
            vault::vault_create,
            vault::vault_open,
            vault::vault_lock,
            vault::vault_list_open,
            vault::vault_switch_active,
            vault::vault_close_vault,
            vault::vault_lock_vault,
            vault::vault_unlock_vault,
            vault::vault_is_path_open,
            vault::vault_unlock,
            vault::vault_close,
            vault::vault_save,
            vault::vault_reload,
            vault::vault_info,
            vault::vault_stats,
            vault::vault_change_credentials,
            vault::vault_probe_file,
            vault::vaults_ensure_dir,
            vault::vault_list,
            vault::vault_kdf_benchmark,
            vault::vault_update_kdf,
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
            entries::attachment_content,
            entries::group_create,
            entries::group_update,
            entries::group_delete,
            entries::group_move,
            entries::group_duplicate,
            entries::search_entries,
            generator::generator_password,
            generator::generator_passphrase,
            generator::generator_pronounceable,
            generator::password_strength,
            totp_cmd::totp_get,
            totp_cmd::totp_set,
            totp_cmd::totp_remove,
            totp_cmd::totp_qr,
            totp_cmd::qr_svg,
            totp_cmd::entry_otp,
            crypto::crypto_phrase_status,
            crypto::entry_crypto_secret,
            reports::reports_get,
            backup::backup_create,
            backup::backup_history_list,
            backup::restore_backup,
            backup::export_csv,
            backup::export_xml,
            backup::export_kdbx,
            backup::import_csv,
            backup::import_xml,
            backup::import_kdbx,
            integrations::commands::ssh_status,
            integrations::commands::ssh_enable,
            integrations::commands::ssh_disable,
            integrations::commands::ssh_list_agent_identities,
            integrations::commands::ssh_import_key,
            integrations::commands::ssh_generate_key,
            integrations::commands::ssh_policy_get,
            integrations::commands::ssh_policy_set,
            integrations::commands::ssh_load_key,
            integrations::commands::ssh_unload_key,
            integrations::commands::ssh_unload_all,
            integrations::commands::secret_service_status,
            integrations::commands::secret_service_start,
            integrations::commands::secret_service_stop,
            integrations::commands::secret_service_set_vault_locked,
            integrations::commands::hardware_keys_status,
            integrations::commands::hardware_keys_detect,
            integrations::commands::hardware_keys_configure_yubikey,
            integrations::commands::hardware_keys_configure_onlykey,
            integrations::commands::hardware_keys_clear_configured,
            integrations::commands::hardware_keys_test,
            integrations::commands::hardware_keys_recovery_info,
            auto_type::commands::auto_type_status,
            auto_type::commands::auto_type_set_enabled,
            auto_type::commands::auto_type_detect_environment,
            auto_type::commands::auto_type_get_active_window,
            auto_type::commands::auto_type_match,
            auto_type::commands::auto_type_execute,
            auto_type::commands::auto_type_get_default_sequence,
            auto_type::commands::auto_type_set_default_sequence,
            auto_type::commands::auto_type_get_execution_delay_ms,
            auto_type::commands::auto_type_set_execution_delay_ms,
            auto_type::commands::auto_type_get_require_confirmation,
            auto_type::commands::auto_type_set_require_confirmation,
            auto_type::commands::auto_type_get_match_rules,
            auto_type::commands::auto_type_set_match_rule,
            auto_type::commands::auto_type_remove_match_rule,
            auto_type::commands::auto_type_get_app_policies,
            auto_type::commands::auto_type_set_app_policy,
            auto_type::commands::auto_type_remove_app_policy,
            auto_type::commands::auto_type_evaluate_policy,
            auto_type::commands::auto_type_get_history,
            auto_type::commands::auto_type_clear_history,
            auto_type::commands::auto_type_set_history_enabled,
            auto_type::commands::auto_type_parse_sequence,
            secret::commands::secret_lock_all,
            secret::commands::secret_unlock_vault,
            secret::commands::secret_cleanup_clipboard,
            secret::commands::secret_security_status,
            secret::commands::secret_recent_events,
            secret::commands::secret_auto_lock_status,
            secret::commands::secret_record_clipboard_copy,
            secret::commands::secret_clipboard_default_clear_secs,
        ]);
    }

    #[cfg(feature = "phase-3")]
    {
        builder = builder.invoke_handler(tauri::generate_handler![
            import_export::commands::import_export_list_import_formats,
            import_export::commands::import_export_detect_format,
            import_export::commands::import_export_parse,
            import_export::commands::import_export_list_export_formats,
            import_export::commands::import_export_export,
            import_export::commands::import_export_validate,
            import_export::commands::import_export_find_duplicates,
            import_export::commands::sync_compare_databases,
            import_export::commands::sync_merge_with_conflicts,
            import_export::commands::sync_resolve_conflict,
        ]);
    }

    builder
        .run(tauri::generate_context!())
        .expect("KeyPassXD: falha ao iniciar o aplicativo");
}
