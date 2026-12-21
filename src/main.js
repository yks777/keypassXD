/* KeyPassXD — shell principal, roteamento de páginas, atalhos e bloqueio
   automático. Toda a lógica sensível vive no backend Rust. */

import {
  S,
  invoke,
  loadSettings,
  saveSettings,
  refreshVaultInfo,
  escapeHtml,
  findEntrySummary,
  entryTypeMeta,
  pickSaveFile,
  tevent,
} from "./js/api.js";
import { icon } from "./js/icons.js";
import { toast, toastError, hasOpenModal, closeTopModal, confirmDialog, openModal } from "./js/ui.js";
import { renderDashboard } from "./js/dashboard.js";
import { renderVaultPage, renderGroupTree, selectGroup, selectEntry, openEntryEditor, openGroupModal } from "./js/vault.js";
import { renderGenerator } from "./js/generator.js";
import { renderReports } from "./js/reports.js";
import { renderBackup } from "./js/backup.js";
import { renderSettings } from "./js/settings.js";
import { renderHelp, renderAbout } from "./js/misc.js";
import { showScreen, renderWelcome, renderLockScreen, renderOpenScreen, ensureVaultsDirConfigured, createVaultModal, openVaultModal } from "./js/welcome.js";
import { init as cpInit, toggle as cpToggle } from "./js/command-palette.js";
import { mountAsciiField } from "./js/ascii-field.js";

const contentEl = () => document.getElementById("page-content");
const FLUSH_PAGES = new Set(["vault"]);

const PAGE_TITLES = {
  dashboard: "Dashboard",
  vault: "Meu Cofre",
  generator: "Gerador de Senhas",
  reports: "Relatórios",
  backup: "Backup",
  settings: "Configurações",
  help: "Ajuda",
  about: "Sobre",
};

const HASH_PAGES = new Set(Object.keys(PAGE_TITLES));

