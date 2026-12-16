/* Painel lateral da extensão (única interface; abre pelo clique no ícone).
   Fluxo: escolher a pasta dos cofres → dropdown de .kdbx → senha mestra
   (+ arquivo-chave) → lista/busca → copiar/revelar/TOTP.
   A descriptografia acontece nesta página; a sessão descriptografada mora
   no background (memória), servindo somente o painel lateral. */

import { openVault } from './kdbx-session.js';
import {
  supportsDirectoryPicker,
  pickDirectoryHandle,
  loadSavedHandle,
  handlePermission,
  listVaultFilesFromHandle,
  listVaultFilesFromFileList,
  folderNameFromFileList,
} from './folder.js';

const api = globalThis.browser || globalThis.chrome;
const $ = (id) => document.getElementById(id);

const els = {
  btnLock: $('btn-lock'),
  toast: $('toast'),
  folderSection: $('folder-section'),
  btnPickFolder: $('btn-pick-folder'),
  btnSavedFolder: $('btn-saved-folder'),
  folderName: $('folder-name'),
  dirInput: $('dir-input'),
  vaultSection: $('vault-section'),
  vaultSelect: $('vault-select'),
  vaultEmpty: $('vault-empty'),
  unlockSection: $('unlock-section'),
  unlockForm: $('unlock-form'),
  masterPassword: $('master-password'),
  btnKeyfile: $('btn-keyfile'),
  keyfileInput: $('keyfile-input'),
  keyfileName: $('keyfile-name'),
  unlockError: $('unlock-error'),
  btnUnlock: $('btn-unlock'),
  browserSection: $('browser-section'),
  vaultTitle: $('vault-title'),
  btnSwitchVault: $('btn-switch-vault'),
  searchInput: $('search-input'),
  lockTimeout: $('lock-timeout'),
  entryList: $('entry-list'),
  entryEmpty: $('entry-empty'),
  detailSection: $('detail-section'),
  btnBack: $('btn-back'),
  detailType: $('detail-type'),
  detailTitle: $('detail-title'),
  detailBody: $('detail-body'),
  detailError: $('detail-error'),
  totpBox: $('totp-box'),
  totpCode: $('totp-code'),
  totpBarFill: $('totp-bar-fill'),
  totpMeta: $('totp-meta'),
  totpCopy: $('totp-copy'),
};

const TYPE_LABELS = {
  login: 'Login',
  cartao: 'Cartão bancário',
  email: 'Conta de e-mail',
  servidor: 'Servidor',
  wifi: 'Wi-Fi',
  licenca: 'Licença de software',
  documento: 'Documento',
  ssh: 'Chave SSH',
  crypto: 'Carteira crypto',
  outro: 'Outro',
};

let vaultFiles = [];
let folderName = '';
let savedHandle = null;
let keyfileBuffer = null;
let currentDetail = null;
let currentTotp = null;
let revealTimer = null;
let clipboardTimer = null;
let totpTimer = null;
let toastTimer = null;
let shownPassword = false;

const MASK = '••••••••••';

/* Ícones em SVG (sem emojis). Traço 24px estilo Lucide via currentColor. */
const ICON_PATHS = {
  copy: '<rect x="9" y="9" width="13" height="13" rx="2"/><path d="M5 15H4a2 2 0 0 1-2-2V4a2 2 0 0 1 2-2h9a2 2 0 0 1 2 2v1"/>',
  eye: '<path d="M2 12s3.5-7 10-7 10 7 10 7-3.5 7-10 7-10-7-10-7Z"/><circle cx="12" cy="12" r="3"/>',
  eyeOff:
    '<path d="M9.88 9.88a3 3 0 1 0 4.24 4.24"/><path d="M10.73 5.08A10.4 10.4 0 0 1 12 5c6.5 0 10 7 10 7a13.16 13.16 0 0 1-1.67 2.68"/><path d="M6.61 6.61A13.5 13.5 0 0 0 2 12s3.5 7 10 7a9.74 9.74 0 0 0 5.39-1.61"/><line x1="2" x2="22" y1="2" y2="22"/>',
  star: '<path d="M12 2l3.09 6.26L22 9.27l-5 4.87 1.18 6.88L12 17.77l-6.18 3.25L7 14.14 2 9.27l6.91-1.01z"/>',
};

