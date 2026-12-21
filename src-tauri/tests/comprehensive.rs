//! Testes de integração abrangentes — Fase 6 QA.
//! Usam apenas funções públicas de `keypassxd_lib` que não requerem
//! runtime Tauri (salvar/abrir banco, gerador, TOTP, relatórios, backup,
//! clipboard registry, sanitização de settings).

use std::path::PathBuf;

use keypassxd_lib::state::{AppState, KeyMaterial, Settings, VaultSession};
use keypassxd_lib::vault;
use keypassxd_lib::secret_manager::ClipboardSecretRegistry;
use keypassxd_lib::entries;
use keypassxd_lib::generator;
use keypassxd_lib::dto;
use keypassxd_lib::reports;
use keypassxd_lib::backup;
use keepass::db::fields;
use keepass::{Database};
use sha2::{Digest, Sha256};

fn temp_path(tag: &str) -> PathBuf {
    let mut p = std::env::temp_dir();
    p.push(format!(
        "keypassxd-test-phase6-{}-{}.kdbx",
        tag,
        std::process::id()
    ));
    let _ = std::fs::remove_file(&p);
    p
}

fn material(password: &str) -> KeyMaterial {
    vault::build_key_material(password, None).expect("material")
}

fn new_session(path: PathBuf, password: &str) -> VaultSession {
    let config = vault::build_config_for_new_vault(
        "argon2id", "aes256", 16, 3, 2, 1000,
    ).expect("config");
    let mut db = Database::with_config(config);
    db.meta.database_name = Some("Teste".to_string());
    {
        let mut root = db.root_mut();
        let mut group = root.add_group();
        group.name = "Internet".to_string();
        let mut e = group.add_entry();
        e.set_unprotected(fields::TITLE, "Exemplo");
        e.set_unprotected(fields::USERNAME, "usuario");
        e.set_protected(fields::PASSWORD, "senha-teste");
    }
    VaultSession {
        id: "test".to_string(),
        path,
        key: material(password),
        db: Some(db),
        dirty: true,
        last_saved: None,
        file_fingerprint: None,
        quick_failures: 0,
        keyfile_path: None,
        keyfile_fingerprint: None,
    }
}

// ---------------------------------------------------------------------------
// Clipboard registry
// ---------------------------------------------------------------------------

#[test]
fn clipboard_registry_record_get_remove() {
    let reg = ClipboardSecretRegistry::new();
    let hash = Sha256::digest(b"senha-secreta").into();

    assert!(reg.get("vault-1").is_none());
    reg.record("vault-1", hash);
    assert_eq!(reg.get("vault-1"), Some(hash));
    let hash2 = Sha256::digest(b"outra-senha").into();
    reg.record("vault-1", hash2);
    assert_eq!(reg.get("vault-1"), Some(hash2));
    reg.record("vault-2", hash);
    assert_eq!(reg.get("vault-2"), Some(hash));
    assert_eq!(reg.get("vault-1"), Some(hash2));
    reg.remove("vault-1");
    assert!(reg.get("vault-1").is_none());
    assert_eq!(reg.get("vault-2"), Some(hash));
    reg.clear_all();
    assert!(reg.get("vault-2").is_none());
}

// ---------------------------------------------------------------------------
// Settings sanitization
// ---------------------------------------------------------------------------

#[test]
fn settings_sanitization_clamps_values() {
    let s = keypassxd_lib::state::Settings {
        auto_lock_minutes: 99999,
        clipboard_clear_seconds: 99999,
        backup_auto_freq_hours: 99999,
        backup_auto_max: 99999,
        ui_scale: "200".to_string(),
        theme: "invalido".to_string(),
        backup_history: (0..150).map(|i| {
            keypassxd_lib::state::BackupRecord {
                path: format!("/tmp/{}.kdbx", i),
                created_at: "2026-01-01".to_string(),
                size: 100,
                kind: "manual".to_string(),
            }
        }).collect(),
        backup_dir: Some("   ".to_string()),
        vaults_dir: Some("   ".to_string()),
        ..Default::default()
    };

    let s = s.sanitized();
    assert!(s.auto_lock_minutes <= 24 * 60);
    assert!(s.clipboard_clear_seconds <= 3600);
    assert_eq!(s.backup_auto_freq_hours, 24);
    assert_eq!(s.backup_auto_max, 100);
    assert_eq!(s.ui_scale, "100");
    assert_eq!(s.theme, "dark");
    assert!(s.backup_history.len() <= 100);
    assert!(s.backup_dir.is_none());
    assert!(s.vaults_dir.is_none());
}

