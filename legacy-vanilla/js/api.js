/* Camada de API: única ponte entre a interface e o backend Rust (Tauri IPC).
   Nenhuma lógica criptográfica ou segredo é tratado aqui além do transporte
   local sob demanda (ex.: revelar/copiar senha de uma entrada). */

const T = window.__TAURI__ || {};
export const core = T.core || {};
export const dialog = T.dialog || {};
export const twindow = T.window || {};
export const tevent = T.event || {};

export async function invoke(cmd, args = {}) {
  try {
    return await core.invoke(cmd, args);
  } catch (e) {
    // Erros tipados do backend chegam como "CODIGO: mensagem". Expomos
    // `err.code` para tratamento específico (ex.: EXTERNAL_CHANGE) sem
    // vazar o prefixo para o usuário.
    if (typeof e === "string") {
      const m = e.match(/^([A-Z_]+):\s*([\s\S]*)$/);
      if (m) {
        const err = new Error(m[2]);
        err.code = m[1];
        if (m[1] === "EXTERNAL_CHANGE") {
          window.dispatchEvent(new CustomEvent("kpx:external-change", { detail: { message: m[2] } }));
        }
        throw err;
      }
    }
    throw e;
  }
}

/* ------------------------- Estado global da UI ------------------------- */

export const S = {
  settings: null,
  vault: null, // VaultInfo | null
  page: "dashboard",
  tree: null, // GroupNode raiz
  selectedGroupId: null,
  selectedEntryId: null,
  detail: null, // EntryDetail da entrada selecionada
  detailPassword: null, // revelada sob demanda, limpa ao trocar de entrada
  detailRecoveryPhrase: null, // idem (carteiras crypto): nunca persistir
  detailWalletPassphrase: null,
  expandedGroups: new Set(),
  vaultFilter: "",
  vaultSort: "title",
  onlyFavorites: false,
  genHistory: [],
  totpTimer: null,
  lastActivity: Date.now(),
  sidebarCollapsed: false,
};

export async function loadSettings() {
  S.settings = await invoke("settings_get");
  S.sidebarCollapsed = !!S.settings.sidebar_collapsed;
  applyUiScale(S.settings.ui_scale);
  applyTheme(S.settings.theme);
  return S.settings;
}

export async function saveSettings(patch = {}) {
  const next = { ...S.settings, ...patch };
  S.settings = await invoke("settings_update", { settings: next });
  applyUiScale(S.settings.ui_scale);
  applyTheme(S.settings.theme);
  return S.settings;
}

export function applyUiScale(scale) {
  const app = document.getElementById("app");
  if (app) app.style.zoom = String(Number(scale || "100") / 100);
}

let themeMqBound = false;
export function applyTheme(theme) {
  const pref = ["dark", "light", "system"].includes(theme) ? theme : "dark";
  const mq = window.matchMedia?.("(prefers-color-scheme: light)");
  const resolved = pref === "system" ? (mq?.matches ? "light" : "dark") : pref;
  document.documentElement.dataset.theme = resolved;
  document.documentElement.dataset.themePref = pref;
  if (!themeMqBound && mq) {
    themeMqBound = true;
    mq.addEventListener?.("change", () => {
      if (document.documentElement.dataset.themePref === "system") applyTheme("system");
    });
  }
}

export async function refreshVaultInfo() {
  S.vault = await invoke("vault_info");
  return S.vault;
}

export async function refreshTree() {
  S.tree = await invoke("entries_tree");
  return S.tree;
}

export async function refreshAll() {
  await refreshVaultInfo();
  if (S.vault && S.vault.open && !S.vault.locked) {
    S.tree = await invoke("entries_tree");
  }
}

/* ------------------------------ Diálogos ------------------------------- */

export async function pickOpenFile(title, filters) {
  if (!dialog.open) throw new Error("Diálogos de arquivo indisponíveis nesta plataforma.");
  const path = await dialog.open({
    title,
    multiple: false,
    directory: false,
    filters: filters || [],
  });
  return path || null;
}

export async function pickOpenDirectory(title) {
  if (!dialog.open) throw new Error("Diálogos de arquivo indisponíveis.");
  const path = await dialog.open({ title, multiple: false, directory: true });
  return path || null;
}