function icon(name, cls = '') {
  const filled = name === 'star';
  return `<svg class="icon ${cls}" viewBox="0 0 24 24" fill="${filled ? 'currentColor' : 'none'}" stroke="${filled ? 'none' : 'currentColor'}" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">${ICON_PATHS[name] || ''}</svg>`;
}

function escapeHtml(value) {
  return String(value ?? '')
    .replaceAll('&', '&amp;')
    .replaceAll('<', '&lt;')
    .replaceAll('>', '&quot;')
    .replaceAll('"', '&quot;')
    .replaceAll("'", '&#39;');
}

function send(msg) {
  return new Promise((resolve) => {
    let done = false;
    const finish = (v) => {
      if (!done) {
        done = true;
        resolve(v || {});
      }
    };
    try {
      const p = api.runtime.sendMessage(msg, (res) =>
        finish(api.runtime.lastError ? { error: 'NO_BG' } : res),
      );
      if (p && typeof p.then === 'function') p.then(finish, () => finish({ error: 'NO_BG' }));
    } catch {
      finish({ error: 'NO_BG' });
    }
  });
}

function activity() {
  send({ type: 'session:activity' }).catch(() => {});
}

function toast(text) {
  els.toast.textContent = text;
  els.toast.hidden = false;
  clearTimeout(toastTimer);
  toastTimer = setTimeout(() => {
    els.toast.hidden = true;
  }, 2600);
}

function scheduleClipboardClear() {
  clearTimeout(clipboardTimer);
  clipboardTimer = setTimeout(() => {
    navigator.clipboard?.writeText('').catch(() => {});
  }, 30000);
}

async function copyText(text, what = 'Copiado') {
  try {
    await navigator.clipboard.writeText(String(text));
    toast(`${what} — a área de transferência será limpa em 30 s se a extensão continuar aberta.`);
    scheduleClipboardClear();
  } catch {
    toast('Não foi possível copiar para a área de transferência.');
  }
  activity();
}

/* ------------------------- Estados de tela ------------------------- */

function showLockedFlow() {
  els.btnLock.hidden = true;
  els.browserSection.hidden = true;
  els.detailSection.hidden = true;
  els.folderSection.hidden = false;
  const hasFiles = vaultFiles.length > 0;
  els.vaultSection.hidden = !hasFiles && !folderName;
  els.vaultEmpty.hidden = hasFiles || !folderName;
  els.unlockSection.hidden = !hasFiles;
  stopTotpTicker();
  hideReveal();
  currentDetail = null;
}

function showBrowser(vaultName) {
  els.btnLock.hidden = false;
  els.folderSection.hidden = true;
  els.vaultSection.hidden = true;
  els.unlockSection.hidden = true;
  els.detailSection.hidden = true;
  els.browserSection.hidden = false;
  els.vaultTitle.textContent = vaultName || '';
  refreshList();
}

async function onSessionLocked(reason) {
  hideReveal();
  stopTotpTicker();
  currentDetail = null;
  showLockedFlow();
  if (reason) toast(reason);
  // Observação: no Firefox os File objetos só vivem nesta página; ao
  // reabrir o painel será preciso escolher a pasta novamente.
}

/* ------------------------------ Pasta ------------------------------ */

function applyVaultFiles(files, name) {
  vaultFiles = files;
  folderName = name || '';
  els.folderName.textContent = folderName;
  const select = els.vaultSelect;
  select.innerHTML = '';
  for (const f of files) {
    const opt = document.createElement('option');
    opt.value = f.fileName;
    opt.textContent = f.stem;
    select.appendChild(opt);
  }
  els.vaultEmpty.hidden = files.length > 0;
  els.vaultSection.hidden = false;
  els.unlockSection.hidden = files.length === 0;
  if (files.length) {
    select.value = files[0].fileName;
    api.storage.local
      .get('lastVaultFileName')
      .then((stored) => {
        const last = stored && stored.lastVaultFileName;
        if (last && files.some((f) => f.fileName === last)) select.value = last;
      })
      .catch(() => {});
  }
}

async function applyHandle(handle) {
  const files = await listVaultFilesFromHandle(handle);
  applyVaultFiles(files, handle.name || '');
}

async function useSavedFolder(requestPermission) {
  const handle = savedHandle || (await loadSavedHandle());
  if (!handle) return false;
  const perm = await handlePermission(handle, requestPermission);
  if (perm !== 'granted') {
    savedHandle = handle;
    els.btnSavedFolder.hidden = false;
    return false;
  }
  els.btnSavedFolder.hidden = true;
  await applyHandle(handle);
  return true;
}

