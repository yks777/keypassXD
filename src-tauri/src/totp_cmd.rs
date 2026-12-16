//! TOTP (autenticação em dois fatores) 100% local.
//!
//! O segredo é armazenado como campo protegido `otp` da entrada no formato
//! `otpauth://` (o mesmo usado pelo KeePassXC). Códigos, temporizador e QR
//! Code são gerados localmente (crate `keepass`/totp + `qrcode`).

use keepass::db::fields;
use serde::{Deserialize, Serialize};
use std::str::FromStr;

use crate::entries::parse_entry_id;
use crate::state::AppState;
use crate::vault;

#[derive(Debug, Clone, Serialize)]
pub struct TotpDto {
    pub code: String,
    pub period: u64,
    pub digits: u32,
    pub issuer: Option<String>,
    pub label: String,
    pub valid_for_secs: u64,
    pub algorithm: String,
}

fn algorithm_label(alg: &keepass::db::TOTPAlgorithm) -> String {
    match alg {
        keepass::db::TOTPAlgorithm::Sha1 => "SHA1".to_string(),
        keepass::db::TOTPAlgorithm::Sha256 => "SHA256".to_string(),
        keepass::db::TOTPAlgorithm::Sha512 => "SHA512".to_string(),
        _ => "SHA1".to_string(),
    }
}

fn to_dto(totp: &keepass::db::TOTP) -> Result<TotpDto, String> {
    let now = totp
        .value_now()
        .map_err(|_| "Não foi possível obter o horário do sistema.".to_string())?;
    Ok(TotpDto {
        code: now.code,
        period: totp.period,
        digits: totp.digits,
        issuer: totp.issuer.clone(),
        label: totp.label.clone(),
        valid_for_secs: now.valid_for.as_secs(),
        algorithm: algorithm_label(&totp.algorithm),
    })
}

fn clean_secret(secret: &str) -> String {
    secret
        .chars()
        .filter(|c| !c.is_whitespace())
        .collect::<String>()
        .to_ascii_uppercase()
}

/// Segredo bruto (URL `otpauth://` ou base32) sob demanda — usado pelo
/// editor de entrada. Nunca vem no `entry_detail`.
#[tauri::command]
pub fn entry_otp(state: tauri::State<'_, AppState>, entry_id: String) -> Result<String, String> {
    let id = parse_entry_id(&entry_id)?;
    state.with_session(|session| {
        let db = session.db()?;
        let entry = db
            .entry(id)
            .ok_or_else(|| "Entrada não encontrada.".to_string())?;
        Ok(entry.get_raw_otp_value().unwrap_or("").to_string())
    })
}

#[tauri::command]
pub fn totp_get(
    state: tauri::State<'_, AppState>,
    entry_id: String,
) -> Result<Option<TotpDto>, String> {
    let id = parse_entry_id(&entry_id)?;
    state.with_session(|session| {
        let db = session.db()?;
        let entry = db
            .entry(id)
            .ok_or_else(|| "Entrada não encontrada.".to_string())?;
        match entry.get_otp() {
            Ok(totp) => Ok(Some(to_dto(&totp)?)),
            Err(_) => Ok(None),
        }
    })
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TotpSetInput {
    /// Segredo base32 puro OU URL otpauth:// completa colada pelo usuário.
    pub secret: String,
    #[serde(default)]
    pub issuer: String,
    #[serde(default)]
    pub label: String,
    #[serde(default = "default_digits")]
    pub digits: u32,
    #[serde(default = "default_period")]
    pub period: u64,
    #[serde(default = "default_algorithm")]
    pub algorithm: String,
}

fn default_digits() -> u32 {
    6
}
fn default_period() -> u64 {
    30
}
fn default_algorithm() -> String {
    "SHA1".to_string()
}

fn build_otpauth_url(input: &TotpSetInput) -> Result<String, String> {
    let raw = input.secret.trim();
    if raw.to_ascii_lowercase().starts_with("otpauth://") {
        // Valida antes de gravar.
        let _: keepass::db::TOTP =
            keepass::db::TOTP::from_str(raw).map_err(|_| "URL otpauth inválida.".to_string())?;
        return Ok(raw.to_string());
    }
    let secret = clean_secret(raw);
    if secret.is_empty() {
        return Err("Informe o segredo TOTP (base32) ou cole a URL otpauth completa.".to_string());
    }
    let digits = input.digits.clamp(6, 8);
    let period = input.period.clamp(15, 120);
    let algorithm = match input.algorithm.to_ascii_uppercase().as_str() {
        "SHA256" => "SHA256",
        "SHA512" => "SHA512",
        _ => "SHA1",
    };
    let label = if input.label.trim().is_empty() {
        "KeyPassXD".to_string()
    } else {
        input.label.trim().to_string()
    };
    let label_enc = url_encode(&label);
    let mut url = format!(
        "otpauth://totp/{}?secret={}&digits={}&period={}&algorithm={}",
        label_enc, secret, digits, period, algorithm
    );
    if !input.issuer.trim().is_empty() {
        url.push_str(&format!("&issuer={}", url_encode(input.issuer.trim())));
    }
    // Valida o segredo (base32) montando o objeto.
    let _: keepass::db::TOTP = keepass::db::TOTP::from_str(&url)
        .map_err(|_| "Segredo TOTP inválido (esperado base32).".to_string())?;
    Ok(url)
}

fn url_encode(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char)
            }
            _ => out.push_str(&format!("%{:02X}", b)),
        }
    }
    out
}

