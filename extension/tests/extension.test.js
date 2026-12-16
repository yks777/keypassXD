/* Testes da extensão (Node): paridade KDBX contra os fixtures do app,
   TOTP determinístico e garantias de não-vazamento de segredos. */

import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import path from 'node:path';

// O build bundled do argon2-browser precisa do .wasm pré-carregado no Node
// (no navegador ele vem embutido em base64 — ver bundled-node-test da spike).
globalThis.self = globalThis;
if (!globalThis.Module || !globalThis.Module.wasmBinary) {
  globalThis.Module = {
    wasmBinary: readFileSync(
      path.join(path.dirname(fileURLToPath(import.meta.url)), '../node_modules/argon2-browser/dist/argon2.wasm'),
    ),
  };
}

const { openVault, extractRecords, OPEN_ERRORS } = await import('../src/kdbx-session.js');
const { parseOtpField, computeTotp } = await import('../src/totp.js');
const { toSummary, toDetail, matchesQuery } = await import('../src/records.js');

const FIXTURES = path.join(path.dirname(fileURLToPath(import.meta.url)), '../../src-tauri/tests/fixtures');

function fixtureBuffer(name) {
  const buf = readFileSync(path.join(FIXTURES, name));
  return buf.buffer.slice(buf.byteOffset, buf.byteOffset + buf.byteLength);
}

const PASSWORD_CASES = [
  ['test_db_with_password.kdbx', 'demopass', 'Sample Entry'],
  ['test_db_kdbx4_with_password_aes.kdbx', 'demopass', 'ASDF'],
  ['test_db_kdbx4_with_password_argon2.kdbx', 'demopass', 'Test'],
  ['test_db_kdbx4_with_password_argon2id_chacha20.kdbx', 'demopass', 'test'],
  ['test_db_kdbx41_with_password_aes.kdbx', 'demopass', 'entry with no quality check'],
  ['test_db_kdbx3_with_attachments.kdbx', 'demopass', 'first'],
];

test('abre as variantes KDBX3/4 dos fixtures do app', async () => {
  for (const [file, password, expectedTitle] of PASSWORD_CASES) {
    const records = await openVault(fixtureBuffer(file), password, null);
    assert.ok(records.length > 0, `${file}: sem registros`);
    assert.equal(records[0].title, expectedTitle, `${file}: título inesperado`);
    assert.ok(records[0].id, `${file}: registro sem id`);
  }
});

test('abre fixture com TOTP e expõe hasTotp/otp', async () => {
  const records = await openVault(fixtureBuffer('test_db_kdbx4_with_totp_entry.kdbx'), 'test', null);
  const withOtp = records.find((r) => r.hasTotp);
  assert.ok(withOtp, 'entrada com TOTP não encontrada');
  assert.equal(withOtp.title, 'this entry has totp');
  assert.ok(withOtp.otp, 'segredo otp ausente no registro');
  const parsed = parseOtpField(withOtp.otp);
  assert.ok(parsed && parsed.secret, 'otp não parseável');
});

test('abre cofre só com arquivo-chave (v1) e senha+arquivo-chave v2', async () => {
  const onlyKey = await openVault(fixtureBuffer('test_db_kdbx4_with_keyfile.kdbx'), '', fixtureBuffer('test_key.key'));
  assert.ok(onlyKey.length > 0);
  const v2 = await openVault(
    fixtureBuffer('test_db_kdbx4_with_keyfile_v2.kdbx'),
    'demopass',
    fixtureBuffer('test_db_kdbx4_with_keyfile_v2.keyx'),
  );
  assert.equal(v2[0].title, 'secret');
});

test('Twofish é rejeitado com erro honesto e específico', async () => {
  await assert.rejects(
    openVault(fixtureBuffer('test_db_kdbx4_with_password_argon2_twofish.kdbx'), 'demopass', null),
    (err) => err.code === 'UNSUPPORTED_CIPHER' && /Twofish/.test(err.message),
  );
});

test('senha errada e arquivo corrompido geram erros genéricos', async () => {
  await assert.rejects(openVault(fixtureBuffer('test_db_with_password.kdbx'), 'senha-errada', null), (err) => {
    return err.code === 'BAD_CREDENTIALS' && err.message === OPEN_ERRORS.badCredentials;
  });
  await assert.rejects(openVault(fixtureBuffer('broken_random_data.kdbx'), 'demopass', null), (err) => {
    return err.code === 'CORRUPT';
  });
  await assert.rejects(openVault(fixtureBuffer('test_db_with_password.kdbx'), '', null), (err) => {
    return err.code === 'NO_CREDENTIALS';
  });
});

