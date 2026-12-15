//! Testes de integração do KeyPassXD com bancos KDBX reais.
//!
//! Fixtures provenientes de keepass-rs (MIT) / bancos gerados no formato
//! KeePassXC. Senhas de fixture são públicas de teste ("demopass"/"test") —
//! nenhum dado real é usado.

use std::path::{Path, PathBuf};

use keepass::db::fields;
use keypassxd_lib::generator::{evaluate_strength, PasswordOptions, PassphraseOptions, PronounceableOptions};
use keypassxd_lib::state::Session;
use keypassxd_lib::vault;

fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name)
}

fn temp_path(tag: &str) -> PathBuf {
    let mut p = std::env::temp_dir();
    p.push(format!("keypassxd-test-{}-{}.kdbx", tag, std::process::id()));
    let _ = std::fs::remove_file(&p);
    p
}

fn material(password: &str) -> keypassxd_lib::state::KeyMaterial {
    vault::build_key_material(password, None).expect("material")
}

#[test]
fn create_save_and_reopen_roundtrip() {
    let path = temp_path("roundtrip");
    let config = vault::build_config_for_new_vault("argon2id", "aes256", 16, 3, 2, 1000)
        .expect("config");
    let mut db = keepass::db::Database::with_config(config);
    db.meta.database_name = Some("Teste".to_string());
    {
        let mut root = db.root_mut();
        let mut group = root.add_group();
        group.name = "Internet".to_string();
        let mut entry = group.add_entry();
        entry.set_unprotected(fields::TITLE, "Exemplo");
        entry.set_unprotected(fields::USERNAME, "usuario-teste");
        entry.set_protected(fields::PASSWORD, "s3nha-d3-teste!");
        entry.tags.push("teste".to_string());
    }
    let mut session = Session {
        path: path.clone(),
        key: material("correta-123"),
        db: Some(db),
        dirty: true,
        last_saved: None,
    };
    vault::save_session(&mut session, false).expect("salvar");
    assert!(!session.dirty);

    // Reabrir com a senha certa encontra a entrada.
    let reopened = vault::open_database_at(&path, &material("correta-123")).expect("reabrir");
    assert_eq!(reopened.num_entries(), 1);
    let entry = reopened.iter_all_entries().next().expect("entrada");
    assert_eq!(entry.get(fields::TITLE), Some("Exemplo"));
    assert_eq!(entry.get(fields::PASSWORD), Some("s3nha-d3-teste!"));

    // Senha errada é rejeitada.
    assert!(vault::open_database_at(&path, &material("errada")).is_err());
    let _ = std::fs::remove_file(&path);
}

#[test]
fn opens_keepassxc_style_fixtures() {
    let cases: Vec<(&str, &str)> = vec![
        ("test_db_with_password.kdbx", "demopass"), // KDBX3
        ("test_db_kdbx4_with_password_aes.kdbx", "demopass"),
        ("test_db_kdbx4_with_password_argon2.kdbx", "demopass"),
        ("test_db_kdbx4_with_password_argon2id_chacha20.kdbx", "demopass"),
        ("test_db_kdbx4_with_password_argon2_twofish.kdbx", "demopass"),
        ("test_db_kdbx41_with_password_aes.kdbx", "demopass"),
        ("test_db_kdbx4_with_totp_entry.kdbx", "test"),
    ];
    for (file, password) in &cases {
        let db = vault::open_database_at(&fixture(file), &material(password))
            .unwrap_or_else(|e| panic!("{}: {}", file, e));
        assert!(db.num_entries() > 0, "{} sem entradas", file);
        let _ = vault::version_label(&db.config.version);
    }
}

#[test]
fn kdbx3_database_upgrades_on_save_and_preserves_entries() {
    let source = fixture("test_db_with_password.kdbx");
    let db = vault::open_database_at(&source, &material("demopass")).expect("abrir kdbx3");
    let before = db.num_entries();
    assert!(before > 0);

    let dest = temp_path("upgrade3");
    let mut session = Session {
        path: dest.clone(),
        key: material("demopass"),
        db: Some(db),
        dirty: true,
        last_saved: None,
    };
    vault::save_session(&mut session, false).expect("salvar convertido");

    let reopened = vault::open_database_at(&dest, &material("demopass")).expect("reabrir convertido");
    assert_eq!(reopened.num_entries(), before);
    for entry in reopened.iter_all_entries() {
        let _ = entry.get(fields::TITLE);
    }
    let _ = std::fs::remove_file(&dest);
}

