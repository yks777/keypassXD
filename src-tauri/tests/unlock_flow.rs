//! Desbloqueio do cofre — teste de regressão do cenário "senha correta não
//! entra".
//!
//! Reproduz o fluxo real da interface: criar/salvar o cofre → bloquear
//! (`vault_lock`, que zeroiza o material de chave) → desbloquear com a senha
//! mestra.
//!
//! Antes da correção, o bloqueio apagava também o arquivo-chave da sessão e a
//! tela de bloqueio não tinha campo de arquivo-chave: um cofre criado com
//! **senha + arquivo-chave** respondia "Senha incorreta" para a senha exata.

use std::path::{Path, PathBuf};

use keepass::db::fields;
use keypassxd_lib::state::{keyfile_fingerprint, AppState, VaultSession};
use keypassxd_lib::vault;

const PASSWORD: &str = "senha-mestra-correta";

fn temp_kdbx(tag: &str) -> PathBuf {
    let mut p = std::env::temp_dir();
    p.push(format!(
        "keypassxd-unlock-{}-{}.kdbx",
        tag,
        std::process::id()
    ));
    let _ = std::fs::remove_file(&p);
    p
}

fn temp_keyfile(tag: &str) -> PathBuf {
    let mut p = std::env::temp_dir();
    p.push(format!(
        "keypassxd-unlock-{}-{}.key",
        tag,
        std::process::id()
    ));
    std::fs::write(&p, b"conteudo-do-arquivo-chave-de-teste-0123456789")
        .expect("escrever arquivo-chave");
    p
}

/// Monta uma sessão já gravada em disco, como `vault_create`/`vault_open` fazem.
fn saved_session(path: &Path, keyfile: Option<PathBuf>) -> VaultSession {
    let keyfile_bytes = keyfile
        .as_ref()
        .map(|p| std::fs::read(p).expect("ler arquivo-chave"));
    let material = vault::build_key_material(PASSWORD, keyfile_bytes).expect("material");
    let keyfile_fp = material
        .keyfile
        .as_ref()
        .map(|bytes| keyfile_fingerprint(bytes.as_slice()));

    let config =
        vault::build_config_for_new_vault("argon2id", "aes256", 16, 3, 2, 1000).expect("config");
    let mut db = keepass::db::Database::with_config(config);
    db.meta.database_name = Some("Cofre de teste".to_string());
    {
        let mut root = db.root_mut();
        let mut entry = root.add_entry();
        entry.set_unprotected(fields::TITLE, "Exemplo");
        entry.set_unprotected(fields::USERNAME, "usuario-teste");
        entry.set_protected(fields::PASSWORD, "s3nha-d3-teste!");
    }

    let mut session = VaultSession {
        id: format!("unlock-{}", std::process::id()),
        path: path.to_path_buf(),
        key: material,
        db: Some(db),
        dirty: true,
        last_saved: None,
        file_fingerprint: None,
        quick_failures: 0,
        keyfile_path: keyfile,
        keyfile_fingerprint: keyfile_fp,
    };
    vault::save_session(&mut session, false).expect("salvar cofre");
    session
}

/// Estado global com a sessão bloqueada do mesmo jeito que `vault_lock` deixa.
fn locked_state(mut session: VaultSession) -> AppState {
    vault::lock_session(&mut session);
    assert!(session.is_locked(), "sessão deve estar bloqueada");
    assert!(
        session.key.keyfile.is_none(),
        "o conteúdo do arquivo-chave deve ser descartado no bloqueio"
    );
    assert!(
        session.key.password.is_empty(),
        "a senha mestra deve ser descartada no bloqueio"
    );

    let state = AppState::default();
    let id = session.id.clone();
    state
        .sessions
        .lock()
        .expect("mutex da sessão")
        .insert(id.clone(), session);
    state.set_active(&id).expect("ativar cofre");
    state
}

fn cleanup(path: &Path, keyfile: Option<&Path>) {
    let _ = std::fs::remove_file(path);
    if let Some(k) = keyfile {
        let _ = std::fs::remove_file(k);
    }
}

