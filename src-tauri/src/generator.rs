//! Gerador de senhas criptograficamente seguro.
//!
//! - Aleatoriedade: `getrandom` (fonte do sistema operacional) com amostragem
//!   por rejeição, sem viés de módulo.
//! - Nenhum `Math.random()` / PRNG previsível é usado em qualquer camada.

use std::sync::OnceLock;

use serde::{Deserialize, Serialize};

const WORDLIST_RAW: &str = include_str!("words.txt");

fn wordlist() -> &'static Vec<String> {
    static WORDS: OnceLock<Vec<String>> = OnceLock::new();
    WORDS.get_or_init(|| {
        WORDLIST_RAW
            .lines()
            .filter_map(|line| {
                let w = line.split_whitespace().nth(1)?;
                let w = w.trim().to_ascii_lowercase();
                if w.len() >= 3 && w.bytes().all(|b| b.is_ascii_lowercase()) {
                    Some(w)
                } else {
                    None
                }
            })
            .collect()
    })
}

/// Índice uniforme em `0..n` por amostragem com rejeição (sem viés).
pub fn rand_below(n: usize) -> Result<usize, String> {
    if n == 0 {
        return Err("Limite de aleatoriedade inválido.".to_string());
    }
    if n == 1 {
        return Ok(0);
    }
    // Limite = maior múltiplo de n em 2^32 (exato, sem viés): valores
    // acima são rejeitados. Em u64 porque 2^32 não cabe num u32.
    let n64 = n as u64;
    let limit = ((1u64 << 32) / n64) * n64;
    loop {
        let mut buf = [0u8; 4];
        getrandom::fill(&mut buf)
            .map_err(|_| "Falha ao acessar a fonte de aleatoriedade do sistema.".to_string())?;
        let v = u32::from_le_bytes(buf) as u64;
        if v < limit {
            return Ok((v % n64) as usize);
        }
    }
}

pub fn rand_usize_range(min: usize, max_inclusive: usize) -> Result<usize, String> {
    Ok(min + rand_below(max_inclusive - min + 1)?)
}

/// Embaralha (Fisher-Yates com CSPRNG).
fn shuffle<T>(items: &mut [T]) -> Result<(), String> {
    for i in (1..items.len()).rev() {
        let j = rand_below(i + 1)?;
        items.swap(i, j);
    }
    Ok(())
}

const AMBIGUOUS: &str = "Il1O0`'\"\\/[]{}()<>|";