test('resumo e detalhe nunca contêm senha nem segredo OTP', async () => {
  const records = await openVault(fixtureBuffer('test_db_kdbx4_with_password_aes.kdbx'), 'demopass', null);
  const record = records[0];
  assert.equal(record.password, 'klmno');
  for (const view of [toSummary(record), toDetail(record)]) {
    const json = JSON.stringify(view);
    assert.ok(!json.includes('klmno'), 'senha vazou na projeção pública');
    assert.ok(!('password' in view) && !('otp' in view), 'campo secreto presente na projeção');
  }

  const totpRecords = await openVault(fixtureBuffer('test_db_kdbx4_with_totp_entry.kdbx'), 'test', null);
  const totpRecord = totpRecords.find((r) => r.hasTotp);
  const secret = parseOtpField(totpRecord.otp).secret;
  const detailJson = JSON.stringify(toDetail(totpRecord));
  assert.ok(!detailJson.includes(secret), 'segredo OTP vazou no detalhe');
});

test('extractRecords exclui campos crypto secretos', () => {
  const fakeEntry = {
    uuid: { id: 'fake-id' },
    fields: new Map([
      ['Title', 'Carteira'],
      ['UserName', ''],
      ['Password', 'pin'],
      ['Recovery Phrase', 'abandon abandon abandon'],
      ['Wallet Passphrase', 'frase-secreta'],
      ['Network', 'Bitcoin'],
    ]),
    tags: [],
    times: {},
    customData: new Map(),
  };
  const db = { groups: [{ name: 'Database', entries: [fakeEntry], groups: [] }] };
  const records = extractRecords(db);
  assert.equal(records.length, 1);
  const names = records[0].fields.map((f) => f.name);
  assert.ok(!names.includes('Recovery Phrase'));
  assert.ok(!names.includes('Wallet Passphrase'));
  assert.ok(names.includes('Network'));
  assert.ok(!JSON.stringify(records[0]).includes('abandon abandon'));
});

test('TOTP determinístico (vetores RFC 6238)', async () => {
  // Segredo ASCII "12345678901234567890" em Base32.
  const sha1 = { secret: 'GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ', algorithm: 'SHA1', digits: 8, period: 30, issuer: '', label: '' };
  const a = await computeTotp(sha1, 59_000);
  assert.equal(a.code, '94287082');
  assert.equal(a.validFor, 1);
  const b = await computeTotp({ ...sha1, digits: 6 }, 59_000);
  assert.equal(b.code, '287082');
  // Segredo ASCII "12345678901234567890123456789012" em Base32 (SHA-256).
  const sha256 = {
    secret: 'GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQGEZA',
    algorithm: 'SHA256',
    digits: 8,
    period: 30,
    issuer: '',
    label: '',
  };
  const c = await computeTotp(sha256, 59_000);
  assert.equal(c.code, '46119246');
});

test('parseOtpField aceita otpauth:// e segredo cru', () => {
  const parsed = parseOtpField('otpauth://totp/Loja:user?secret=JBSWY3DPEHPK3PXP&issuer=Loja&algorithm=SHA256&digits=8&period=60');
  assert.deepEqual(
    { secret: parsed.secret, algorithm: parsed.algorithm, digits: parsed.digits, period: parsed.period, issuer: parsed.issuer },
    { secret: 'JBSWY3DPEHPK3PXP', algorithm: 'SHA256', digits: 8, period: 60, issuer: 'Loja' },
  );
  const raw = parseOtpField('JBSWY3DPEHPK3PXP');
  assert.equal(raw.algorithm, 'SHA1');
  assert.equal(raw.digits, 6);
  assert.equal(parseOtpField(''), null);
});

test('matchesQuery busca em título/usuário/URL/grupo/tags', () => {
  const record = {
    title: 'Banco',
    username: 'ana',
    url: 'https://banco.example',
    groupPath: 'Internet',
    tags: ['pessoal'],
    entryType: 'login',
  };
  assert.ok(matchesQuery(record, 'banco'));
  assert.ok(matchesQuery(record, 'ANA'));
  assert.ok(matchesQuery(record, 'internet'));
  assert.ok(matchesQuery(record, 'pessoal'));
  assert.ok(!matchesQuery(record, 'cartao'));
  assert.ok(matchesQuery(record, ''));
});