#[test]
fn settings_defaults_are_safe() {
    let s = Settings::default();
    assert_eq!(s.auto_lock_minutes, 5);
    assert_eq!(s.clipboard_clear_seconds, 30);
    assert!(s.autosave);
    assert!(s.hide_passwords_default);
    assert!(s.backup_before_save);
    assert_eq!(s.theme, "dark");
    assert!(!s.ssh_agent_enabled);
    assert!(!s.secret_service_enabled);
    assert!(!s.hardware_keys_enabled);
}

// ---------------------------------------------------------------------------
// Vault fingerprint / external change
// ---------------------------------------------------------------------------

#[test]
fn save_session_records_fingerprint() {
    let path = temp_path("fingerprint");
    let mut session = new_session(path.clone(), "correta-123");
    vault::save_session(&mut session, false).expect("salvar");
    assert!(session.file_fingerprint.is_some());
    assert!(!session.dirty);
    let _ = std::fs::remove_file(&path);
}

#[test]
fn external_change_detected_on_save() {
    let path = temp_path("extchange2");
    let mut session = new_session(path.clone(), "correta-123");
    vault::save_session(&mut session, false).expect("primeiro salvamento");

    std::fs::write(&path, b"conteudo alterado externamente").expect("escrita externa");
    session.dirty = true;

    let err = vault::save_session(&mut session, false)
        .expect_err("salvamento deve ser recusado após alteração externa");
    assert!(
        err.starts_with(vault::EXTERNAL_CHANGE_PREFIX),
        "erro com código EXTERNAL_CHANGE: {err}"
    );
    assert_eq!(
        std::fs::read(&path).expect("ler arquivo"),
        b"conteudo alterado externamente"
    );
    let _ = std::fs::remove_file(&path);
}

#[test]
fn fingerprint_matches_after_reload() {
    let path = temp_path("fpreload");
    let mut session = new_session(path.clone(), "correta-123");
    vault::save_session(&mut session, false).expect("salvar");
    let fp1 = session.file_fingerprint.clone();

    let bytes = std::fs::read(&path).expect("ler arquivo");
    let fp2 = format!("{:x}", Sha256::digest(&bytes));
    assert_eq!(fp1.as_deref(), Some(fp2.as_str()));
    let _ = std::fs::remove_file(&path);
}

// ---------------------------------------------------------------------------
// Backup / restore integrity
// ---------------------------------------------------------------------------

#[test]
fn backup_restore_tampered_data_rejected() {
    let path = temp_path("restoretampered");
    let mut session = new_session(path.clone(), "correta-123");
    vault::save_session(&mut session, false).expect("salvar original");

    let valid_bytes = std::fs::read(&path).expect("ler backup válido");
    let mut tampered = valid_bytes.clone();
    let mid = tampered.len() / 2;
    tampered[mid] ^= 0xFF;

    let err = backup::restore_backup_bytes(&mut session, &tampered)
        .expect_err("restore com dados corrompidos deve falhar");
    assert!(
        err.contains("Nada foi alterado") || err.contains("corromp") || err.contains("inválid"),
        "erro claro esperado, obtido: {err}"
    );
    assert_eq!(
        std::fs::read(&path).expect("ler cofre atual"),
        valid_bytes,
        "arquivo não pode ser alterado quando a validação falha"
    );
    let _ = std::fs::remove_file(&path);
}

