//! Carteiras crypto: frase de recuperação BIP39 como campo protegido do KDBX.
//!
//! A frase é um segredo do mesmo nível (ou maior) que uma senha: nunca vai
//! para resumos, pesquisa, relatórios ou `EntryDetail` — só trafega sob
//! demanda via `entry_crypto_secret`, pelo IPC local. Nada aqui deriva
//! endereços, consulta rede ou gera carteiras: apenas normaliza e confere
//! contagem/checksum da frase informada pelo usuário.
//!
//! Wordlist `bip39_english.txt` vendorizada a partir da lista oficial em
//! english do BIP-0039 (bitcoin/bips), domínio público.

use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::dto::{CryptoInput, CRYPTO_PASSPHRASE_KEY, CRYPTO_RECOVERY_PHRASE_KEY};
use crate::entries::parse_entry_id;
use crate::state::AppState;

/// Prefixo sentinela: o frontend o reconhece para pedir confirmação ao usuário
/// e repetir o salvamento com `allow_unverified_phrase = true`. A mensagem
/// nunca inclui a frase.
pub const UNVERIFIED_PHRASE_PREFIX: &str = "CRYPTO_PHRASE_UNVERIFIED";

const WORDLIST: &str = include_str!("bip39_english.txt");

fn word_index() -> &'static HashMap<&'static str, u32> {
    static INDEX: OnceLock<HashMap<&'static str, u32>> = OnceLock::new();
    INDEX.get_or_init(|| {
        WORDLIST
            .lines()
            .map(str::trim)
            .filter(|w| !w.is_empty())
            .enumerate()
            .map(|(i, w)| (w, i as u32))
            .collect()
    })
}