/// O bug original: cofre com senha + arquivo-chave, bloqueado, e a tela de
/// bloqueio pedindo só a senha. A senha correta tem que abrir.
#[test]
fn unlock_with_password_uses_remembered_keyfile_path() {
    let path = temp_kdbx("keyfile");
    let keyfile = temp_keyfile("keyfile");
    let state = locked_state(saved_session(&path, Some(keyfile.clone())));

    let info = vault::unlock_active_session(&state, PASSWORD.to_string(), None)
        .expect("senha mestra correta deve desbloquear o cofre com 2º fator");

    assert!(!info.locked, "cofre deve ficar desbloqueado");
    assert_eq!(info.entries, 1, "entradas legíveis após desbloquear");
    assert!(
        info.keyfile_fingerprint.is_some(),
        "a UI deve continuar sinalizando o uso de arquivo-chave"
    );

    // O caminho (não o conteúdo) segue lembrado para o próximo bloqueio.
    let remembered = state
        .with_session(|session| Ok(session.keyfile_path.clone()))
        .expect("sessão ativa");
    assert_eq!(remembered, Some(keyfile.clone()));

    cleanup(&path, Some(&keyfile));
}

/// Escolher o arquivo-chave na hora também funciona (campo da tela de bloqueio).
#[test]
fn unlock_accepting_explicit_keyfile_path() {
    let path = temp_kdbx("explicit");
    let keyfile = temp_keyfile("explicit");
    let state = locked_state(saved_session(&path, Some(keyfile.clone())));

    let info = vault::unlock_active_session(
        &state,
        PASSWORD.to_string(),
        Some(keyfile.to_string_lossy().to_string()),
    )
    .expect("arquivo-chave informado na hora deve desbloquear");

    assert!(!info.locked);
    assert_eq!(info.entries, 1);

    cleanup(&path, Some(&keyfile));
}

/// Arquivo-chave movido/apagado: erro claro pedindo para selecioná-lo de novo
/// (em vez do genérico "senha incorreta").
#[test]
fn missing_keyfile_reports_clear_error() {
    let path = temp_kdbx("missing");
    let keyfile = temp_keyfile("missing");
    let state = locked_state(saved_session(&path, Some(keyfile.clone())));
    std::fs::remove_file(&keyfile).expect("remover arquivo-chave");

    let err = vault::unlock_active_session(&state, PASSWORD.to_string(), None)
        .expect_err("sem o arquivo-chave não deve abrir");
    assert!(
        err.contains("Não foi possível ler o arquivo-chave"),
        "erro deve pedir para selecionar o arquivo-chave de novo: {err}"
    );
    assert!(
        state
            .with_session(|session| Ok(session.is_locked()))
            .expect("sessão ativa"),
        "a sessão continua bloqueada após a falha"
    );

    cleanup(&path, None);
}

/// Cofre só com senha: o desbloqueio continua funcionando sem arquivo-chave.
#[test]
fn unlock_password_only_vault() {
    let path = temp_kdbx("senha");
    let state = locked_state(saved_session(&path, None));

    let info = vault::unlock_active_session(&state, PASSWORD.to_string(), None)
        .expect("cofre só com senha deve desbloquear");
    assert!(!info.locked);
    assert_eq!(info.entries, 1);
    assert!(info.keyfile_path.is_none());

    cleanup(&path, None);
}

/// Senha errada continua sendo rejeitada (nada de "abrir de qualquer jeito").
#[test]
fn wrong_password_still_rejected() {
    let path = temp_kdbx("errada");
    let keyfile = temp_keyfile("errada");
    let state = locked_state(saved_session(&path, Some(keyfile.clone())));

    let err = vault::unlock_active_session(&state, "senha-errada".to_string(), None)
        .expect_err("senha errada deve falhar");
    assert!(
        err.contains("Senha incorreta"),
        "erro de autenticação esperado: {err}"
    );

    cleanup(&path, Some(&keyfile));
}