#[test]
fn keyfile_only_database_opens() {
    let keyfile = std::fs::read(fixture("test_key.key")).expect("arquivo-chave fixture");
    let mat = vault::build_key_material("", Some(keyfile)).expect("material keyfile");
    let db = vault::open_database_at(&fixture("test_db_kdbx4_with_keyfile.kdbx"), &mat);
    assert!(db.is_ok(), "abertura somente com arquivo-chave falhou");
}

#[test]
fn corrupted_file_is_rejected() {
    assert!(vault::open_database_at(&fixture("broken_random_data.kdbx"), &material("demopass")).is_err());
}

#[test]
fn totp_fixture_parses() {
    let db = vault::open_database_at(&fixture("test_db_kdbx4_with_totp_entry.kdbx"), &material("test"))
        .expect("abrir db totp");
    let entry = db
        .iter_all_entries()
        .find(|e| e.get_raw_otp_value().is_some())
        .expect("entrada com otp");
    let totp = entry.get_otp().expect("otp parseável");
    let code = totp.value_now().expect("código atual");
    assert_eq!(code.code.len(), 6);
    assert!(code.code.chars().all(|c| c.is_ascii_digit()));
}

#[test]
fn generator_respects_classes_and_length() {
    let opts = PasswordOptions {
        length: 24,
        uppercase: true,
        lowercase: true,
        digits: true,
        special: true,
        exclude_ambiguous: true,
        custom_chars: String::new(),
    };
    for _ in 0..30 {
        let pw = keypassxd_lib::generator::generate_password(&opts).expect("gerar");
        assert_eq!(pw.chars().count(), 24);
        assert!(pw.chars().any(|c| c.is_ascii_lowercase()), "sem minúscula: {}", pw);
        assert!(pw.chars().any(|c| c.is_ascii_uppercase()), "sem maiúscula: {}", pw);
        assert!(pw.chars().any(|c| c.is_ascii_digit()), "sem dígito: {}", pw);
        assert!(pw.chars().any(|c| !c.is_ascii_alphanumeric()), "sem símbolo: {}", pw);
        assert!(!pw.contains(['I', 'l', '1', 'O', '0']), "ambíguo vazou: {}", pw);
    }
}

#[test]
fn passphrase_and_pronounceable_shapes() {
    let pp = keypassxd_lib::generator::generate_passphrase(&PassphraseOptions {
        words: 4,
        separator: "/".to_string(),
        capitalize: true,
        append_number: false,
        append_symbol: false,
    })
    .expect("passphrase");
    assert_eq!(pp.split('/').count(), 4, "passphrase: {}", pp);

    let pron = keypassxd_lib::generator::generate_pronounceable(&PronounceableOptions {
        length: 12,
        capitalize: false,
        append_digit: false,
    })
    .expect("pronunciável");
    assert_eq!(pron.chars().count(), 12, "pronunciável: {}", pron);
}

#[test]
fn strength_scoring_orders_passwords() {
    let weak = evaluate_strength("abc123");
    let strong = evaluate_strength("X9!vQ2#mZ8$pL4&nR7");
    assert!(strong.score > weak.score, "forte={} fraca={}", strong.score, weak.score);
    assert!(strong.entropy_bits > weak.entropy_bits);
}

#[test]
fn build_config_variants() {
    for kdf in ["argon2id", "argon2d", "aes"] {
        for cipher in ["aes256", "chacha20", "twofish"] {
            let cfg = vault::build_config_for_new_vault(kdf, cipher, 16, 3, 2, 6000)
                .unwrap_or_else(|e| panic!("{}+{}: {}", kdf, cipher, e));
            let _ = cfg;
        }
    }
    let _ = Path::new("");
}
