//! Integração de carteiras crypto: frase BIP39 (vetor público de teste)
//! protegida no KDBX, invisível em resumo/detalhe/pesquisa/relatórios.

use std::path::PathBuf;

use keepass::db::{fields, CustomDataItem, CustomDataValue, Times};
use keypassxd_lib::dto::{
    detail_of, summary_of, CRYPTO_NETWORK_KEY, CRYPTO_PASSPHRASE_KEY, CRYPTO_PUBLIC_ADDRESS_KEY,
    CRYPTO_RECOVERY_PHRASE_KEY, ENTRY_TYPE_KEY,
};
use keypassxd_lib::entries::{entry_matches_query, insert_deep_entry, snapshot_entry};
use keypassxd_lib::reports::analyze;
use keypassxd_lib::state::Session;
use keypassxd_lib::vault;

const PHRASE: &str =
    "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";
const PASSPHRASE: &str = "passphrase-de-teste";

fn temp_path(tag: &str) -> PathBuf {
    let mut p = std::env::temp_dir();
    p.push(format!(
        "keypassxd-test-crypto-{}-{}.kdbx",
        tag,
        std::process::id()
    ));
    let _ = std::fs::remove_file(&p);
    p
}

fn set_type(entry: &mut keepass::db::EntryMut<'_>, t: &str) {
    entry.custom_data.insert(
        ENTRY_TYPE_KEY.to_string(),
        CustomDataItem {
            value: Some(CustomDataValue::String(t.to_string())),
            last_modification_time: Some(Times::now()),
        },
    );
}

fn build_db() -> keepass::db::Database {
    let config =
        vault::build_config_for_new_vault("argon2id", "aes256", 16, 3, 2, 1000).expect("config");
    let mut db = keepass::db::Database::with_config(config);
    {
        let mut root = db.root_mut();
        let mut group = root.add_group();
        group.name = "Crypto".to_string();
        {
            let mut e = group.add_entry();
            e.set_unprotected(fields::TITLE, "BTC principal");
            e.set_protected(fields::PASSWORD, "pin-teste");
            e.set_protected(CRYPTO_RECOVERY_PHRASE_KEY, PHRASE);
            e.set_protected(CRYPTO_PASSPHRASE_KEY, PASSPHRASE);
            e.set_unprotected(CRYPTO_NETWORK_KEY, "Bitcoin");
            e.set_unprotected(CRYPTO_PUBLIC_ADDRESS_KEY, "bc1qtestepublico");
            set_type(&mut e, "crypto");
        }
        {
            // Mesma frase em outra carteira: deve aparecer em "repetidas".
            let mut e = group.add_entry();
            e.set_unprotected(fields::TITLE, "BTC cópia");
            e.set_protected(CRYPTO_RECOVERY_PHRASE_KEY, PHRASE);
            set_type(&mut e, "crypto");
        }
        {
            // Entrada comum vazia: entra nas listas de incompletos.
            let mut e = group.add_entry();
            e.set_unprotected(fields::TITLE, "Vazia");
        }
    }
    db
}

fn find_entry<'a>(db: &'a keepass::db::Database, title: &str) -> keepass::db::EntryRef<'a> {
    db.iter_all_entries()
        .find(|e| e.get(fields::TITLE) == Some(title))
        .expect("entrada não encontrada")
}