#[test]
fn backup_restore_valid_preserves_entries() {
    let path = temp_path("restorevalid");
    let mut session = new_session(path.clone(), "correta-123");
    vault::save_session(&mut session, false).expect("salvar original");

    let valid_bytes = std::fs::read(&path).expect("ler backup válido");
    backup::restore_backup_bytes(&mut session, &valid_bytes)
        .expect("restore válido deve funcionar");
    assert_eq!(
        std::fs::read(&path).expect("ler cofre após restore"),
        valid_bytes,
        "arquivo deve coincidir com o backup restaurado"
    );
    let _ = std::fs::remove_file(&path);
}

// ---------------------------------------------------------------------------
// Entry snapshot / duplicate preserves crypto secrets
// ---------------------------------------------------------------------------

#[test]
fn entry_duplicate_preserves_crypto_secrets() {
    let config = vault::build_config_for_new_vault(
        "argon2id", "aes256", 16, 3, 2, 1000,
    ).expect("config");
    let mut db = Database::with_config(config);
    {
        let mut root = db.root_mut();
        let mut group = root.add_group();
        group.name = "Crypto".to_string();
        let mut e = group.add_entry();
        e.set_unprotected(fields::TITLE, "Carteira");
        e.set_protected(fields::PASSWORD, "pin123");
        e.set_protected(
            keypassxd_lib::dto::CRYPTO_RECOVERY_PHRASE_KEY,
            "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about",
        );
        e.set_unprotected(keypassxd_lib::dto::CRYPTO_NETWORK_KEY, "Bitcoin");
    }
    let entry = db.iter_all_entries().next().expect("entrada");
    let deep = entries::snapshot_entry(&entry);
    assert!(
        deep.fields.iter().any(|f| f.name == keypassxd_lib::dto::CRYPTO_RECOVERY_PHRASE_KEY && !f.value.is_empty())
    );

    let mut copy_db = Database::with_config(vault::build_config_for_new_vault(
        "argon2id", "aes256", 16, 3, 2, 1000,
    ).expect("config"));
    let root_id = copy_db.root().id();
    let new_id = entries::insert_deep_entry(&mut copy_db, root_id, &deep).expect("inserir");
    let copied = copy_db.entry(new_id).expect("cópia");
    assert_eq!(
        copied.get(keypassxd_lib::dto::CRYPTO_RECOVERY_PHRASE_KEY),
        Some("abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about")
    );
}

// ---------------------------------------------------------------------------
// Search / entry_matches_query
// ---------------------------------------------------------------------------

#[test]
fn entry_matches_query_title_username_tags() {
    let config = vault::build_config_for_new_vault(
        "argon2id", "aes256", 16, 3, 2, 1000,
    ).expect("config");
    let mut db = Database::with_config(config);
    {
        let mut root = db.root_mut();
        let mut group = root.add_group();
        group.name = "Internet".to_string();
        let mut e = group.add_entry();
        e.set_unprotected(fields::TITLE, "Conta Google");
        e.set_unprotected(fields::USERNAME, "meuemail@gmail.com");
        e.set_protected(fields::PASSWORD, "senha-secreta");
        e.tags.push("google".to_string());
        e.tags.push("email".to_string());
    }
    let entry = db.iter_all_entries().next().expect("entrada");

    assert!(entries::entry_matches_query(&entry, "conta google"));
    assert!(entries::entry_matches_query(&entry, "conta"));
    assert!(entries::entry_matches_query(&entry, "gmail"));
    assert!(entries::entry_matches_query(&entry, "email"));
    assert!(entries::entry_matches_query(&entry, "conta google"));
    assert!(!entries::entry_matches_query(&entry, "github"));
    assert!(!entries::entry_matches_query(&entry, "senha-secreta")); // senha não é buscada por substring
}

// ---------------------------------------------------------------------------
// Reports analysis
// ---------------------------------------------------------------------------