els.btnPickFolder.addEventListener('click', async () => {
  activity();
  if (supportsDirectoryPicker()) {
    try {
      const handle = await pickDirectoryHandle();
      els.btnSavedFolder.hidden = true;
      await applyHandle(handle);
    } catch {
      /* usuário cancelou */
    }
  } else {
    els.dirInput.click();
  }
});

els.btnSavedFolder.addEventListener('click', async () => {
  activity();
  await useSavedFolder(true);
});

els.dirInput.addEventListener('change', () => {
  const files = els.dirInput.files;
  applyVaultFiles(listVaultFilesFromFileList(files), folderNameFromFileList(files));
  els.dirInput.value = '';
});

/* --------------------------- Desbloqueio --------------------------- */

els.btnKeyfile.addEventListener('click', () => els.keyfileInput.click());
els.keyfileInput.addEventListener('change', async () => {
  const file = els.keyfileInput.files && els.keyfileInput.files[0];
  if (!file) return;
  keyfileBuffer = await file.arrayBuffer();
  els.keyfileName.textContent = file.name;
  els.keyfileInput.value = '';
});

els.unlockForm.addEventListener('submit', async (ev) => {
  ev.preventDefault();
  activity();
  const entry = vaultFiles.find((f) => f.fileName === els.vaultSelect.value);
  els.unlockError.hidden = true;
  if (!entry) {
    els.unlockError.textContent = 'Escolha um cofre na lista.';
    els.unlockError.hidden = false;
    return;
  }
  const password = els.masterPassword.value;
  els.btnUnlock.disabled = true;
  const original = els.btnUnlock.textContent;
  els.btnUnlock.textContent = 'Abrindo cofre…';
  try {
    const bytes = await entry.readBytes();
    const records = await openVault(bytes, password, keyfileBuffer);
    const res = await send({ type: 'session:set', vaultName: entry.stem, records });
    if (res.error || !res.unlocked) throw new Error('Não foi possível iniciar a sessão. Tente novamente.');
    await api.storage.local.set({ lastVaultFileName: entry.fileName });
    els.masterPassword.value = '';
    keyfileBuffer = null;
    els.keyfileName.textContent = 'Nenhum arquivo-chave';
    showBrowser(entry.stem);
  } catch (err) {
    els.unlockError.textContent = err && err.message ? err.message : 'Não foi possível abrir o cofre.';
    els.unlockError.hidden = false;
  } finally {
    els.btnUnlock.disabled = false;
    els.btnUnlock.textContent = original;
  }
});

/* ------------------------------ Lista ------------------------------ */

async function refreshList() {
  const res = await send({ type: 'entries:list', query: els.searchInput.value });
  if (res.error === 'LOCKED') {
    onSessionLocked('Cofre bloqueado.');
    return;
  }
  const entries = res.entries || [];
  els.entryEmpty.hidden = entries.length > 0;
  els.entryList.innerHTML = entries
    .map((e) => {
      const badges = [
        e.favorite ? `<span class="badge">${icon('star', 'sm')}favorita</span>` : '',
        e.hasTotp ? '<span class="badge">2FA</span>' : '',
        e.expired ? '<span class="badge">expirada</span>' : '',
      ].join('');
      const sub = [e.username, e.groupPath].filter(Boolean).join(' · ');
      return `<li><button type="button" class="entry-row" data-entry-id="${escapeHtml(e.id)}">
        <span class="entry-title">${escapeHtml(e.title || '(sem título)')} ${badges}</span>
        <span class="entry-sub">${escapeHtml(sub || '—')}</span>
      </button></li>`;
    })
    .join('');
}

els.entryList.addEventListener('click', (ev) => {
  const btn = ev.target.closest('[data-entry-id]');
  if (!btn) return;
  activity();
  openDetail(btn.dataset.entryId);
});

let searchDebounce = null;
els.searchInput.addEventListener('input', () => {
  activity();
  clearTimeout(searchDebounce);
  searchDebounce = setTimeout(refreshList, 120);
});

/* ------------------------------ Detalhe ----------------------------- */

function hideReveal() {
  shownPassword = false;
  clearTimeout(revealTimer);
  const span = $('detail-password-value');
  if (span) {
    span.textContent = MASK;
    span.classList.remove('revealed');
  }
  const btn = $('btn-reveal-password');
  if (btn) btn.innerHTML = `${icon('eye', 'sm')}<span>Mostrar</span>`;
}

