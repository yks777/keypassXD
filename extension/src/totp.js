/* TOTP (RFC 4226/6238) puro, sem dependências — espelha o campo `otp` do
   app (URL otpauth:// do KeePassXC ou segredo Base32 cru). O segredo nunca
   sai do background: só códigos já calculados trafegam para a UI. */

const B32_ALPHABET = 'ABCDEFGHIJKLMNOPQRSTUVWXYZ234567';

export function decodeBase32(input) {
  const clean = String(input || '').toUpperCase().replace(/[^A-Z2-7]/g, '');
  if (!clean) throw new Error('segredo vazio');
  let bits = 0;
  let value = 0;
  const out = [];
  for (const ch of clean) {
    const idx = B32_ALPHABET.indexOf(ch);
    if (idx < 0) throw new Error('caractere base32 inválido');
    value = (value << 5) | idx;
    bits += 5;
    if (bits >= 8) {
      bits -= 8;
      out.push((value >>> bits) & 0xff);
    }
  }
  return new Uint8Array(out);
}

export function parseOtpField(raw) {
  const value = String(raw || '').trim();
  if (!value) return null;
  if (/^otpauth:\/\//i.test(value)) {
    let url;
    try {
      url = new URL(value);
    } catch {
      return null;
    }
    const secret = url.searchParams.get('secret') || '';
    if (!secret) return null;
    const algorithm = (url.searchParams.get('algorithm') || 'SHA1').toUpperCase();
    const digits = clampInt(url.searchParams.get('digits'), 6, 4, 10);
    const period = clampInt(url.searchParams.get('period'), 30, 5, 600);
    const issuer = url.searchParams.get('issuer') || '';
    const label = decodeURIComponent(url.pathname.replace(/^\//, '')) || '';
    return { secret, algorithm, digits, period, issuer, label };
  }
  // Segredo Base32 cru (formato alternativo do KeePassXC).
  return { secret: value, algorithm: 'SHA1', digits: 6, period: 30, issuer: '', label: '' };
}

function clampInt(v, fallback, min, max) {
  const n = Number.parseInt(v ?? '', 10);
  if (!Number.isFinite(n)) return fallback;
  return Math.min(max, Math.max(min, n));
}

const HASHES = {
  SHA1: 'SHA-1',
  SHA256: 'SHA-256',
  SHA512: 'SHA-512',
};

export async function computeTotp(parsed, timeMs = Date.now()) {
  const hashName = HASHES[parsed.algorithm] || 'SHA-1';
  const keyBytes = decodeBase32(parsed.secret);
  const counter = Math.floor(timeMs / 1000 / parsed.period);
  const counterBytes = new Uint8Array(8);
  new DataView(counterBytes.buffer).setBigUint64(0, BigInt(counter), false);
  const cryptoKey = await crypto.subtle.importKey('raw', keyBytes, { name: 'HMAC', hash: hashName }, false, ['sign']);
  const mac = new Uint8Array(await crypto.subtle.sign('HMAC', cryptoKey, counterBytes));
  const offset = mac[mac.length - 1] & 0x0f;
  const binary =
    (((mac[offset] & 0x7f) << 24) |
      ((mac[offset + 1] & 0xff) << 16) |
      ((mac[offset + 2] & 0xff) << 8) |
      (mac[offset + 3] & 0xff)) >>>
    0;
  const code = String(binary % 10 ** parsed.digits).padStart(parsed.digits, '0');
  const elapsed = (timeMs / 1000) % parsed.period;
  const validFor = Math.max(0, Math.ceil(parsed.period - elapsed));
  return {
    code,
    digits: parsed.digits,
    period: parsed.period,
    validFor,
    algorithm: parsed.algorithm,
    issuer: parsed.issuer || '',
    label: parsed.label || '',
  };
}