#[test]
fn crypto_roundtrip_preserves_secrets_and_hides_them() {
    let path = temp_path("roundtrip");
    let db = build_db();
    let mut session = Session {
        id: "test".to_string(),
        path: path.clone(),
        key: vault::build_key_material("correta-123", None).expect("material"),
        db: Some(db),
        dirty: true,
        last_saved: None,
        file_fingerprint: None,
        quick_failures: 0,
        keyfile_path: None,
        keyfile_fingerprint: None,
    };
    vault::save_session(&mut session, false).expect("salvar");

    let reopened = vault::open_database_at(&path, &session.key).expect("reabrir");
    let entry = find_entry(&reopened, "BTC principal");

    // Segredos intactos e protegidos no KDBX.
    assert_eq!(entry.get(CRYPTO_RECOVERY_PHRASE_KEY), Some(PHRASE));
    assert_eq!(entry.get(CRYPTO_PASSPHRASE_KEY), Some(PASSPHRASE));
    assert_eq!(entry.get(fields::PASSWORD), Some("pin-teste"));
    let raw = entry
        .fields
        .get(CRYPTO_RECOVERY_PHRASE_KEY)
        .expect("campo Recovery Phrase");
    assert!(raw.is_protected(), "frase deve ser campo protegido");

    // Resumo: rede pública presente, segredos ausentes no JSON.
    let sum_json = serde_json::to_string(&summary_of(&entry)).expect("json resumo");
    assert_eq!(summary_of(&entry).network, "Bitcoin");
    assert!(!sum_json.contains(PHRASE));
    assert!(!sum_json.contains(PASSPHRASE));
    assert!(!sum_json.contains("abandon about"));

    // Detalhe: só presença dos segredos; valores fora do JSON.
    let detail = detail_of(&entry);
    assert!(detail.has_recovery_phrase);
    assert!(detail.has_wallet_passphrase);
    let det_json = serde_json::to_string(&detail).expect("json detalhe");
    assert!(!det_json.contains(PHRASE), "frase vazou no detalhe");
    assert!(
        !det_json.contains(PASSPHRASE),
        "passphrase vazou no detalhe"
    );
    assert!(
        detail.fields.iter().any(|f| f.name == CRYPTO_NETWORK_KEY),
        "campo público deve seguir no detalhe"
    );

    // Snapshot/duplicar preserva os segredos na nova entrada.
    let deep = snapshot_entry(&entry);
    let mut copy_db = build_db();
    let root_id = copy_db.root().id();
    let new_id = insert_deep_entry(&mut copy_db, root_id, &deep).expect("inserir cópia");
    let copied = copy_db.entry(new_id).expect("cópia");
    assert_eq!(copied.get(CRYPTO_RECOVERY_PHRASE_KEY), Some(PHRASE));
    assert_eq!(copied.get(CRYPTO_PASSPHRASE_KEY), Some(PASSPHRASE));

    let _ = std::fs::remove_file(&path);
}

#[test]
fn search_and_reports_never_expose_phrase() {
    let db = build_db();
    let wallet = find_entry(&db, "BTC principal");

    // Busca: palavra da frase e da passphrase não casam; rede/título casam.
    assert!(!entry_matches_query(&wallet, "abandon"));
    assert!(!entry_matches_query(&wallet, "passphrase-de-teste"));
    assert!(entry_matches_query(&wallet, "bitcoin"));
    assert!(entry_matches_query(&wallet, "principal"));

    let a = analyze(&db);
    let ids = |v: &Vec<keypassxd_lib::reports::ReportItem>| {
        v.iter().map(|i| i.entry_id.clone()).collect::<Vec<_>>()
    };
    let wallet_id = wallet.id().uuid().to_string();
    let copy_id = find_entry(&db, "BTC cópia").id().uuid().to_string();
    let empty_id = find_entry(&db, "Vazia").id().uuid().to_string();

    // Mesma frase em 2 carteiras -> "repetidas" (sem vazar a frase).
    assert!(
        ids(&a.reused).contains(&wallet_id),
        "reused: {:?}",
        a.reused.iter().map(|i| &i.title).collect::<Vec<_>>()
    );
    assert!(ids(&a.reused).contains(&copy_id));
    let reused_json = serde_json::to_string(&a.reused).expect("json reused");
    assert!(!reused_json.contains(PHRASE));

    // Crypto não é penalizada por falta de usuário/URL/senha; a comum é.
    assert!(!ids(&a.no_user).contains(&wallet_id));
    assert!(!ids(&a.no_url).contains(&wallet_id));
    assert!(!ids(&a.no_password).contains(&copy_id));
    assert!(ids(&a.no_user).contains(&empty_id));
    assert!(ids(&a.no_password).contains(&empty_id));
}
