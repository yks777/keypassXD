/* Abertura de cofres KDBX no painel da extensão (JS/WASM via kdbxweb).
   Roda na página do painel — não no service worker — porque o kdbxweb
   precisa de DOMParser para o XML interno após a descriptografia.
   Produz registros simples (records.js) enviados ao background, que é
   quem detém a sessão em memória. Nada é persistido. */

import kdbxweb from 'kdbxweb';
import argon2 from 'argon2-browser/dist/argon2-bundled.min.js';
import { CRYPTO_SECRET_FIELDS } from './records.js';

let argon2Registered = false;

function ensureArgon2() {
  if (argon2Registered) return;
  argon2Registered = true;
  // kdbxweb passa a memória já convertida para KiB e `type` numérico
  // (Argon2d=0, Argon2id=2 — as constantes não são exportadas no bundle).
  // O argon2-browser 1.18 lê `time` (não `iter`) e implementa Argon2 v1.3.
  kdbxweb.CryptoEngine.setArgon2Impl(
    (password, salt, memory, iterations, length, parallelism, type) =>
      argon2
        .hash({
          pass: new Uint8Array(password),
          salt: new Uint8Array(salt),
          time: iterations,
          mem: memory,
          parallelism,
          hashLen: length,
          type: type === 2 ? argon2.ArgonType.Argon2id : argon2.ArgonType.Argon2d,
        })
        .then((r) => r.hash),
  );
}

export const OPEN_ERRORS = {
  noCredentials: 'Informe a senha mestra ou selecione um arquivo-chave.',
  badCredentials: 'Senha incorreta ou arquivo-chave inválido. Verifique as credenciais e tente novamente.',
  corrupt: 'Arquivo inválido, corrompido ou em formato não suportado.',
  unsupportedCipher:
    'Este cofre usa a cifra Twofish, que a extensão ainda não suporta. Abra o cofre no aplicativo KeyPassXD (ou recrie o cofre com AES-256 ou ChaCha20).',
  generic: 'Não foi possível abrir o cofre.',
};

/** Mapeia erros do kdbxweb para mensagens genéricas (sem oráculo de credencial). */
export function mapOpenError(err) {
  const code = err && err.code;
  const message = String((err && err.message) || '');
  if (code === 'Unsupported' && /cipher/i.test(message)) {
    return codedError('UNSUPPORTED_CIPHER', OPEN_ERRORS.unsupportedCipher);
  }
  if (code === 'InvalidKey') return codedError('BAD_CREDENTIALS', OPEN_ERRORS.badCredentials);
  if (code === 'BadSignature' || code === 'FileCorrupt' || code === 'InvalidVersion') {
    return codedError('CORRUPT', OPEN_ERRORS.corrupt);
  }
  return codedError('OPEN_FAILED', OPEN_ERRORS.generic);
}

function codedError(code, message) {
  const err = new Error(message);
  err.code = code;
  return err;
}

const KNOWN_FIELDS = new Set(['Title', 'UserName', 'Password', 'URL', 'Notes', 'otp']);

function fieldText(entry, name) {
  if (!entry.fields) return '';
  const v = typeof entry.fields.get === 'function' ? entry.fields.get(name) : entry.fields[name];
  if (v == null) return '';
  return typeof v === 'string' ? v : v.getText();
}

function fieldIsProtected(v) {
  return v != null && typeof v !== 'string' && typeof v.getText === 'function';
}

function isoOrNull(date) {
  return date instanceof Date && !Number.isNaN(date.getTime()) ? date.toISOString() : null;
}

function extraFieldsOf(entry) {
  const out = [];
  const put = (name, v) => {
    if (KNOWN_FIELDS.has(name) || CRYPTO_SECRET_FIELDS.has(name)) return;
    const protectedField = fieldIsProtected(v);
    out.push({
      name,
      value: v == null ? '' : typeof v === 'string' ? v : v.getText(),
      protected: protectedField,
    });
  };
  if (entry.fields) {
    if (typeof entry.fields.forEach === 'function') entry.fields.forEach((v, k) => put(k, v));
    else Object.entries(entry.fields).forEach(([k, v]) => put(k, v));
  }
  out.sort((a, b) => a.name.localeCompare(b.name));
  return out;
}

function customDataString(entry, key) {
  const cd = entry.customData;
  if (!cd) return '';
  const item = typeof cd.get === 'function' ? cd.get(key) : cd[key];
  return item && typeof item.value === 'string' ? item.value : '';
}

/** Extrai registros (incl. segredos em memória) de um banco kdbxweb já aberto.
    Campos crypto secretos nunca entram nos registros. */
export function extractRecords(db) {
  const records = [];
  const now = Date.now();

  function walk(group, pathParts, isRoot) {
    const name = isRoot ? '' : String(group.name || '');
    const myPath = isRoot ? pathParts : [...pathParts, name];
    for (const entry of group.entries || []) {
      const otp = fieldText(entry, 'otp');
      const times = entry.times || {};
      const expires = times.expires === true;
      const expiry = isoOrNull(times.expiryTime);
      records.push({
        id: String((entry.uuid && entry.uuid.id) || entry.uuid || records.length),
        title: fieldText(entry, 'Title'),
        username: fieldText(entry, 'UserName'),
        password: fieldText(entry, 'Password'),
        url: fieldText(entry, 'URL'),
        notes: fieldText(entry, 'Notes'),
        groupPath: myPath.filter(Boolean).join(' / '),
        tags: Array.isArray(entry.tags) ? entry.tags.map(String) : [],
        favorite: customDataString(entry, 'KeyPassXD.Favorite') === '1',
        entryType: customDataString(entry, 'KeyPassXD.Type') || 'login',
        hasTotp: !!otp,
        otp: otp || null,
        expires,
        expired: expires && expiry != null ? Date.parse(expiry) < now : false,
        lastModification: isoOrNull(times.lastModTime),
        fields: extraFieldsOf(entry),
      });
    }
    for (const child of group.groups || []) walk(child, myPath, false);
  }

  const roots = db.groups && db.groups.length ? db.groups : [db.root].filter(Boolean);
  for (const root of roots) walk(root, [], true);
  return records;
}

/** Abre um cofre KDBX a partir dos bytes. `password` vazia + arquivo-chave
    reproduz a semântica do app (senha vazia não entra na chave composta). */
export async function openVault(arrayBuffer, password, keyfileBuffer) {
  ensureArgon2();
  if (!password && !keyfileBuffer) throw codedError('NO_CREDENTIALS', OPEN_ERRORS.noCredentials);
  const credentials = new kdbxweb.Credentials(
    password ? kdbxweb.ProtectedValue.fromString(password) : null,
    keyfileBuffer || null,
  );
  try {
    const db = await kdbxweb.Kdbx.load(arrayBuffer, credentials);
    return extractRecords(db);
  } catch (err) {
    throw mapOpenError(err);
  }
}