#[tauri::command]
pub fn totp_set(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
    entry_id: String,
    input: TotpSetInput,
) -> Result<TotpDto, String> {
    let url = build_otpauth_url(&input)?;
    let id = parse_entry_id(&entry_id)?;
    let dto = state.with_session(|session| {
        let db = session.db_mut()?;
        let mut entry = db
            .entry_mut(id)
            .ok_or_else(|| "Entrada não encontrada.".to_string())?;
        entry.track_changes().edit(|tracked| {
            tracked.set_protected(fields::OTP, url.clone());
        });
        let updated = db
            .entry(id)
            .ok_or_else(|| "Entrada não encontrada.".to_string())?;
        let totp = updated
            .get_otp()
            .map_err(|_| "Não foi possível interpretar o segredo TOTP salvo.".to_string())?;
        to_dto(&totp)
    })?;
    vault::after_mutation(&app, &state)?;
    Ok(dto)
}

#[tauri::command]
pub fn totp_remove(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
    entry_id: String,
) -> Result<(), String> {
    let id = parse_entry_id(&entry_id)?;
    state.with_session(|session| {
        let db = session.db_mut()?;
        let mut entry = db
            .entry_mut(id)
            .ok_or_else(|| "Entrada não encontrada.".to_string())?;
        entry.track_changes().edit(|tracked| {
            tracked.as_mut().fields.remove(fields::OTP);
        });
        Ok(())
    })?;
    vault::after_mutation(&app, &state)
}

fn render_qr_svg(text: &str) -> Result<String, String> {
    let qr = qrcode::QrCode::new(text.as_bytes())
        .map_err(|_| "Não foi possível gerar o código QR.".to_string())?;
    Ok(qr.render::<qrcode::render::svg::Color>().build())
}

/// QR Code SVG genérico e local de um texto qualquer (ex.: payload de rede
/// Wi-Fi `WIFI:T:WPA;S:...;P:...;`). O texto nunca sai da máquina.
#[tauri::command]
pub fn qr_svg(text: String) -> Result<String, String> {
    if text.is_empty() || text.len() > 2048 {
        return Err("Texto inválido para código QR.".to_string());
    }
    render_qr_svg(&text)
}

#[tauri::command]
pub fn totp_qr(state: tauri::State<'_, AppState>, entry_id: String) -> Result<String, String> {
    let id = parse_entry_id(&entry_id)?;
    state.with_session(|session| {
        let db = session.db()?;
        let entry = db
            .entry(id)
            .ok_or_else(|| "Entrada não encontrada.".to_string())?;
        let raw = entry.get_raw_otp_value().unwrap_or("").to_string();
        if raw.is_empty() {
            return Err("Esta entrada não possui configuração TOTP.".to_string());
        }
        render_qr_svg(&raw)
    })
}
