//! Benchmarks de desempenho — Fase 6.
//! Medem operações críticas com diferentes tamanhos de cofre.
//! Não usam criterion (dependência externa); usam medição de tempo direta
//! para evitar adicionar dependências apenas para benchmark.

use std::path::PathBuf;
use std::time::Instant;

use keypassxd_lib::state::VaultSession;
use keypassxd_lib::vault;
use keypassxd_lib::entries;
use keypassxd_lib::generator;
use keepass::db::fields;
use keepass::Database;

fn temp_path(tag: &str) -> PathBuf {
    let mut p = std::env::temp_dir();
    p.push(format!("keypassxd-bench-{}-{}.kdbx", tag, std::process::id()));
    let _ = std::fs::remove_file(&p);
    p
}

fn build_large_db(num_entries: usize) -> Database {
    let config = vault::build_config_for_new_vault(
        "argon2id", "aes256", 16, 3, 2, 1000,
    ).expect("config");
    let mut db = Database::with_config(config);
    db.meta.database_name = Some("Bench".to_string());
    {
        let mut root = db.root_mut();
        let mut group = root.add_group();
        group.name = "Bench".to_string();
        for i in 0..num_entries {
            let mut e = group.add_entry();
            e.set_unprotected(fields::TITLE, &format!("Entrada {}", i));
            e.set_unprotected(fields::USERNAME, &format!("usuario{}", i));
            e.set_protected(fields::PASSWORD, &format!("senha-{}-secreta", i));
            e.set_unprotected(fields::URL, &format!("https://exemplo{}.com", i));
            e.set_unprotected(fields::NOTES, &format!("Notas da entrada {}", i));
            e.tags = vec!["tag1".to_string(), "tag2".to_string()];
        }
    }
    db
}

/// Cria uma sessão pronta para salvar (db em memória, sujo).
fn make_session(path: PathBuf, db: Database) -> VaultSession {
    let key = vault::build_key_material("senha-bench", None).expect("material");
    VaultSession {
        id: "bench".to_string(),
        path,
        key,
        db: Some(db),
        dirty: true,
        last_saved: None,
        file_fingerprint: None,
        quick_failures: 0,
        keyfile_path: None,
        keyfile_fingerprint: None,
    }
}

/// Abre o banco salvo e retorna o material de chave usado.
fn open_saved(path: &PathBuf) -> Database {
    let key = vault::build_key_material("senha-bench", None).expect("material");
    vault::open_database_at(path, &key).expect("reabrir")
}

// ---------------------------------------------------------------------------
// Benchmarks
// ---------------------------------------------------------------------------

#[test]
fn bench_open_save_100_entries() {
    let path = temp_path("bench100");
    let db = build_large_db(100);
    let mut session = make_session(path.clone(), db);

    let t0 = Instant::now();
    vault::save_session(&mut session, false).expect("salvar");
    let save_ms = t0.elapsed();

    let t1 = Instant::now();
    let _reopened = open_saved(&path);
    let open_ms = t1.elapsed();

    println!("BENCH 100 entries: save={:?} open={:?}", save_ms, open_ms);
    assert!(save_ms.as_secs() < 10);
    assert!(open_ms.as_secs() < 10);
    let _ = std::fs::remove_file(&path);
}

#[test]
fn bench_open_save_1000_entries() {
    let path = temp_path("bench1000");
    let db = build_large_db(1000);
    let mut session = make_session(path.clone(), db);

    let t0 = Instant::now();
    vault::save_session(&mut session, false).expect("salvar");
    let save_ms = t0.elapsed();

    let t1 = Instant::now();
    let _reopened = open_saved(&path);
    let open_ms = t1.elapsed();

    println!("BENCH 1000 entries: save={:?} open={:?}", save_ms, open_ms);
    assert!(save_ms.as_secs() < 30);
    assert!(open_ms.as_secs() < 30);
    let _ = std::fs::remove_file(&path);
}

#[test]
fn bench_search_1000_entries() {
    let path = temp_path("benchsearch");
    let db = build_large_db(1000);
    let mut session = make_session(path.clone(), db);
    vault::save_session(&mut session, false).expect("salvar");

    let db2 = open_saved(&path);

    let t0 = Instant::now();
    for _ in 0..10 {
        for entry in db2.iter_all_entries() {
            let _ = entries::entry_matches_query(&entry, "Entrada 500");
        }
    }
    let search_ms = t0.elapsed();

    println!("BENCH search 1000 entries (10 passes): {:?}", search_ms);
    assert!(search_ms.as_secs() < 10);
    let _ = std::fs::remove_file(&path);
}

#[test]
fn bench_generator_100_passwords() {
    let opts = generator::PasswordOptions {
        length: 20,
        uppercase: true,
        lowercase: true,
        digits: true,
        special: true,
        exclude_ambiguous: true,
        custom_chars: String::new(),
    };

    let t0 = Instant::now();
    for _ in 0..100 {
        let _ = generator::generate_password(&opts).expect("gerar");
    }
    let gen_ms = t0.elapsed();

    println!("BENCH generate 100 passwords: {:?}", gen_ms);
    assert!(gen_ms.as_secs() < 5);
}

#[test]
fn bench_password_strength_1000() {
    let passwords: Vec<String> = (0..1000)
        .map(|i| format!("senha-teste-{}-com-numeros-e-simbolos-!@#", i))
        .collect();

    let t0 = Instant::now();
    for pw in &passwords {
        let _ = generator::evaluate_strength(pw);
    }
    let strength_ms = t0.elapsed();

    println!("BENCH strength 1000 passwords: {:?}", strength_ms);
    assert!(strength_ms.as_secs() < 5);
}