#[test]
fn reports_analyze_identifies_weak_and_reused() {
    let config = vault::build_config_for_new_vault(
        "argon2id", "aes256", 16, 3, 2, 1000,
    ).expect("config");
    let mut db = Database::with_config(config);
    {
        let mut root = db.root_mut();
        let mut group = root.add_group();
        group.name = "Internet".to_string();

        // Senha fraca.
        let mut e1 = group.add_entry();
        e1.set_unprotected(fields::TITLE, "Fraca");
        e1.set_unprotected(fields::USERNAME, "u");
        e1.set_protected(fields::PASSWORD, "123");

        // Senha repetida (mesma que outra).
        let mut e2 = group.add_entry();
        e2.set_unprotected(fields::TITLE, "Repetida A");
        e2.set_unprotected(fields::USERNAME, "u");
        e2.set_protected(fields::PASSWORD, "senha-comum");

        let mut e3 = group.add_entry();
        e3.set_unprotected(fields::TITLE, "Repetida B");
        e3.set_unprotected(fields::USERNAME, "u");
        e3.set_protected(fields::PASSWORD, "senha-comum");

        // Sem usuário.
        let mut e4 = group.add_entry();
        e4.set_unprotected(fields::TITLE, "SemUser");
        e4.set_protected(fields::PASSWORD, "senha");

        // Sem URL.
        let mut e5 = group.add_entry();
        e5.set_unprotected(fields::TITLE, "SemURL");
        e5.set_unprotected(fields::USERNAME, "u");
        e5.set_protected(fields::PASSWORD, "senha");
    }

    let analysis = reports::analyze(&db);

    // Senha fraca detectada.
    assert!(!analysis.weak.is_empty(), "fracas: {:?}", analysis.weak.iter().map(|i| &i.title).collect::<Vec<_>>());

    // Senha repetida detectada (4 entradas com mesma senha "senha").
    assert_eq!(analysis.reused.len(), 4, "repetidas: {:?}", analysis.reused.iter().map(|i| &i.title).collect::<Vec<_>>());

    // Sem usuário detectada.
    assert!(!analysis.no_user.is_empty(), "sem usuário: {:?}", analysis.no_user.iter().map(|i| &i.title).collect::<Vec<_>>());

    // Sem URL detectada.
    assert!(!analysis.no_url.is_empty(), "sem URL: {:?}", analysis.no_url.iter().map(|i| &i.title).collect::<Vec<_>>());

    // Nenhuma senha deve vazar nos relatórios.
    let weak_json = serde_json::to_string(&analysis.weak).expect("json weak");
    assert!(!weak_json.contains("123"));
    let reused_json = serde_json::to_string(&analysis.reused).expect("json reused");
    assert!(!reused_json.contains("senha-comum"));
}

// ---------------------------------------------------------------------------
// Generator edge cases
// ---------------------------------------------------------------------------

#[test]
fn generator_password_exact_length_and_classes() {
    let opts = generator::PasswordOptions {
        length: 64,
        uppercase: true,
        lowercase: true,
        digits: true,
        special: true,
        exclude_ambiguous: true,
        custom_chars: String::new(),
    };
    for _ in 0..50 {
        let pw = generator::generate_password(&opts).expect("gerar");
        assert_eq!(pw.chars().count(), 64);
        assert!(!pw.contains(['I', 'l', '1', 'O', '0']));
        assert!(
            pw.chars().any(|c| c.is_ascii_lowercase()),
            "sem minúscula: {}",
            pw
        );
        assert!(
            pw.chars().any(|c| c.is_ascii_uppercase()),
            "sem maiúscula: {}",
            pw
        );
        assert!(pw.chars().any(|c| c.is_ascii_digit()), "sem dígito: {}", pw);
        assert!(
            pw.chars().any(|c| !c.is_ascii_alphanumeric()),
            "sem símbolo: {}",
            pw
        );
    }
}

#[test]
fn generator_password_minimum_length_4() {
    let opts = generator::PasswordOptions {
        length: 1,
        uppercase: false,
        lowercase: true,
        digits: false,
        special: false,
        exclude_ambiguous: false,
        custom_chars: String::new(),
    };
    let pw = generator::generate_password(&opts).expect("gerar");
    assert_eq!(pw.chars().count(), 4, "tamanho mínimo é 4: {}", pw);
}