function fieldBlock(label, value, actions, opts = {}) {
  const cls = ['field-value', opts.mono ? 'mono' : '', opts.secret ? 'secret-value' : '']
    .filter(Boolean)
    .join(' ');
  return `<div class="field-block">
    <div class="field-head">
      <span class="field-head-label">${escapeHtml(label)}</span>
      <span class="field-actions">${actions}</span>
    </div>
    <div class="${cls}">${escapeHtml(value || '—')}</div>
  </div>`;
}

function copyBtn(action, title = 'Copiar') {
  return `<button type="button" class="btn ghost sm" data-action="${action}" title="${title}" aria-label="${title}">${icon('copy', 'sm')}</button>`;
}

async function openDetail(id) {
  const res = await send({ type: 'entry:detail', id });
  if (res.error === 'LOCKED') {
    onSessionLocked('Cofre bloqueado.');
    return;
  }
  if (res.error || !res.detail) {
    toast('Não foi possível abrir a entrada.');
    return;
  }
  currentDetail = res.detail;
  const d = currentDetail;
  els.browserSection.hidden = true;
  els.detailSection.hidden = false;
  els.detailError.hidden = true;
  els.detailTitle.textContent = d.title || '(sem título)';
  els.detailType.textContent = TYPE_LABELS[d.entryType] || d.entryType || 'Login';

  const extraFields = (d.fields || [])
    .map(
      (f, i) =>
        `<div class="field-block">
          <div class="field-head">
            <span class="field-head-label">${escapeHtml(f.name)}</span>
            <span class="field-actions">
              <button type="button" class="btn ghost sm" data-action="copy-field" data-index="${i}" title="Copiar" aria-label="Copiar">${icon('copy', 'sm')}</button>
              ${f.protected ? `<button type="button" class="btn ghost sm" data-action="reveal-field" data-index="${i}" title="Mostrar/ocultar" aria-label="Mostrar ou ocultar">${icon('eye', 'sm')}</button>` : ''}
            </span>
          </div>
          <div class="field-value mono${f.protected ? ' secret-value' : ''}" data-field-value="${i}">${f.protected ? MASK : escapeHtml(f.value)}</div>
        </div>`,
    )
    .join('');

  els.detailBody.innerHTML = `
    <div class="detail-section-title">Credenciais</div>
    ${fieldBlock('Usuário', d.username, copyBtn('copy-username', 'Copiar usuário'))}
    <div class="field-block">
      <div class="field-head">
        <span class="field-head-label">Senha</span>
        <span class="field-actions">
          <button type="button" class="btn ghost sm" id="btn-reveal-password" data-action="reveal-password">${icon('eye', 'sm')}<span>Mostrar</span></button>
          ${copyBtn('copy-password', 'Copiar senha')}
        </span>
      </div>
      <div class="field-value mono secret-value" id="detail-password-value">${MASK}</div>
    </div>
    ${d.url ? fieldBlock('URL', d.url, copyBtn('copy-url', 'Copiar URL'), { mono: true }) : ''}
    ${d.groupPath ? fieldBlock('Grupo', d.groupPath, '') : ''}
    ${extraFields}
    ${d.notes ? `<div class="detail-section-title">Observações</div><p class="notes-text">${escapeHtml(d.notes)}</p>` : ''}
    ${(d.tags || []).length ? fieldBlock('Tags', d.tags.join(', '), '') : ''}
  `;
  shownPassword = false;

  stopTotpTicker();
  if (d.hasTotp) {
    els.totpBox.hidden = false;
    tickTotp();
    totpTimer = setInterval(tickTotp, 1000);
  } else {
    els.totpBox.hidden = true;
  }
}

function stopTotpTicker() {
  if (totpTimer) {
    clearInterval(totpTimer);
    totpTimer = null;
  }
  currentTotp = null;
}

async function tickTotp() {
  if (!currentDetail) return;
  const res = await send({ type: 'entry:totp', id: currentDetail.id });
  if (res.error === 'LOCKED') {
    onSessionLocked('Cofre bloqueado.');
    return;
  }
  if (!res.totp) {
    els.totpCode.textContent = 'indisponível';
    return;
  }
  currentTotp = res.totp;
  const code = res.totp.code;
  els.totpCode.textContent = code.length > 3 ? `${code.slice(0, 3)} ${code.slice(3)}` : code;
  const pct = res.totp.period > 0 ? Math.round((res.totp.validFor / res.totp.period) * 100) : 0;
  els.totpBarFill.style.width = `${pct}%`;
  els.totpMeta.textContent = `${res.totp.algorithm} · ${res.totp.digits} dígitos · ${res.totp.validFor}s`;
}