/// Espaços múltiplos, tabulações e quebras de linha viram um espaço simples.
pub fn normalize_phrase(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct PhraseStatus {
    pub word_count: usize,
    pub count_ok: bool,
    pub checksum_ok: bool,
    pub known_words: bool,
}

fn count_ok(n: usize) -> bool {
    matches!(n, 12 | 15 | 18 | 21 | 24)
}

/// Status da frase (aceita texto bruto; normaliza antes de conferir).
pub fn phrase_status(raw: &str) -> PhraseStatus {
    let normalized = normalize_phrase(raw);
    let words: Vec<&str> = normalized.split_whitespace().collect();
    let index = word_index();
    let known_words = !words.is_empty()
        && words
            .iter()
            .all(|w| index.contains_key(w.to_ascii_lowercase().as_str()));
    let ok_count = count_ok(words.len());
    let checksum_ok = ok_count && known_words && checksum_valid(&words, index);
    PhraseStatus {
        word_count: words.len(),
        count_ok: ok_count,
        checksum_ok,
        known_words,
    }
}

fn checksum_valid(words: &[&str], index: &HashMap<&str, u32>) -> bool {
    // BIP39: 11 bits por palavra; entropia = 32/33 dos bits; o restante é o
    // checksum (primeiros ENT/32 bits de SHA256(entropia)).
    let mut bits: Vec<bool> = Vec::with_capacity(words.len() * 11);
    for w in words {
        let Some(&idx) = index.get(w.to_ascii_lowercase().as_str()) else {
            return false;
        };
        for shift in (0..11).rev() {
            bits.push(((idx >> shift) & 1) == 1);
        }
    }
    let ent_bits = bits.len() * 32 / 33;
    let cs_bits = bits.len() - ent_bits;
    let mut entropy: Vec<u8> = Vec::with_capacity(ent_bits / 8);
    for chunk in bits[..ent_bits].chunks(8) {
        let mut byte: u8 = 0;
        for &b in chunk {
            byte = (byte << 1) | u8::from(b);
        }
        entropy.push(byte);
    }
    let mut hasher = Sha256::new();
    hasher.update(&entropy);
    let hash = hasher.finalize();
    for i in 0..cs_bits {
        let expected = ((hash[i / 8] >> (7 - (i % 8))) & 1) == 1;
        if bits[ent_bits + i] != expected {
            return false;
        }
    }
    true
}

/// Chave de comparação para detectar a mesma frase em carteiras distintas.
pub fn normalized_phrase_key(raw: &str) -> String {
    normalize_phrase(raw).to_lowercase()
}

/// IDs de entradas cuja chave aparece mais de uma vez (chaves vazias fora).
pub fn duplicated_entry_ids(pairs: &[(String, String)]) -> HashSet<String> {
    let mut counts: HashMap<&str, usize> = HashMap::new();
    for (_, key) in pairs {
        if !key.is_empty() {
            *counts.entry(key.as_str()).or_default() += 1;
        }
    }
    pairs
        .iter()
        .filter(|(_, key)| counts.get(key.as_str()).copied().unwrap_or(0) > 1)
        .map(|(id, _)| id.clone())
        .collect()
}

/// Dados crypto já normalizados, prontos para gravar nos campos do KDBX.
#[derive(Debug, Clone, Default)]
pub struct NormalizedCrypto {
    pub recovery_phrase: String,
    pub wallet_passphrase: String,
    pub network: String,
    pub wallet_software: String,
    pub public_address: String,
    pub extended_public_key: String,
    pub derivation_path: String,
}

/// Validação autoritativa no salvamento. Erros nunca ecoam a frase.
pub fn validate_for_save(input: &CryptoInput) -> Result<NormalizedCrypto, String> {
    let phrase = normalize_phrase(&input.recovery_phrase);
    let passphrase = input.wallet_passphrase.trim().to_string();
    if phrase.is_empty() && !passphrase.is_empty() {
        return Err(
            "A passphrase BIP39 só faz sentido com uma frase de recuperação preenchida."
                .to_string(),
        );
    }
    if !phrase.is_empty() {
        let status = phrase_status(&phrase);
        if !status.count_ok {
            return Err(format!(
                "A frase de recuperação deve ter 12, 15, 18, 21 ou 24 palavras (esta tem {}).",
                status.word_count
            ));
        }
        if !(status.known_words && status.checksum_ok) && !input.allow_unverified_phrase {
            return Err(format!(
                "{}: as palavras ou o checksum não conferem com o BIP39 em inglês. \
                 Pode ser uma frase em outro idioma ou formato — confirme para salvar assim mesmo.",
                UNVERIFIED_PHRASE_PREFIX
            ));
        }
    }
    Ok(NormalizedCrypto {
        recovery_phrase: phrase,
        wallet_passphrase: passphrase,
        network: input.network.trim().to_string(),
        wallet_software: input.wallet_software.trim().to_string(),
        public_address: input.public_address.trim().to_string(),
        extended_public_key: input.extended_public_key.trim().to_string(),
        derivation_path: input.derivation_path.trim().to_string(),
    })
}

#[tauri::command]
pub fn crypto_phrase_status(phrase: String) -> PhraseStatus {
    phrase_status(&phrase)
}

/// Segredo crypto sob demanda (mesmo padrão de `entry_password`):
/// `kind` = "phrase" | "passphrase". Valor nunca é logado.
#[tauri::command]
pub fn entry_crypto_secret(
    state: tauri::State<'_, AppState>,
    entry_id: String,
    kind: String,
) -> Result<String, String> {
    let field = match kind.as_str() {
        "phrase" => CRYPTO_RECOVERY_PHRASE_KEY,
        "passphrase" => CRYPTO_PASSPHRASE_KEY,
        _ => return Err("Tipo de segredo inválido.".to_string()),
    };
    let id = parse_entry_id(&entry_id)?;
    state.with_session(|session| {
        let db = session.db()?;
        let entry = db
            .entry(id)
            .ok_or_else(|| "Entrada não encontrada.".to_string())?;
        Ok(entry.get(field).unwrap_or("").to_string())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn input(phrase: &str) -> CryptoInput {
        CryptoInput {
            recovery_phrase: phrase.to_string(),
            ..Default::default()
        }
    }

    #[test]
    fn known_bip39_vector_is_valid() {
        let phrase = "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";
        let s = phrase_status(phrase);
        assert_eq!(s.word_count, 12);
        assert!(s.count_ok);
        assert!(s.known_words);
        assert!(s.checksum_ok);
    }

    #[test]
    fn corrupted_last_word_fails_checksum() {
        let phrase = "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon";
        let s = phrase_status(phrase);
        assert!(s.count_ok);
        assert!(s.known_words);
        assert!(!s.checksum_ok);
    }

    #[test]
    fn unknown_word_and_bad_counts() {
        let unknown = "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon zzzzz";
        let s = phrase_status(unknown);
        assert!(!s.known_words);
        assert!(!s.checksum_ok);
        assert!(!phrase_status("abandon about").count_ok);
        assert_eq!(phrase_status("abandon about").word_count, 2);
        let thirteen = format!("{} abandon", "abandon ".repeat(12));
        assert!(!phrase_status(&thirteen).count_ok);
    }

    #[test]
    fn normalize_collapses_whitespace() {
        assert_eq!(
            normalize_phrase("  abandon\n\nabout\t zoo  "),
            "abandon about zoo"
        );
        assert_eq!(normalize_phrase("   \n\t "), "");
    }

    #[test]
    fn validate_rules() {
        // Passphrase sem frase é bloqueada.
        let mut bad = input("");
        bad.wallet_passphrase = "segredo".to_string();
        assert!(validate_for_save(&bad).is_err());

        // Contagem inválida é bloqueada mesmo com override.
        let mut short = input("abandon about");
        short.allow_unverified_phrase = true;
        assert!(validate_for_save(&short).is_err());

        // Checksum inválido: sem override pede confirmação (sentinela),
        // com override grava normalizada.
        let corrupt = "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon";
        let err = validate_for_save(&input(corrupt)).unwrap_err();
        assert!(err.starts_with(UNVERIFIED_PHRASE_PREFIX), "erro: {}", err);
        assert!(
            !err.contains("abandon abandon abandon"),
            "erro ecoou a frase"
        );
        let mut ok = input(&format!("  {}\n", corrupt.replace(' ', "  ")));
        ok.allow_unverified_phrase = true;
        let normalized = validate_for_save(&ok).expect("com override deve salvar");
        assert_eq!(normalized.recovery_phrase, corrupt);
    }

    #[test]
    fn duplicated_ids_detection() {
        let pairs = vec![
            ("1".to_string(), "aa bb".to_string()),
            ("2".to_string(), "aa bb".to_string()),
            ("3".to_string(), "cc dd".to_string()),
            ("4".to_string(), String::new()),
            ("5".to_string(), String::new()),
        ];
        let dups = duplicated_entry_ids(&pairs);
        assert_eq!(dups.len(), 2);
        assert!(dups.contains("1") && dups.contains("2"));
    }

    #[test]
    fn wordlist_has_2048_words() {
        assert_eq!(word_index().len(), 2048);
    }
}