#[test]
fn generator_passphrase_word_count() {
    let opts = generator::PassphraseOptions {
        words: 6,
        separator: "-".to_string(),
        capitalize: false,
        append_number: false,
        append_symbol: false,
    };
    let pp = generator::generate_passphrase(&opts).expect("passphrase");
    assert_eq!(pp.split('-').count(), 6);
}

#[test]
fn generator_strength_weak_to_strong() {
    let weak = generator::evaluate_strength("123");
    let strong = generator::evaluate_strength("xK9#mP2@vL8!nQ4");
    assert!(strong.score > weak.score);
    assert!(strong.entropy_bits > weak.entropy_bits);
}

// ---------------------------------------------------------------------------
// Detail excludes password / TOTP / crypto secrets
// ---------------------------------------------------------------------------

#[test]
fn detail_excludes_all_secrets() {
    let config = vault::build_config_for_new_vault(
        "argon2id", "aes256", 16, 3, 2, 1000,
    ).expect("config");
    let mut db = Database::with_config(config);
    {
        let mut root = db.root_mut();
        let mut entry = root.add_entry();
        entry.set_unprotected(fields::TITLE, "Exemplo");
        entry.set_protected(fields::PASSWORD, "s3nha-d3-teste!");
        entry.set_protected(fields::OTP, "otpauth://totp/X?secret=JBSWY3DPEHPK3PXP");
        entry.set_protected(
            keypassxd_lib::dto::CRYPTO_RECOVERY_PHRASE_KEY,
            "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about",
        );
        entry.set_protected(keypassxd_lib::dto::CRYPTO_PASSPHRASE_KEY, "bip39-passphrase");
    }
    let entry = db.iter_all_entries().next().expect("entrada");
    let detail = dto::detail_of(&entry);
    let serialized = serde_json::to_string(&detail).expect("serializar detalhe");

    assert!(!serialized.contains("s3nha-d3-teste!"), "senha vazou");
    assert!(!serialized.contains("JBSWY3DPEHPK3PXP"), "TOTP vazou");
    assert!(!serialized.contains("abandon about"), "frase crypto vazou");
    assert!(!serialized.contains("bip39-passphrase"), "passphrase crypto vazou");
    assert!(serialized.contains("Exemplo"), "título deve estar presente");
    assert!(detail.has_totp);
    assert!(detail.has_recovery_phrase);
    assert!(detail.has_wallet_passphrase);
}

// ---------------------------------------------------------------------------
// Key material verification
// ---------------------------------------------------------------------------

#[test]
fn key_material_verify_password() {
    let mat = vault::build_key_material("senha-teste-123", None).expect("material");
    assert!(mat.verify_password("senha-teste-123"));
    assert!(!mat.verify_password("senha-errada"));
    assert!(!mat.verify_password("senha-teste-123extra"));
    assert!(!mat.verify_password(""));
}

// ---------------------------------------------------------------------------
// AppState multi-vault basics
// ---------------------------------------------------------------------------

#[test]
fn app_state_multi_vault_session_management() {
    let state = AppState::default();
    assert!(state.active_id().is_none());

    // Sem cofre ativo -> erro.
    let err = state.with_session(|_| Ok(())).unwrap_err();
    assert!(err.contains("Nenhum cofre ativo"));

    // Listar cofres abertos vazio.
    assert!(state.list_open_vault_ids().is_empty());

    // Definir ativo sem existir -> erro.
    let err = state.set_active("nao-existe").unwrap_err();
    assert!(err.contains("não está aberto"));
}

// ---------------------------------------------------------------------------
// Keyfile size limit
// ---------------------------------------------------------------------------

#[test]
fn keyfile_size_limit() {
    let path = temp_path("keyfile");
    let big = vec![0u8; 17 * 1024 * 1024]; // 17 MiB > 16 MiB
    std::fs::write(&path, &big).expect("escrever keyfile");
    let err = keypassxd_lib::state::read_keyfile(&path)
        .unwrap_err();
    assert!(err.contains("maior que 16 MiB"));
    let _ = std::fs::remove_file(&path);
}
