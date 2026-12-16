/* Background (service worker Chromium / event page Firefox).
   Detém a sessão do cofre SOMENTE em memória: registros descriptografados
   nunca vão para storage. Se este contexto for encerrado pelo navegador,
   a sessão se perde e tudo volta a bloqueado (falha segura). */

import { toSummary, toDetail, matchesQuery, sortSummaries } from './records.js';
import { parseOtpField, computeTotp } from './totp.js';

const api = globalThis.browser || globalThis.chrome;

// Sem popup: clicar no ícone da extensão abre diretamente o sidepanel.
try {
  const r = api.sidePanel?.setPanelBehavior?.({ openPanelOnActionClick: true });
  if (r && typeof r.catch === 'function') r.catch(() => {});
} catch {}
const ALLOWED_LOCK_MINUTES = [1, 5, 15];
const DEFAULT_LOCK_MINUTES = 5;

let session = null; // { vaultName, records: [], lockAfterMs, lastActivity }

function normalizeLockMinutes(value) {
  const n = Number(value);
  return ALLOWED_LOCK_MINUTES.includes(n) ? n : DEFAULT_LOCK_MINUTES;
}

function lockSession() {
  session = null;
}

function checkAutoLock() {
  if (session && Date.now() - session.lastActivity > session.lockAfterMs) {
    lockSession();
    return true;
  }
  return false;
}

function touchActivity() {
  if (session) session.lastActivity = Date.now();
}

function findRecord(id) {
  if (!session) return null;
  return session.records.find((r) => r.id === id) || null;
}

async function handleMessage(msg) {
  const type = msg && msg.type;

  switch (type) {
    case 'session:set': {
      const lockMinutes = normalizeLockMinutes(
        msg.lockAfterMinutes ?? (await api.storage.local.get('lockAfterMinutes'))?.lockAfterMinutes,
      );
      session = {
        vaultName: String(msg.vaultName || ''),
        records: Array.isArray(msg.records) ? msg.records : [],
        lockAfterMs: lockMinutes * 60 * 1000,
        lastActivity: Date.now(),
      };
      await api.storage.local.set({ lockAfterMinutes: lockMinutes });
      return { unlocked: true, vaultName: session.vaultName };
    }

    case 'session:state': {
      checkAutoLock();
      return {
        unlocked: !!session,
        vaultName: session ? session.vaultName : '',
        lockAfterMinutes: session ? session.lockAfterMs / 60000 : DEFAULT_LOCK_MINUTES,
      };
    }

    case 'session:lock': {
      lockSession();
      return { unlocked: false };
    }

    case 'session:settings': {
      const lockMinutes = normalizeLockMinutes(msg.lockAfterMinutes);
      await api.storage.local.set({ lockAfterMinutes: lockMinutes });
      if (session) session.lockAfterMs = lockMinutes * 60 * 1000;
      return { lockAfterMinutes: lockMinutes };
    }

    case 'session:activity': {
      // Atividade real do usuário na UI (cliques/busca/copiar): renova o prazo.
      // O ping de keepalive NÃO passa por aqui.
      if (!checkAutoLock()) touchActivity();
      return { unlocked: !!session };
    }

    case 'entries:list': {
      if (checkAutoLock() || !session) return { error: 'LOCKED' };
      const summaries = session.records
        .filter((r) => matchesQuery(r, msg.query || ''))
        .map(toSummary)
        .sort(sortSummaries);
      touchActivity();
      return { entries: summaries };
    }

    case 'entry:detail': {
      if (checkAutoLock() || !session) return { error: 'LOCKED' };
      const record = findRecord(msg.id);
      if (!record) return { error: 'NOT_FOUND' };
      touchActivity();
      return { detail: toDetail(record) };
    }

    case 'entry:password': {
      if (checkAutoLock() || !session) return { error: 'LOCKED' };
      const record = findRecord(msg.id);
      if (!record) return { error: 'NOT_FOUND' };
      touchActivity();
      return { value: record.password || '' };
    }

    case 'entry:totp': {
      if (checkAutoLock() || !session) return { error: 'LOCKED' };
      const record = findRecord(msg.id);
      if (!record) return { error: 'NOT_FOUND' };
      const parsed = parseOtpField(record.otp || '');
      if (!parsed) return { error: 'NO_TOTP' };
      touchActivity();
      try {
        return { totp: await computeTotp(parsed) };
      } catch {
        return { error: 'BAD_TOTP' };
      }
    }

    default:
      return { error: 'UNKNOWN_TYPE' };
  }
}

api.runtime.onMessage.addListener((msg, sender, sendResponse) => {
  // Keepalive: qualquer mensagem desperta o worker; respondemos de forma
  // síncrona quando possível para não segurarmos o canal.
  if (msg && msg.type === 'session:ping') {
    checkAutoLock();
    sendResponse({ unlocked: !!session });
    return;
  }
  handleMessage(msg)
    .then((res) => sendResponse(res))
    .catch(() => sendResponse({ error: 'INTERNAL' }));
  return true;
});

api.runtime.onInstalled?.addListener?.(() => {
  api.alarms?.create('keypassxd-autolock', { periodInMinutes: 1 });
});
api.alarms?.create('keypassxd-autolock', { periodInMinutes: 1 });
api.alarms?.onAlarm?.addListener?.((alarm) => {
  if (alarm.name !== 'keypassxd-autolock') return;
  if (checkAutoLock()) {
    api.runtime.sendMessage({ type: 'session:locked' }).catch(() => {});
  }
});