function pageFromHash() {
  const raw = decodeURIComponent(location.hash.replace(/^#\/?/, "").split("?")[0]);
  return HASH_PAGES.has(raw) ? raw : "dashboard";
}

function syncHash(page) {
  const target = `#/${page}`;
  if (location.hash === target) return;
  history.pushState(null, "", target);
}

function updateDockActive(page) {
  document.querySelectorAll("[data-page]").forEach((b) => {
    const active = b.dataset.page === page;
    b.classList.toggle("active", active);
    if (b.classList.contains("dock-item")) {
      if (active) b.setAttribute("aria-current", "page");
      else b.removeAttribute("aria-current");
    }
  });
}

function handleHashRoute() {
  const page = pageFromHash();
  if (page === S.page && S.vault?.open && !S.vault.locked) return;
  navigate(page);
}

async function navigate(page, entryId = null, opts = {}) {
  if (!S.vault || !S.vault.open || S.vault.locked) return;
  S.page = page;
  syncHash(page);
  updateDockActive(page);
  const crumb = document.getElementById("header-page");
  if (crumb) crumb.textContent = PAGE_TITLES[page] || page;
  const content = contentEl();
  content.classList.toggle("flush", FLUSH_PAGES.has(page));
  content.innerHTML = "";

  if (page === "vault") {
    const wrap = document.createElement("div");
    wrap.id = "vault-page-root";
    wrap.style.cssText = "display:flex;flex:1;min-height:0;width:100%";
    content.appendChild(wrap);
    if (!S.tree) S.tree = await invoke("entries_tree");
    if (!S.selectedGroupId && S.tree) S.selectedGroupId = S.tree.id;
    await renderVaultPage(wrap);
    if (entryId) {
      expandPathToEntry(entryId);
      renderGroupTree();
      selectGroup(S.selectedGroupId);
      await selectEntry(entryId);
    }
  } else {
    const wrap = document.createElement("div");
    wrap.style.cssText = "display:block";
    content.appendChild(wrap);
    try {
      if (page === "dashboard") await renderDashboard(wrap);
      else if (page === "generator") await renderGenerator(wrap);
      else if (page === "reports") await renderReports(wrap);
      else if (page === "backup") await renderBackup(wrap);
      else if (page === "settings") await renderSettings(wrap, opts);
      else if (page === "help") await renderHelp(wrap);
      else if (page === "about") await renderAbout(wrap);
    } catch (err) {
      toastError(err, "Não foi possível carregar a página");
    }
  }
  content.scrollTop = 0;
}

function expandPathToEntry(entryId) {
  const summary = findEntrySummary(S.tree, entryId);
  if (!summary) return;
  S.selectedGroupId = summary.group_id;
  // Expande todos os ancestrais do grupo da entrada.
  const pathTo = (node, target, trail) => {
    trail.push(node.id);
    if (node.id === target) return true;
    for (const c of node.children || []) {
      if (pathTo(c, target, trail)) return true;
    }
    trail.pop();
    return false;
  };
  const trail = [];
  pathTo(S.tree, summary.group_id, trail);
  for (const id of trail) S.expandedGroups.add(id);
}

/* ------------------------------ Chrome ------------------------------- */

function updateChrome() {
  const dot = document.getElementById("status-dot");
  const text = document.getElementById("vault-status-text");
  const saveBtn = document.getElementById("btn-save");
  const mini = document.getElementById("vault-mini-text");
  const miniBox = document.getElementById("vault-mini");
  const v = S.vault;
  if (!v || !v.open) {
    if (text) text.textContent = "sem cofre";
    if (mini) mini.textContent = "Nenhum cofre";
    if (saveBtn) saveBtn.style.display = "none";
    if (miniBox) miniBox.title = S.settings?.vaults_dir || "";
    return;
  }
  const label = v.locked ? `${v.name} (bloqueado)` : v.name;
  if (text) text.textContent = v.dirty ? `${label} · não salvo` : label;
  if (dot) dot.className = `status-dot${v.locked ? " locked" : v.dirty ? " dirty" : ""}`;
  if (saveBtn) saveBtn.style.display = !v.locked && v.dirty ? "" : "none";
  if (mini) mini.textContent = v.locked ? `${v.name} · bloqueado` : `${v.name} · ${v.entries} ${v.entries === 1 ? "senha" : "senhas"}`;
  if (miniBox) miniBox.title = v.path;
}

async function lockVault(reason = "") {
  if (!S.vault?.open || S.vault.locked) return;
  try {
    await invoke("vault_lock");
  } catch {}
  S.vault = await invoke("vault_info");
  S.detailPassword = null;
  S.detailRecoveryPhrase = null;
  S.detailWalletPassphrase = null;
  S.detail = null;
  S.tree = null;
  S.selectedEntryId = null;
  S.selectedGroupId = null;
  S.expandedGroups = new Set();
  S.genHistory = [];
  if (S.totpTimer) {
    clearInterval(S.totpTimer);
    S.totpTimer = null;
  }
  updateChrome();
  renderLockScreen();
  showScreen("lock");
  if (reason) toast("info", "Cofre bloqueado", reason);
}

async function lockFromTray() {
  if (!S.vault?.open || S.vault.locked) return;
  if (S.vault.dirty) {
    try {
      S.vault = await invoke("vault_save");
      await refreshVaultInfo();
      updateChrome();
    } catch {
      const ok = await confirmDialog({
        title: "Alterações não salvas",
        message: "O cofre tem alterações que não puderam ser salvas. Bloquear agora as descarta.",
        confirmLabel: "Descartar e bloquear",
        danger: true,
      });
      if (!ok) return;
    }
  }
  await lockVault("Bloqueado pela bandeja do sistema.");
}

async function enterShell() {
  showScreen(null);
  document.getElementById("shell").style.display = "";
  await refreshVaultInfo();
  updateChrome();
  S.expandedGroups = new Set();
  S.selectedGroupId = null;
  S.selectedEntryId = null;
  S.detail = null;
  try {
    S.tree = await invoke("entries_tree");
  } catch {
    S.tree = null;
  }
  if (S.tree) {
    S.selectedGroupId = S.tree.id;
    S.expandedGroups.add(S.tree.id);
    for (const c of S.tree.children || []) S.expandedGroups.add(c.id);
  }
  await navigate(pageFromHash());
  resetAutoLockTimer();
}

/* ------------------------- Bloqueio automático ------------------------ */

let autoLockTimer = null;
function resetAutoLockTimer() {
  if (autoLockTimer) {
    clearTimeout(autoLockTimer);
    autoLockTimer = null;
  }
  const minutes = Number(S.settings?.auto_lock_minutes || 0);
  if (!minutes || !S.vault?.open || S.vault.locked) return;
  autoLockTimer = setTimeout(() => lockVault("Bloqueio automático por inatividade."), minutes * 60 * 1000);
}

function bindActivityTracking() {
  const bump = () => {
    S.lastActivity = Date.now();
    resetAutoLockTimer();
  };
  for (const ev of ["pointerdown", "keydown", "wheel", "touchstart"]) {
    window.addEventListener(ev, bump, { passive: true });
  }
  window.addEventListener("blur", () => {
    if (S.settings?.lock_on_focus_lost) lockVault("Janela perdeu o foco.");
  });
  document.addEventListener("visibilitychange", () => {
    if (document.hidden && S.settings?.lock_on_minimize) lockVault("Janela minimizada/oculta.");
  });
}

/* ----------------------------- Pesquisa ------------------------------- */

let searchDebounce = null;
function bindGlobalSearch() {
  const input = document.getElementById("global-search");
  const results = document.getElementById("search-results");
  if (!input || !results) return;
  const hide = () => results.style.display = "none";
  input.addEventListener("input", () => {
    clearTimeout(searchDebounce);
    const q = input.value.trim();
    if (!q) {
      hide();
      return;
    }
    searchDebounce = setTimeout(async () => {
      try {
        const items = await invoke("search_entries", { query: q });
        if (!items.length) {
          results.innerHTML = `<div class="small dim" style="padding:10px 12px">Nenhum resultado para “${escapeHtml(q)}”.</div>`;
        } else {
          results.innerHTML = items
            .slice(0, 14)
            .map((e) => {
              const meta = entryTypeMeta(e.entry_type);
              return `
              <button class="search-result-item" data-search-entry="${e.id}">
                ${icon(meta.icon, "sm")}
                <span style="flex:1;min-width:0">
                  <span class="sr-title" style="display:block;overflow:hidden;text-overflow:ellipsis;white-space:nowrap">${escapeHtml(e.title || "(sem título)")}</span>
                  <span class="sr-sub">${escapeHtml(e.username || "—")}${e.group_path ? ` · ${escapeHtml(e.group_path)}` : ""}</span>
                </span>
                ${e.favorite ? icon("star", "sm") : ""}
              </button>`;
            })
            .join("");
          results.querySelectorAll("[data-search-entry]").forEach((btn) =>
            btn.addEventListener("click", () => {
              input.value = "";
              hide();
              navigate("vault", btn.dataset.searchEntry);
            })
          );
        }
        results.style.display = "block";
      } catch {
        hide();
      }
    }, 220);
  });
  input.addEventListener("keydown", (e) => {
    if (e.key === "Enter") {
      const first = results.querySelector("[data-search-entry]");
      if (first) {
        input.value = "";
        hide();
        navigate("vault", first.dataset.searchEntry);
      }
    }
    if (e.key === "Escape") {
      hide();
      input.blur();
    }
  });
  document.addEventListener("mousedown", (e) => {
    if (!e.target.closest(".global-search")) hide();
  });
}

/* ------------------------------ Atalhos ------------------------------- */

function bindShortcuts() {
  document.addEventListener("keydown", async (e) => {
    const mod = e.ctrlKey || e.metaKey;
    if (e.key === "Escape") {
      if (hasOpenModal()) {
        closeTopModal(undefined);
        return;
      }
    }
    if (!mod) return;
    const key = e.key.toLowerCase();
    const shellVisible = document.getElementById("shell")?.style.display !== "none" && S.vault?.open && !S.vault.locked;

    if (key === "f") {
      e.preventDefault();
      document.getElementById("global-search")?.focus();
      document.getElementById("global-search")?.select();
      return;
    }
    if (key === "o" && !shellVisible) {
      e.preventDefault();
      openVaultModal();
      return;
    }
    if (!shellVisible || hasOpenModal()) return;

    if (key === "k") {
      e.preventDefault();
      cpToggle();
      return;
    }
    if (key === "n" && !e.shiftKey) {
      e.preventDefault();
      if (S.page !== "vault") await navigate("vault");
      openEntryEditor(null, S.selectedGroupId);
    } else if (key === "n" && e.shiftKey) {
      e.preventDefault();
      if (S.page !== "vault") await navigate("vault");
      setTimeout(() => document.getElementById("btn-new-group")?.click(), 80);
    } else if (key === "g") {
      e.preventDefault();
      navigate("generator");
    } else if (key === "e") {
      e.preventDefault();
      navigate("backup");
    } else if (key === "s") {
      e.preventDefault();
      await manualSave();
    } else if (key === "b") {
      e.preventDefault();
      lockVault();
    }
  });
}

async function manualSave() {
  try {
    S.vault = await invoke("vault_save");
    updateChrome();
    toast("ok", "Cofre salvo");
  } catch (err) {
    toastError(err, "Não foi possível salvar o cofre");
  }
}

/* --------------------------- Pasta de cofres --------------------------- */

function normalizeVaultPath(p) {
  return String(p || "").replace(/\\/g, "/").replace(/\/+$/, "");
}

async function listVaultsInDir() {
  const dir = S.settings?.vaults_dir;
  if (!dir) return [];
  return invoke("vault_list", { dir });
}

/**
 * Tela inicial pós-cold-start / pós-fechamento: garante `vaults_dir`
 * (setup de primeira execução se ausente), abre automaticamente o último
 * cofre (ou o mais recente de `vaults_dir`) na tela dedicada de abertura,
 * ou o welcome se a pasta estiver vazia.
 */
async function showInitialScreen(notice = "") {
  const shell = document.getElementById("shell");
  if (shell) shell.style.display = "none";
  if (!S.settings?.vaults_dir) {
    await ensureVaultsDirConfigured(notice);
  }
  let files = [];
  let listFailed = false;
  try {
    files = await listVaultsInDir();
  } catch {
    listFailed = true;
  }
  if (listFailed) {
    // Pasta configurada sumiu: limpa e volta ao setup uma única vez.
    try {
      await saveSettings({ vaults_dir: null, last_vault_path: null });
    } catch {}
    await ensureVaultsDirConfigured("A pasta de cofres configurada não foi encontrada (apagada ou movida). Escolha uma pasta novamente.");
    try {
      files = await listVaultsInDir();
    } catch {
      files = [];
    }
  }
  if (!files.length) {
    renderWelcome();
    showScreen("welcome");
    updateChrome();
    return;
  }
  const lastNorm = normalizeVaultPath(S.settings?.last_vault_path);
  const target = files.find((f) => normalizeVaultPath(f.path) === lastNorm) || files[0];
  renderOpenScreen(target);
  showScreen("open");
  updateChrome();
}

/* ------------------------- Menu de cofres (sidebar) ---------------------- */

function closeVaultMenu() {
  const menu = document.getElementById("vault-menu");
  const btn = document.getElementById("vault-mini");
  if (menu) menu.style.display = "none";
  if (btn) btn.setAttribute("aria-expanded", "false");
}

async function ensureCanSwitchVault() {
  if (!S.vault?.open || S.vault.locked || !S.vault.dirty) return true;
  try {
    S.vault = await invoke("vault_save");
    S.vault = await invoke("vault_info");
    updateChrome();
    return true;
  } catch (err) {
    toastError(err, "Não foi possível salvar o cofre atual");
    return confirmDialog({
      title: "Alterações não salvas",
      message: "O cofre atual tem alterações que não puderam ser salvas. Trocar de cofre agora descarta essas alterações.",
      confirmLabel: "Descartar e trocar mesmo assim",
      danger: true,
    });
  }
}

async function switchToVault(path) {
  closeVaultMenu();
  if (normalizeVaultPath(path) === normalizeVaultPath(S.vault?.path)) return;
  if (!(await ensureCanSwitchVault())) return;
  openVaultModal({ path });
}

function bindVaultMenu() {
  const btn = document.getElementById("vault-mini");
  const menu = document.getElementById("vault-menu");
  if (!btn || !menu) return;
  const isOpen = () => menu.style.display !== "none";

  async function openMenu() {
    btn.setAttribute("aria-expanded", "true");
    menu.style.display = "block";
    menu.innerHTML = `<div class="small dim" style="padding:10px 12px">Carregando cofres…</div>`;
    let files = [];
    let loadError = null;
    try {
      files = await listVaultsInDir();
    } catch (err) {
      loadError = err;
    }
    if (!S.settings?.vaults_dir) {
      menu.innerHTML = `<div class="small dim" style="padding:10px 12px">Nenhuma pasta de cofres configurada.</div>`;
    } else if (loadError) {
      menu.innerHTML = `<div class="small dim" style="padding:10px 12px">Não foi possível listar a pasta de cofres.</div>`;
    } else if (!files.length) {
      menu.innerHTML = `<div class="small dim" style="padding:10px 12px">Nenhum cofre nesta pasta ainda.</div>`;
    } else {
      const current = normalizeVaultPath(S.vault?.path);
      menu.innerHTML = files
        .map(
          (f) => `
        <button type="button" class="vault-menu-item" role="menuitem" data-switch-vault="${escapeHtml(f.path)}" title="${escapeHtml(f.path)}">
          ${icon("database", "sm")}
          <span class="vm-main"><span class="vm-title">${escapeHtml(f.name)}</span><span class="vm-sub">${escapeHtml(f.path)}</span></span>
          ${normalizeVaultPath(f.path) === current ? `<span class="vm-check">${icon("check", "sm")}</span>` : ""}
        </button>`
        )
        .join("");
      menu.querySelectorAll("[data-switch-vault]").forEach((item) =>
        item.addEventListener("click", () => switchToVault(item.dataset.switchVault))
      );
    }
    const foot = document.createElement("div");
    foot.className = "vault-menu-foot";
    foot.innerHTML = `<button type="button" class="btn ghost vault-menu-create" data-create-vault>${icon("plus", "sm")} Criar novo cofre</button>`;
    menu.appendChild(foot);
    foot.querySelector("[data-create-vault]")?.addEventListener("click", async () => {
      closeVaultMenu();
      if (!(await ensureCanSwitchVault())) return;
      createVaultModal();
    });
  }

  btn.addEventListener("click", () => {
    if (isOpen()) closeVaultMenu();
    else openMenu();
  });
  document.addEventListener("mousedown", (e) => {
    if (isOpen() && !e.target.closest(".vault-menu-wrap")) closeVaultMenu();
  });
  document.addEventListener("keydown", (e) => {
    if (e.key === "Escape" && isOpen() && !hasOpenModal()) closeVaultMenu();
  });
}

/* ------------------------------- Boot --------------------------------- */

let externalModalOpen = false;
function openExternalChangeModal(message) {
  if (externalModalOpen) return;
  externalModalOpen = true;
  openModal({
    title: "O cofre mudou em disco",
    dismissable: false,
    bodyHTML: `
      <p class="small" style="line-height:1.6">${escapeHtml(message)}</p>
      <p class="small muted" style="line-height:1.6">Nada foi sobrescrito. Você pode salvar uma cópia
      do estado atual em memória (com as suas alterações) e depois recarregar o arquivo em disco,
      ou recarregar já — descartando as alterações não salvas desta sessão.</p>`,
    actions: [
      {
        id: "savecopy",
        label: "Salvar cópia e recarregar",
        icon: "save",
        kind: "primary",
        onClick: async (_overlay, close) => {
          const base = (S.vault?.name || "cofre").replace(/[^\w\- ]+/g, "").trim().replace(/\s+/g, "-") || "cofre";
          const dest = await pickSaveFile("Salvar cópia do cofre", `${base}-alteracoes.kdbx`, [
            { name: "KeePass (KDBX)", extensions: ["kdbx"] },
          ]);
          if (!dest) return true;
          try {
            await invoke("export_kdbx", { destPath: dest });
            toast("ok", "Cópia salva", "Agora o cofre será recarregado a partir do disco.");
          } catch (err) {
            toastError(err, "Não foi possível salvar a cópia");
            return true;
          }
          close("reload");
        },
      },
      {
        id: "reload",
        label: "Recarregar do disco",
        icon: "refresh-cw",
        onClick: (_overlay, close) => close("reload"),
      },
      {
        id: "later",
        label: "Decidir depois",
        kind: "ghost",
        onClick: (_overlay, close) => close("later"),
      },
    ],
    onClose: async (result) => {
      externalModalOpen = false;
      if (result !== "reload") return;
      try {
        S.vault = await invoke("vault_reload");
        S.tree = null;
        S.detail = null;
        S.detailPassword = null;
        S.detailRecoveryPhrase = null;
        S.detailWalletPassphrase = null;
        S.selectedEntryId = null;
        updateChrome();
        if (!S.vault?.locked) await navigate(S.page || "dashboard");
        toast("ok", "Cofre recarregado", "O conteúdo agora é o que está em disco.");
      } catch (err) {
        toastError(err, "Não foi possível recarregar o cofre");
      }
    },
  });
}

async function boot() {
  try {
    await loadSettings();
  } catch {
    S.settings = null;
  }
  // Fundo ASCII global: instância única atrás de todas as telas (pré-auth + shell).
  // Montado uma vez aqui — nunca remontar por tela (evita vazar contextos WebGL);
  // cores monocromáticas por tema em ascii-field.js.
  mountAsciiField();

  invoke("get_app_info")
    .then((info) => {
      const el = document.getElementById("app-version");
      if (el && info?.version) el.textContent = `KEYPASSXD v${info.version}`;
    })
    .catch(() => {});
  bindActivityTracking();
  bindGlobalSearch();
  bindVaultMenu();
  bindShortcuts();

  cpInit({
    onEntrySelect: async (entryId) => {
      await navigate("vault", entryId);
      selectEntry(entryId);
    },
    onAction: async (actionId) => {
      switch (actionId) {
        case "nav.vault": return navigate("vault");
        case "nav.dashboard": return navigate("dashboard");
        case "nav.generator": return navigate("generator");
        case "nav.reports": return navigate("reports");
        case "nav.backup": return navigate("backup");
        case "nav.settings": return navigate("settings");
        case "nav.help": return navigate("help");
        case "nav.about": return navigate("about");
        case "entry.new": return openEntryEditor(null, S.selectedGroupId);
        case "group.new": return openGroupModal(null);
        case "vault.lock": return lockVault();
        case "vault.save": return manualSave();
        case "vault.lockall": return invoke("secret_lock_all");
        default: return;
      }
    },
    isVaultUnlocked: () => !!S.vault?.open && !S.vault?.locked,
  });

  document.getElementById("btn-save")?.addEventListener("click", manualSave);
  document.getElementById("btn-lock")?.addEventListener("click", () => lockVault());

  window.addEventListener("kpx:navigate", (e) => {
    navigate(e.detail.page, e.detail.entryId || null, e.detail.tab ? { tab: e.detail.tab } : {});
  });
  window.addEventListener("kpx:external-change", (e) => {
    openExternalChangeModal(e.detail?.message || "");
  });
  tevent?.listen?.("kpx:request-lock", () => {
    lockFromTray();
  });
  window.addEventListener("kpx:vault-changed", async () => {
    await refreshVaultInfo();
    updateChrome();
    if (S.page === "dashboard" && S.vault?.open && !S.vault.locked) {
      await navigate("dashboard");
    }
  });
  window.addEventListener("kpx:unlocked", async () => {
    await loadSettings();
    await enterShell();
  });
  window.addEventListener("kpx:closed", async () => {
    S.tree = null;
    S.detail = null;
    S.selectedEntryId = null;
    S.genHistory = [];
    closeVaultMenu();
    await showInitialScreen();
    updateChrome();
  });
  window.addEventListener("kpx:settings-changed", async () => {
    resetAutoLockTimer();
    updateChrome();
  });

  await refreshVaultInfo();
  if (S.vault?.open && S.vault.locked) {
    document.getElementById("shell").style.display = "";
    renderLockScreen();
    showScreen("lock");
  } else if (S.vault?.open) {
    await enterShell();
  } else {
    await showInitialScreen();
  }
  const bootError = document.getElementById("boot-error");
  if (bootError) bootError.style.display = "none";
}

window.addEventListener("hashchange", handleHashRoute);
  window.addEventListener("popstate", handleHashRoute);

boot().catch((err) => {
  const content = document.getElementById("page-content");
  if (content) {
    content.style.display = "flex";
    content.style.flexDirection = "column";
    content.style.alignItems = "center";
    content.style.justifyContent = "center";
    content.style.height = "100vh";
    content.style.padding = "24px";
    content.style.textAlign = "center";
    content.innerHTML = `<div style="max-width:460px"><div style="border:1px solid var(--kpx-border);background:var(--kpx-surface-elevated);border-radius:var(--kpx-radius);padding:24px;color:var(--kpx-text-primary)"><div style="font-size:13px;color:var(--kpx-text-muted);text-transform:uppercase;letter-spacing:.6px;margin-bottom:8px">Erro ao iniciar</div><div style="font-size:15px;font-weight:600;margin-bottom:12px;color:var(--kpx-text-primary)">O KeyPassXD não conseguiu iniciar a interface.</div><pre style="font-size:11.5px;font-family:var(--kpx-mono);color:var(--kpx-text-secondary);white-space:pre-wrap;word-break:break-word;line-height:1.5;background:var(--glass-input-bg);border:1px solid var(--kpx-border-subtle);border-radius:6px;padding:10px 12px;overflow:auto">${String(err ?? "").replace(/</g, "&lt;").replace(/>/g, "&gt;")}</pre></div></div>`;
  }
});