export async function pickSaveFile(title, defaultPath, filters) {
  if (!dialog.save) throw new Error("Diálogos de arquivo indisponíveis.");
  const path = await dialog.save({ title, defaultPath, filters: filters || [] });
  return path || null;
}

/* --------------------------- Utilitários ------------------------------- */

export function escapeHtml(value) {
  return String(value ?? "")
    .replaceAll("&", "&amp;")
    .replaceAll("<", "&lt;")
    .replaceAll(">", "&gt;")
    .replaceAll('"', "&quot;")
    .replaceAll("'", "&#39;");
}

export function formatDateTime(iso) {
  if (!iso) return "—";
  const d = new Date(iso);
  if (Number.isNaN(d.getTime())) return iso;
  return d.toLocaleString("pt-BR", {
    day: "2-digit",
    month: "2-digit",
    year: "numeric",
    hour: "2-digit",
    minute: "2-digit",
  });
}

export function formatDate(iso) {
  if (!iso) return "—";
  const d = new Date(iso);
  if (Number.isNaN(d.getTime())) return iso;
  return d.toLocaleDateString("pt-BR");
}

export function flattenGroups(node, depth = 0, out = []) {
  if (!node) return out;
  out.push({ ...node, depth });
  for (const child of node.children || []) flattenGroups(child, depth + 1, out);
  return out;
}

export function collectEntries(node, out = []) {
  if (!node) return out;
  for (const e of node.entries || []) out.push(e);
  for (const c of node.children || []) collectEntries(c, out);
  return out;
}

export function findGroup(node, id) {
  if (!node) return null;
  if (node.id === id) return node;
  for (const c of node.children || []) {
    const f = findGroup(c, id);
    if (f) return f;
  }
  return null;
}

export function findEntrySummary(node, id) {
  if (!node) return null;
  for (const e of node.entries || []) if (e.id === id) return e;
  for (const c of node.children || []) {
    const f = findEntrySummary(c, id);
    if (f) return f;
  }
  return null;
}

export async function copyText(text, what = "Copiado") {
  const secs = S.settings ? Number(S.settings.clipboard_clear_seconds || 0) : 0;
  await invoke("copy_secret", {
    text: String(text),
    vaultId: S.vault?.id || "",
    clearAfterSecs: secs > 0 ? secs : null,
  });
  await invoke("secretRecordClipboardCopy", {
    vaultId: S.vault?.id || "",
    text: String(text),
  });
  return what;
}

/* ------------------------- Security Center ------------------------------- */

export async function securityStatus() {
  return await invoke("secret_security_status");
}

export async function securityRecentEvents(limit = 50) {
  return await invoke("secret_recent_events", { limit });
}

export async function securityLockAll() {
  return await invoke("secret_lock_all");
}

export async function securityCleanupClipboard(vaultId) {
  return await invoke("secret_cleanup_clipboard", { vaultId });
}

export async function securityUnlockVault(vaultId, password, keyfileBytes) {
  return await invoke("secret_unlock_vault", { vaultId, password, keyfileBytes });
}

export async function securityClipboardDefaultClearSecs() {
  return await invoke("secret_clipboard_default_clear_secs");
}

/* Tipos de entrada e seus ícones Lucide locais. */
export const ENTRY_TYPES = [
  { id: "login", label: "Login", icon: "key-round" },
  { id: "cartao", label: "Cartão bancário", icon: "credit-card" },
  { id: "email", label: "Conta de e-mail", icon: "mail" },
  { id: "servidor", label: "Servidor", icon: "server" },
  { id: "wifi", label: "Wi-Fi", icon: "wifi" },
  { id: "licenca", label: "Licença de software", icon: "scroll-text" },
  { id: "documento", label: "Documento", icon: "file-text" },
  { id: "ssh", label: "Chave SSH", icon: "fingerprint" },
  { id: "crypto", label: "Carteira crypto", icon: "wallet" },
  { id: "outro", label: "Outro", icon: "sparkles" },
];

export function entryTypeMeta(id) {
  return ENTRY_TYPES.find((t) => t.id === id) || ENTRY_TYPES[0];
}