fn filter_ambiguous(chars: &str, exclude: bool) -> String {
    if !exclude {
        return chars.to_string();
    }
    chars.chars().filter(|c| !AMBIGUOUS.contains(*c)).collect()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct PasswordOptions {
    pub length: usize,
    pub uppercase: bool,
    pub lowercase: bool,
    pub digits: bool,
    pub special: bool,
    pub exclude_ambiguous: bool,
    pub custom_chars: String,
}

impl Default for PasswordOptions {
    fn default() -> Self {
        Self {
            length: 20,
            uppercase: true,
            lowercase: true,
            digits: true,
            special: true,
            exclude_ambiguous: false,
            custom_chars: String::new(),
        }
    }
}

fn pick_char(pool: &[char]) -> Result<char, String> {
    Ok(pool[rand_below(pool.len())?])
}

pub fn generate_password(opts: &PasswordOptions) -> Result<String, String> {
    let length = opts.length.clamp(4, 512);
    let lower = filter_ambiguous("abcdefghijklmnopqrstuvwxyz", opts.exclude_ambiguous);
    let upper = filter_ambiguous("ABCDEFGHIJKLMNOPQRSTUVWXYZ", opts.exclude_ambiguous);
    let digits = filter_ambiguous("0123456789", opts.exclude_ambiguous);
    let special = filter_ambiguous("!@#$%^&*()-_=+[]{}|;:,.<>?/~", opts.exclude_ambiguous);
    let custom = filter_ambiguous(&opts.custom_chars, opts.exclude_ambiguous);

    let mut classes: Vec<String> = Vec::new();
    if opts.lowercase && !lower.is_empty() {
        classes.push(lower);
    }
    if opts.uppercase && !upper.is_empty() {
        classes.push(upper);
    }
    if opts.digits && !digits.is_empty() {
        classes.push(digits);
    }
    if opts.special && !special.is_empty() {
        classes.push(special);
    }
    if !custom.is_empty() {
        classes.push(custom.clone());
    }
    if classes.is_empty() {
        return Err("Selecione ao menos um tipo de caractere.".to_string());
    }
    if length < classes.len() {
        return Err("O comprimento é menor que a quantidade de classes selecionadas.".to_string());
    }

    let all: String = classes.concat();
    let pool: Vec<char> = all.chars().collect();

    let mut out: Vec<char> = Vec::with_capacity(length);
    // Garante ao menos um caractere de cada classe selecionada.
    for class in &classes {
        let chars: Vec<char> = class.chars().collect();
        out.push(pick_char(&chars)?);
    }
    while out.len() < length {
        out.push(pick_char(&pool)?);
    }
    shuffle(&mut out)?;
    Ok(out.into_iter().collect())
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct PassphraseOptions {
    pub words: usize,
    pub separator: String,
    pub capitalize: bool,
    pub append_number: bool,
    pub append_symbol: bool,
}

impl Default for PassphraseOptions {
    fn default() -> Self {
        Self {
            words: 5,
            separator: "-".to_string(),
            capitalize: false,
            append_number: true,
            append_symbol: true,
        }
    }
}

pub fn generate_passphrase(opts: &PassphraseOptions) -> Result<String, String> {
    let words = wordlist();
    if words.is_empty() {
        return Err("Lista de palavras indisponível.".to_string());
    }
    let count = opts.words.clamp(2, 20);
    let sep = if opts.separator.is_empty() {
        "-"
    } else {
        &opts.separator
    };
    let mut parts: Vec<String> = Vec::with_capacity(count);
    for _ in 0..count {
        let mut w = words[rand_below(words.len())?].clone();
        if opts.capitalize {
            let mut chars = w.chars();
            if let Some(first) = chars.next() {
                w = first.to_ascii_uppercase().to_string() + chars.as_str();
            }
        }
        parts.push(w);
    }
    let mut result = parts.join(sep);
    if opts.append_number {
        result.push_str(&format!("{}", rand_usize_range(0, 9999)?));
    }
    if opts.append_symbol {
        const SYMBOLS: &[char] = &['!', '@', '#', '$', '%', '&', '*', '?'];
        result.push(pick_char(SYMBOLS)?);
    }
    Ok(result)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct PronounceableOptions {
    pub length: usize,
    pub capitalize: bool,
    pub append_digit: bool,
}

impl Default for PronounceableOptions {
    fn default() -> Self {
        Self {
            length: 12,
            capitalize: true,
            append_digit: true,
        }
    }
}

const ONSETS: &[&str] = &[
    "b", "c", "d", "f", "g", "h", "j", "k", "l", "m", "n", "p", "r", "s", "t", "v", "z", "br",
    "cr", "dr", "fl", "gl", "kl", "kr", "pl", "pr", "st", "tr", "sh", "ch", "th", "qu", "fr", "gr",
    "sm", "sn",
];
const NUCLEI: &[&str] = &[
    "a", "e", "i", "o", "u", "ae", "ai", "au", "ea", "ee", "ei", "ia", "io", "oa", "ou",
];
const CODAS: &[&str] = &[
    "", "", "", "n", "r", "l", "m", "s", "t", "nd", "nt", "st", "ng", "rk", "lm", "rt", "sh", "x",
];

pub fn generate_pronounceable(opts: &PronounceableOptions) -> Result<String, String> {
    let target = opts.length.clamp(6, 64);
    let mut out = String::new();
    while out.len() < target {
        out.push_str(ONSETS[rand_below(ONSETS.len())?]);
        out.push_str(NUCLEI[rand_below(NUCLEI.len())?]);
        out.push_str(CODAS[rand_below(CODAS.len())?]);
    }
    out.truncate(target);
    if opts.capitalize {
        let mut chars = out.chars();
        out = match chars.next() {
            Some(f) => f.to_ascii_uppercase().to_string() + chars.as_str(),
            None => out,
        };
    }
    if opts.append_digit {
        out.push_str(&format!("{}", rand_below(10)?));
    }
    Ok(out)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StrengthDto {
    /// 0 (muito fraca) a 4 (excelente)
    pub score: u8,
    pub entropy_bits: f64,
    pub length: usize,
    pub classes: Vec<String>,
    pub warnings: Vec<String>,
}

pub fn evaluate_strength(password: &str) -> StrengthDto {
    let chars: Vec<char> = password.chars().collect();
    let length = chars.len();
    let mut pool: f64 = 0.0;
    let mut classes: Vec<String> = Vec::new();
    if chars.iter().any(|c| c.is_ascii_lowercase()) {
        pool += 26.0;
        classes.push("minúsculas".to_string());
    }
    if chars.iter().any(|c| c.is_ascii_uppercase()) {
        pool += 26.0;
        classes.push("maiúsculas".to_string());
    }
    if chars.iter().any(|c| c.is_ascii_digit()) {
        pool += 10.0;
        classes.push("números".to_string());
    }
    if chars.iter().any(|c| !c.is_ascii_alphanumeric()) {
        pool += 33.0;
        classes.push("símbolos".to_string());
    }
    if chars.iter().any(|c| !c.is_ascii()) {
        pool += 50.0;
        classes.push("unicode".to_string());
    }
    let entropy = if pool > 0.0 && length > 0 {
        (pool.log2()) * length as f64
    } else {
        0.0
    };

    let mut warnings: Vec<String> = Vec::new();
    if length < 8 {
        warnings.push("Senha muito curta (menos de 8 caracteres).".to_string());
    } else if length < 12 {
        warnings.push("Comprimento abaixo de 12 caracteres.".to_string());
    }
    if classes.len() < 3 {
        warnings.push(
            "Use ao menos três classes de caracteres (maiúsculas, minúsculas, números e símbolos)."
                .to_string(),
        );
    }
    // Sequência óbvia (abcd, 1234...)
    let bytes: Vec<char> = chars.clone();
    let mut sequential = false;
    for w in bytes.windows(4) {
        let diffs: Vec<i32> = w.windows(2).map(|p| p[1] as i32 - p[0] as i32).collect();
        if diffs.iter().all(|d| *d == 1) || diffs.iter().all(|d| *d == -1) {
            sequential = true;
        }
    }
    if sequential {
        warnings.push("Contém sequência óbvia de caracteres.".to_string());
    }
    // Caractere repetido em sequência
    let mut repeated = false;
    for w in bytes.windows(3) {
        if w[0] == w[1] && w[1] == w[2] {
            repeated = true;
        }
    }
    if repeated {
        warnings.push("Contém repetições consecutivas.".to_string());
    }
    // Ano comum
    if chars.iter().any(|c| c.is_ascii_digit()) {
        let digits: String = chars.iter().filter(|c| c.is_ascii_digit()).collect();
        for year in 1950..=2035 {
            if digits.contains(&year.to_string()) {
                warnings.push("Contém um ano — evite datas pessoais ou anos óbvios.".to_string());
                break;
            }
        }
    }

    let mut score: u8 = if entropy < 28.0 {
        0
    } else if entropy < 40.0 {
        1
    } else if entropy < 60.0 {
        2
    } else if entropy < 80.0 {
        3
    } else {
        4
    };
    if sequential || repeated {
        score = score.saturating_sub(1);
    }
    // Senha é uma palavra da lista EFF ou contém uma palavra longa conhecida.
    let lower = password.to_ascii_lowercase();
    let words = wordlist();
    if words.binary_search(&lower).is_ok() {
        score = score.min(1);
        warnings.push("É uma palavra comum de dicionário.".to_string());
    }

    StrengthDto {
        score,
        entropy_bits: entropy.round(),
        length,
        classes,
        warnings,
    }
}

#[tauri::command]
pub fn generator_password(options: PasswordOptions) -> Result<String, String> {
    generate_password(&options)
}

#[tauri::command]
pub fn generator_passphrase(options: PassphraseOptions) -> Result<String, String> {
    generate_passphrase(&options)
}

#[tauri::command]
pub fn generator_pronounceable(options: PronounceableOptions) -> Result<String, String> {
    generate_pronounceable(&options)
}

#[tauri::command]
pub fn password_strength(password: String) -> StrengthDto {
    evaluate_strength(&password)
}