els.detailBody.addEventListener('click', async (ev) => {
  const btn = ev.target.closest('[data-action]');
  if (!btn || !currentDetail) return;
  const action = btn.dataset.action;
  activity();
  if (action === 'copy-username') {
    copyText(currentDetail.username, 'Usuário copiado');
  } else if (action === 'copy-url') {
    copyText(currentDetail.url, 'URL copiada');
  } else if (action === 'copy-password' || action === 'reveal-password') {
    const res = await send({ type: 'entry:password', id: currentDetail.id });
    if (res.error === 'LOCKED') {
      onSessionLocked('Cofre bloqueado.');
      return;
    }
    const value = res.value || '';
    if (action === 'copy-password') {
      copyText(value, 'Senha copiada');
    } else if (shownPassword) {
      hideReveal();
    } else {
      shownPassword = true;
      const span = $('detail-password-value');
      if (span) {
        span.textContent = value || '—';
        span.classList.add('revealed');
      }
      btn.innerHTML = `${icon('eyeOff', 'sm')}<span>Ocultar</span>`;
      clearTimeout(revealTimer);
      revealTimer = setTimeout(hideReveal, 15000);
    }
  } else if (action === 'copy-field') {
    const f = (currentDetail.fields || [])[Number(btn.dataset.index)];
    if (f) copyText(f.value, 'Copiado');
  } else if (action === 'reveal-field') {
    const f = (currentDetail.fields || [])[Number(btn.dataset.index)];
    const span = els.detailBody.querySelector(`[data-field-value="${btn.dataset.index}"]`);
    if (f && span) {
      const masked = span.textContent.startsWith('•');
      span.textContent = masked ? f.value : MASK;
      span.classList.toggle('revealed', masked);
      btn.innerHTML = icon(masked ? 'eyeOff' : 'eye', 'sm');
    }
  }
});

els.totpCopy.addEventListener('click', () => {
  if (currentTotp) copyText(currentTotp.code, 'Código copiado');
});

els.btnBack.addEventListener('click', () => {
  activity();
  stopTotpTicker();
  hideReveal();
  currentDetail = null;
  els.detailSection.hidden = true;
  els.browserSection.hidden = false;
});

/* ------------------------- Bloquear / trocar ------------------------ */

els.btnLock.addEventListener('click', async () => {
  await send({ type: 'session:lock' });
  onSessionLocked('Cofre bloqueado.');
});

els.btnSwitchVault.addEventListener('click', async () => {
  await send({ type: 'session:lock' });
  onSessionLocked();
  // Sem arquivos em memória (Firefox, página nova): pede a pasta de novo.
  if (!vaultFiles.length) {
    els.folderSection.scrollIntoView?.();
  }
  els.masterPassword.focus();
});

els.lockTimeout.addEventListener('change', async () => {
  const minutes = Number(els.lockTimeout.value);
  await send({ type: 'session:settings', lockAfterMinutes: minutes });
  toast(`Bloqueio automático em ${minutes} min de inatividade.`);
});

/* ------------------------------ Inicial ----------------------------- */

api.runtime.onMessage.addListener((msg) => {
  if (msg && msg.type === 'session:locked') onSessionLocked('Cofre bloqueado por inatividade.');
});

// Ping periódico: mantém o worker do background vivo enquanto esta página
// está aberta (sem renovar o prazo de inatividade).
setInterval(() => {
  send({ type: 'session:ping' }).then((res) => {
    if (res && res.unlocked === false && !els.browserSection.hidden) {
      onSessionLocked('Cofre bloqueado.');
    }
  });
}, 15000);

(async function init() {
  try {
    const stored = await api.storage.local.get('lockAfterMinutes');
    if (stored && stored.lockAfterMinutes) els.lockTimeout.value = String(Number(stored.lockAfterMinutes));
  } catch {}

  const state = await send({ type: 'session:state' });
  if (state.unlocked) {
    showBrowser(state.vaultName || '');
  } else {
    showLockedFlow();
  }

  if (supportsDirectoryPicker()) {
    await useSavedFolder(false);
  }
  setTimeout(() => els.masterPassword.focus(), 50);
})();
