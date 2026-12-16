/* Registros de entradas da sessão e projeções seguras para a UI.
   Espelha o princípio do app (dto.rs): resumos/listas NUNCA incluem senha,
   segredo OTP nem campos crypto secretos — só o detalhe sob demanda e
   apenas para o item escolhido. */

export const CRYPTO_SECRET_FIELDS = new Set(['Recovery Phrase', 'Wallet Passphrase']);

/** Resumo público de um registro (seguro para listas e busca). */
export function toSummary(record) {
  return {
    id: record.id,
    title: record.title,
    username: record.username,
    url: record.url,
    groupPath: record.groupPath,
    tags: record.tags,
    favorite: record.favorite,
    entryType: record.entryType,
    hasTotp: record.hasTotp,
    expires: record.expires,
    expired: record.expired,
    lastModification: record.lastModification,
  };
}

/** Detalhe público: sem senha e sem segredo OTP (buscados sob demanda). */
export function toDetail(record) {
  return {
    id: record.id,
    title: record.title,
    username: record.username,
    url: record.url,
    notes: record.notes,
    groupPath: record.groupPath,
    tags: record.tags,
    favorite: record.favorite,
    entryType: record.entryType,
    hasTotp: record.hasTotp,
    expires: record.expires,
    expired: record.expired,
    fields: record.fields, // campos extras já saneados (sem segredos crypto)
  };
}

/** Busca simples (espelho de entry_matches_query em entries.rs): título,
    usuário, URL, grupo e tags. Campos extras/protegidos não entram. */
export function matchesQuery(record, rawQuery) {
  const q = String(rawQuery || '').trim().toLowerCase();
  if (!q) return true;
  const haystacks = [
    record.title,
    record.username,
    record.url,
    record.groupPath,
    (record.tags || []).join(' '),
    record.entryType,
  ];
  return haystacks.some((h) => String(h || '').toLowerCase().includes(q));
}

export function sortSummaries(a, b) {
  return String(a.title || '').toLowerCase().localeCompare(String(b.title || '').toLowerCase());
}
