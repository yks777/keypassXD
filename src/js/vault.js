/* Página "Meu Cofre": árvore de grupos, lista de entradas, painel de
   detalhes (TOTP, anexos, histórico) e editor completo de entradas. */

import {
  S,
  invoke,
  escapeHtml,
  formatDateTime,
  formatDate,
  flattenGroups,
  collectEntries,
  findGroup,
  findEntrySummary,
  copyText,
  pickOpenFile,
  pickSaveFile,
  entryTypeMeta,
  ENTRY_TYPES,
} from "./api.js";
import { icon } from "./icons.js";
import { toast, toastError, openModal, confirmDialog, errorBoxHtml, showFormError, strengthHtml, bytesLabel, setButtonLoading, hasOpenModal } from "./ui.js";

const root = () => S.tree;
const vaultEl = () => document.getElementById("vault-page-root");

let revealHideTimer = null;
function scheduleRevealAutoHide() {
  if (revealHideTimer) clearTimeout(revealHideTimer);
  revealHideTimer = setTimeout(() => {
    revealHideTimer = null;
    if (S.detailPassword != null || S.detailRecoveryPhrase != null || S.detailWalletPassphrase != null) {
      S.detailPassword = null;
      S.detailRecoveryPhrase = null;
      S.detailWalletPassphrase = null;
      renderDetail();
    }
  }, 15000);
}
function cancelRevealAutoHide() {
  if (revealHideTimer) {
    clearTimeout(revealHideTimer);
    revealHideTimer = null;
  }
}
function wifiQrEscape(v) {
  return String(v || "").replace(/([\\;,:"'])/g, "\\$1");
}

export async function renderVaultPage(container) {
  container.innerHTML = `
    <div class="vault-layout" id="vault-layout">
      <aside class="group-pane card">
        <div class="group-pane-head">
          <h3>Grupos</h3>
          <button class="icon-btn" id="btn-new-group" title="Novo grupo (Ctrl+Shift+N)">${icon("folder-plus")}</button>
        </div>
        <div class="group-list card card--compact" id="group-list"></div>
      </aside>
      <section class="entries-pane">
        <div class="entries-pane-head">
          <h2 id="entries-title">Entradas</h2>
          <div class="entries-tools">
            <button class="btn sm icon-only" id="btn-toggle-groups" title="Mostrar/ocultar painel de grupos">${icon("folder")}</button>
            <div class="search-inline">
              ${icon("search")}
              <input class="input" id="vault-search" type="search" placeholder="Filtrar neste cofre…">
            </div>
            <select class="input" id="vault-sort" style="width:auto" title="Ordenar">
              <option value="title">Título (A–Z)</option>
              <option value="recent">Mais recentes</option>
              <option value="group">Grupo</option>
            </select>
            <button class="chip chipbutton ${S.onlyFavorites ? "active" : ""}" id="chip-favorites">${icon("star", "sm")} Favoritas</button>
            <button class="btn primary sm" id="btn-new-entry">${icon("plus", "sm")} Nova senha</button>
          </div>
        </div>
        <div class="entries-colhead" aria-hidden="true"><span>Entrada</span><span class="ech-date">Atualizada</span></div>
        <div class="entry-list card card--compact" id="entry-list"></div>
      </section>
      <aside class="detail-pane card" id="detail-pane" aria-label="Detalhes da entrada"></aside>
    </div>`;

  if (!S.selectedGroupId && S.tree) {
    S.selectedGroupId = S.tree.id;
    S.expandedGroups.add(S.tree.id);
  }
  // Janela estreita: começa com grupos recolhidos (toggle no cabeçalho reabre).
  if (window.innerWidth < 768) {
    container.querySelector("#vault-layout")?.classList.add("groups-hidden");
  }
  bindVaultEvents();
  bindEscapeToCloseDetail();
  renderGroupTree();
  renderEntryList();
  if (S.selectedEntryId) {
    selectEntry(S.selectedEntryId, { silent: true });
  }
}

function bindVaultEvents() {
  vaultEl()?.querySelector("#btn-new-group")?.addEventListener("click", () => openGroupModal(null));
  vaultEl()?.querySelector("#btn-toggle-groups")?.addEventListener("click", () => {
    vaultEl()?.querySelector("#vault-layout")?.classList.toggle("groups-hidden");
  });
  vaultEl()?.querySelector("#btn-new-entry")?.addEventListener("click", () => openEntryEditor(null, S.selectedGroupId));
  const search = vaultEl()?.querySelector("#vault-search");
  search?.addEventListener("input", () => {
    S.vaultFilter = search.value;
    renderEntryList();
  });
  vaultEl()?.querySelector("#vault-sort")?.addEventListener("change", (e) => {
    S.vaultSort = e.target.value;
    renderEntryList();
  });
  vaultEl()?.querySelector("#chip-favorites")?.addEventListener("click", (e) => {
    S.onlyFavorites = !S.onlyFavorites;
    e.currentTarget.classList.toggle("active", S.onlyFavorites);
    renderEntryList();
  });
}

export async function refreshVaultPage() {
  const page = vaultEl();
  if (!page) return;
  renderGroupTree();
  renderEntryList();
  if (S.detail && S.selectedEntryId) {
    await loadDetail(S.selectedEntryId);
  }
}

/* ------------------------------ Árvore ------------------------------ */

function treeRowHtml(group, depth) {
  const hasChildren = (group.children || []).length > 0;
  const expanded = S.expandedGroups.has(group.id);
  const active = S.selectedGroupId === group.id;
  const pad = 8 + depth * 18;
  return `
    <div class="tree-row" style="padding-left:${pad}px">
      <button class="tree-toggle ${expanded ? "open" : ""} ${hasChildren ? "" : "leaf"}" data-toggle="${group.id}" title="${hasChildren ? "Recolher/expandir" : ""}">${icon("chevron-right")}</button>
      <button class="tree-item ${active ? "active" : ""}" data-group="${group.id}">
        ${icon(group.is_root ? "vault" : "folder", "sm")}
        <span class="tree-name">${escapeHtml(group.name || "Cofre")}</span>
        <span class="tree-count">${group.entry_count_total}</span>
      </button>
      <span class="tree-actions">
        <button class="icon-btn" data-group-new="${group.id}" title="Novo subgrupo">${icon("folder-plus")}</button>
        ${group.is_root ? "" : `
          <button class="icon-btn" data-group-edit="${group.id}" title="Editar grupo">${icon("pencil")}</button>
          <button class="icon-btn" data-group-dup="${group.id}" title="Duplicar grupo">${icon("copy")}</button>
          <button class="icon-btn" data-group-del="${group.id}" title="Excluir grupo">${icon("trash-2")}</button>`}
      </span>
    </div>
    <div data-children-of="${group.id}" style="display:${expanded ? "block" : "none"}">
      ${(group.children || []).map((c) => treeRowHtml(c, depth + 1)).join("")}
    </div>`;
}

export function renderGroupTree() {
  const host = vaultEl()?.querySelector("#group-list");
  if (!host || !S.tree) return;
  host.innerHTML = treeRowHtml(S.tree, 0);

  host.querySelectorAll("[data-toggle]").forEach((btn) =>
    btn.addEventListener("click", () => {
      const id = btn.dataset.toggle;
      if (S.expandedGroups.has(id)) S.expandedGroups.delete(id);
      else S.expandedGroups.add(id);
      renderGroupTree();
    })
  );
  host.querySelectorAll("[data-group]").forEach((btn) =>
    btn.addEventListener("click", () => selectGroup(btn.dataset.group))
  );
  host.querySelectorAll("[data-group-new]").forEach((btn) =>
    btn.addEventListener("click", (e) => {
      e.stopPropagation();
      openGroupModal(btn.dataset.groupNew);
    })
  );
  host.querySelectorAll("[data-group-edit]").forEach((btn) =>
    btn.addEventListener("click", (e) => {
      e.stopPropagation();
      openGroupModal(null, btn.dataset.groupEdit);
    })
  );
  host.querySelectorAll("[data-group-dup]").forEach((btn) =>
    btn.addEventListener("click", async (e) => {
      e.stopPropagation();
      try {
        await invoke("group_duplicate", { groupId: btn.dataset.groupDup });
        await afterMutationRefresh();
        toast("ok", "Grupo duplicado");
      } catch (err) {
        toastError(err, "Não foi possível duplicar o grupo");
      }
    })
  );
  host.querySelectorAll("[data-group-del]").forEach((btn) =>
    btn.addEventListener("click", (e) => {
      e.stopPropagation();
      openGroupDeleteModal(btn.dataset.groupDel);
    })
  );
  if (!host.dataset.ctxBound) {
    host.dataset.ctxBound = "1";
    host.addEventListener("contextmenu", (e) => {
      const btn = e.target.closest("[data-group]");
      if (!btn) return;
      e.preventDefault();
      openGroupContextMenu(btn.dataset.group, e.clientX, e.clientY);
    });
  }
}

let ctxMenuEl = null;
let ctxCleanup = null;
function closeGroupContextMenu() {
  ctxMenuEl?.remove();
  ctxMenuEl = null;
  if (ctxCleanup) { ctxCleanup(); ctxCleanup = null; }
}

function openGroupContextMenu(groupId, x, y) {
  closeGroupContextMenu();
  const group = findGroup(S.tree, groupId);
  if (!group) return;
  const items = [
    { label: "Novo subgrupo", icon: "folder-plus", run: () => openGroupModal(groupId) },
  ];
  if (!group.is_root) {
    items.push(
      { label: "Editar grupo", icon: "pencil", run: () => openGroupModal(null, groupId) },
      {
        label: "Duplicar grupo", icon: "copy",
        run: async () => {
          try {
            await invoke("group_duplicate", { groupId });
            await afterMutationRefresh();
            toast("ok", "Grupo duplicado");
          } catch (err) { toastError(err, "Não foi possível duplicar o grupo"); }
        },
      },
      { label: "Excluir grupo", icon: "trash-2", danger: true, run: () => openGroupDeleteModal(groupId) },
    );
  }
  const menu = document.createElement("div");
  menu.className = "ctx-menu card card--compact";
  menu.setAttribute("role", "menu");
  menu.innerHTML = items
    .map((it, i) => `<button type="button" class="ctx-item${it.danger ? " danger" : ""}" data-ctx="${i}">${icon(it.icon, "sm")} ${escapeHtml(it.label)}</button>`)
    .join("");
  document.body.appendChild(menu);
  const w = menu.offsetWidth || 200;
  const h = menu.offsetHeight || 160;
  menu.style.left = `${Math.max(8, Math.min(x, window.innerWidth - w - 8))}px`;
  menu.style.top = `${Math.max(8, Math.min(y, window.innerHeight - h - 8))}px`;
  ctxMenuEl = menu;
  const onDown = (e) => { if (!menu.contains(e.target)) closeGroupContextMenu(); };
  const onKey = (e) => { if (e.key === "Escape") closeGroupContextMenu(); };
  document.addEventListener("mousedown", onDown);
  document.addEventListener("keydown", onKey);
  window.addEventListener("resize", closeGroupContextMenu);
  ctxCleanup = () => {
    document.removeEventListener("mousedown", onDown);
    document.removeEventListener("keydown", onKey);
    window.removeEventListener("resize", closeGroupContextMenu);
  };
  menu.querySelectorAll("[data-ctx]").forEach((btn) =>
    btn.addEventListener("click", () => {
      const it = items[Number(btn.dataset.ctx)];
      closeGroupContextMenu();
      it?.run();
    })
  );
}

export function selectGroup(groupId) {
  S.selectedGroupId = groupId;
  S.expandedGroups.add(groupId);
  const group = findGroup(S.tree, groupId);
  const title = vaultEl()?.querySelector("#entries-title");
  if (title && group) {
    title.innerHTML = `${icon(group.is_root ? "vault" : "folder")} ${escapeHtml(group.name || "Cofre")} <span class="dim small" style="font-weight:500">· ${group.entry_count_total} ${group.entry_count_total === 1 ? "entrada" : "entradas"}</span>`;
  }
  renderGroupTree();
  renderEntryList();
}

async function afterMutationRefresh() {
  S.tree = await invoke("entries_tree");
  S.vault = await invoke("vault_info");
  window.dispatchEvent(new CustomEvent("kpx:vault-changed"));
  renderGroupTree();
  renderEntryList();
  if (S.selectedEntryId) await loadDetail(S.selectedEntryId);
}

/* ------------------------------ Lista ------------------------------- */

function visibleEntries() {
  const group = findGroup(S.tree, S.selectedGroupId || S.tree?.id);
  if (!group) return [];
  let list = group.is_root ? collectEntries(S.tree) : collectEntries(group);
  const q = (S.vaultFilter || "").trim().toLowerCase();
  if (q) {
    list = list.filter((e) =>
      [e.title, e.username, e.url, (e.tags || []).join(" "), e.group_path]
        .join(" ")
        .toLowerCase()
        .includes(q)
    );
  }
  if (S.onlyFavorites) list = list.filter((e) => e.favorite);
  const sorted = [...list];
  if (S.vaultSort === "recent") {
    sorted.sort((a, b) => String(b.last_modification || "").localeCompare(String(a.last_modification || "")));
  } else if (S.vaultSort === "group") {
    sorted.sort((a, b) => a.group_path.localeCompare(b.group_path) || a.title.localeCompare(b.title));
  } else {
    sorted.sort((a, b) => a.title.toLowerCase().localeCompare(b.title.toLowerCase()));
  }
  return sorted;
}

export function renderEntryList() {
  const host = vaultEl()?.querySelector("#entry-list");
  if (!host) return;
  const group = findGroup(S.tree, S.selectedGroupId || S.tree?.id);
  const title = vaultEl()?.querySelector("#entries-title");
  if (title && group) {
    title.innerHTML = `${icon(group.is_root ? "vault" : "folder")} ${escapeHtml(group.name || "Cofre")} <span class="dim small" style="font-weight:500">· ${group.entry_count_total} ${group.entry_count_total === 1 ? "entrada" : "entradas"}</span>`;
  }
  const entries = visibleEntries();
  if (!entries.length) {
    host.innerHTML = `
      <div class="empty-state vault-empty-state">
        ${icon("key-round")}
        <h3>${S.vaultFilter || S.onlyFavorites ? "Nada por aqui" : "Nenhuma entrada neste grupo"}</h3>
        <p>${S.vaultFilter || S.onlyFavorites ? "Ajuste o filtro ou crie uma nova entrada." : "Clique em “Nova senha” para adicionar a primeira credencial."}</p>
        ${S.vaultFilter || S.onlyFavorites ? "" : `<button class="btn primary sm" id="empty-new-entry">${icon("plus", "sm")} Nova senha</button>`}
      </div>`;
    host.querySelector("#empty-new-entry")?.addEventListener("click", () => openEntryEditor(null, S.selectedGroupId));
    return;
  }
  host.innerHTML = entries
    .map((e) => {
      const meta = entryTypeMeta(e.entry_type);
      return `
      <button class="entry-row ${S.selectedEntryId === e.id ? "active" : ""}" data-entry="${e.id}">
        <span class="e-icon">${icon(meta.icon)}</span>
        <span class="e-main">
          <span class="e-title">${escapeHtml(e.title || "(sem título)")}
            ${e.favorite ? `<span class="fav-star">${icon("star", "sm")}</span>` : ""}
            ${e.has_totp ? `<span class="badge" title="Tem TOTP">${icon("timer", "sm")} 2FA</span>` : ""}
            ${e.expired ? `<span class="badge" title="Expirada">${icon("clock", "sm")} Expirada</span>` : ""}
          </span>
          <span class="e-sub">${escapeHtml(e.username || (e.entry_type === "crypto" ? e.network || "Carteira crypto" : "—"))}${e.group_path ? ` · ${escapeHtml(e.group_path)}` : ""}${(e.tags || []).length ? ` <span class="e-tags">· ${(e.tags || []).slice(0, 2).map((t) => escapeHtml(t)).join(", ")}</span>` : ""}</span>
        </span>
        <span class="e-date" title="Última modificação">${e.last_modification ? formatDate(e.last_modification) : ""}</span>
        <span class="e-actions">
          <span class="icon-btn" data-act="copy-pass" title="Copiar senha">${icon("key-round")}</span>
          <span class="icon-btn" data-act="fav" title="Favoritar">${icon("star")}</span>
          <span class="icon-btn" data-act="edit" title="Editar">${icon("pencil")}</span>
        </span>
      </button>`;
    })
    .join("");

  host.querySelectorAll("[data-entry]").forEach((row) => {
    row.addEventListener("click", async (ev) => {
      const act = ev.target.closest("[data-act]")?.dataset.act;
      const id = row.dataset.entry;
      if (act === "edit") {
        openEntryEditor(id);
      } else if (act === "copy-pass") {
        try {
          const pw = await invoke("entry_password", { entryId: id });
          await copyText(pw);
          toast("ok", "Senha copiada", "A área de transferência será limpa automaticamente.");
        } catch (err) {
          toastError(err);
        }
      } else if (act === "fav") {
        const summary = findEntrySummary(S.tree, id);
        try {
          await invoke("entry_set_favorite", { entryId: id, favorite: !(summary?.favorite) });
          await afterMutationRefresh();
        } catch (err) {
          toastError(err);
        }
      } else {
        selectEntry(id);
      }
    });
    row.addEventListener("dblclick", () => openEntryEditor(row.dataset.entry));
  });
}

/* ----------------------------- Detalhes ------------------------------ */

export async function selectEntry(entryId) {
  S.selectedEntryId = entryId;
  S.detailPassword = null;
  S.detailRecoveryPhrase = null;
  S.detailWalletPassphrase = null;
  renderEntryList();
  await loadDetail(entryId);
}

/** Fecha o painel de detalhes e devolve a largura total à lista. */
export function deselectEntry() {
  cancelRevealAutoHide();
  S.selectedEntryId = null;
  S.detail = null;
  S.detailPassword = null;
  S.detailRecoveryPhrase = null;
  S.detailWalletPassphrase = null;
  if (S.totpTimer) {
    clearInterval(S.totpTimer);
    S.totpTimer = null;
  }
  const pane = vaultEl()?.querySelector("#detail-pane");
  if (pane) {
    pane.classList.remove("open");
    pane.innerHTML = "";
  }
  renderEntryList();
}

let escapeBound = false;
function bindEscapeToCloseDetail() {
  if (escapeBound) return;
  escapeBound = true;
  document.addEventListener("keydown", (e) => {
    if (e.key === "Escape" && !hasOpenModal() && S.selectedEntryId && vaultEl()) {
      deselectEntry();
    }
  });
}

async function loadDetail(entryId) {
  const pane = vaultEl()?.querySelector("#detail-pane");
  if (!pane) return;
  try {
    S.detail = await invoke("entry_detail", { entryId });
  } catch (err) {
    toastError(err, "Não foi possível abrir a entrada");
    return;
  }
  renderDetail();
}

function kvRow(label, value, { mono = false, actions = "" } = {}) {
  return `
    <div class="kv-row">
      <span class="kv-label">${escapeHtml(label)}</span>
      <span class="kv-value ${mono ? "mono" : ""}" title="${escapeHtml(value)}">${escapeHtml(value || "—")}</span>
      <span class="kv-actions">${actions}</span>
    </div>`;
}

/* Campos públicos crypto (nomes KDBX em inglês) e seus rótulos na UI.
   Os segredos (Recovery Phrase / Wallet Passphrase) nunca vêm no detalhe. */
const CRYPTO_PUBLIC_LABELS = [
  ["Network", "Rede"],
  ["Wallet Software", "Software"],
  ["Public Address", "Endereço público"],
  ["Extended Public Key", "XPUB / chave pública estendida"],
  ["Derivation Path", "Derivation path"],
];
const CRYPTO_PUBLIC_NAMES = new Set(CRYPTO_PUBLIC_LABELS.map(([name]) => name));

function renderDetail() {
  const pane = vaultEl()?.querySelector("#detail-pane");
  const d = S.detail;
  if (!pane || !d) return;
  if (S.totpTimer) {
    clearInterval(S.totpTimer);
    S.totpTimer = null;
  }
  const meta = entryTypeMeta(d.entry_type);
  const isCrypto = d.entry_type === "crypto";
  const tags = (d.tags || []).map((t) => `<span class="chip">${icon("tag", "sm")} ${escapeHtml(t)}</span>`).join(" ");
  const pwShown = S.detailPassword != null;
  const fieldByName = (name) => (d.fields || []).find((f) => f.name === name);
  const cryptoPublicHtml = isCrypto
    ? CRYPTO_PUBLIC_LABELS.filter(([name]) => fieldByName(name)?.value)
        .map(([name, label]) =>
          kvRow(label, fieldByName(name).value, {
            mono: true,
            actions: `<button class="icon-btn" data-copy-field="${escapeHtml(name)}" title="Copiar">${icon("copy")}</button>`,
          })
        )
        .join("")
    : "";
  const phraseShown = S.detailRecoveryPhrase != null;
  const cryptoPassShown = S.detailWalletPassphrase != null;
  const cryptoSecretActions = (kind, shown) => `
            <button class="icon-btn" data-crypto-reveal="${kind}" title="${shown ? "Ocultar" : "Revelar"}">${icon(shown ? "eye-off" : "eye")}</button>
            <button class="icon-btn" data-crypto-copy="${kind}" title="Copiar">${icon("copy")}</button>`;
  const cryptoSectionHtml = isCrypto
    ? `<div class="detail-section">
        <h4>${icon("wallet", "sm")} Carteira crypto</h4>
        ${cryptoPublicHtml}
        ${d.has_recovery_phrase
          ? kvRow("Frase de recuperação", phraseShown ? S.detailRecoveryPhrase : "••••••••••••", { mono: true, actions: cryptoSecretActions("phrase", phraseShown) })
          : `<p class="small dim">${icon("circle-alert", "sm")} Este cofre <strong>não guarda a frase</strong> desta carteira (hardware/watch-only).</p>`}
        ${d.has_wallet_passphrase
          ? kvRow("Passphrase BIP39", cryptoPassShown ? S.detailWalletPassphrase : "••••••••••••", { mono: true, actions: cryptoSecretActions("passphrase", cryptoPassShown) })
          : ""}
      </div>`
    : "";
  const fieldsHtml = (d.fields || [])
    .filter((f) => !isCrypto || !CRYPTO_PUBLIC_NAMES.has(f.name))
    .map(
      (f) => kvRow(
        f.name,
        f.protected && !pwShown ? "••••••••••" : f.value,
        {
          mono: true,
          actions: `
            <button class="icon-btn" data-copy-field="${escapeHtml(f.name)}" title="Copiar">${icon("copy")}</button>
            ${f.protected ? `<button class="icon-btn" data-reveal-field="${escapeHtml(f.name)}" title="Mostrar/ocultar">${icon("eye")}</button>` : ""}`,
        }
      )
    )
    .join("");

  const wifiSectionHtml =
    d.entry_type === "wifi"
      ? `<div class="detail-section">
          <h4>${icon("wifi", "sm")} Rede Wi-Fi</h4>
          <p class="small muted">Gere um QR Code para compartilhar esta rede (SSID = usuário, senha = senha da entrada). Ele aparece na tela só após o clique.</p>
          <button class="btn sm" id="wifi-qr-btn" style="margin-top:8px">${icon("qr-code", "sm")} Mostrar QR da rede</button>
          <div id="wifi-qr-slot" style="margin-top:10px"></div>
        </div>`
      : "";

  pane.classList.add("open");
  pane.innerHTML = `
    <div class="detail-head">
      <div class="detail-title-row">
        <span class="detail-icon">${icon(meta.icon)}</span>
        <h2>${escapeHtml(d.title || "(sem título)")}</h2>
        <button class="icon-btn" id="detail-fav" title="${d.favorite ? "Remover dos favoritos" : "Adicionar aos favoritos"}">${icon("star")}</button>
        <button class="icon-btn" id="detail-edit" title="Editar">${icon("pencil")}</button>
        <button class="icon-btn" id="detail-close" title="Fechar painel (Esc)">${icon("x")}</button>
      </div>
      <div class="row wrap" style="margin-top:12px">
        <span class="badge">${escapeHtml(meta.label)}</span>
        ${d.times.expires ? `<span class="badge">${icon("clock", "sm")} Expira em ${formatDate(d.times.expiry)}</span>` : ""}
        ${tags}
      </div>
    </div>
    <div class="detail-body">
      <div class="detail-section" style="margin-top:0">
        <h4>Credenciais</h4>
        ${kvRow("Usuário", d.username, { actions: `<button class="icon-btn" data-copy="username" title="Copiar usuário">${icon("copy")}</button>` })}
        ${kvRow(isCrypto ? "Senha/PIN da carteira" : "Senha", pwShown ? S.detailPassword : "••••••••••••", {
          mono: true,
          actions: `
            <button class="icon-btn" data-detail-reveal title="${pwShown ? "Ocultar" : "Revelar senha"}">${icon(pwShown ? "eye-off" : "eye")}</button>
            <button class="icon-btn" data-copy="password" title="Copiar senha">${icon("copy")}</button>`,
        })}
        ${kvRow("URL", d.url, { actions: d.url ? `<button class="icon-btn" data-copy="url" title="Copiar URL">${icon("copy")}</button>` : "" })}
        ${kvRow("Grupo", d.group_path || "(raiz do cofre)")}
      </div>
      ${cryptoSectionHtml}
      ${wifiSectionHtml}
      ${d.notes ? `<div class="detail-section"><h4>Observações</h4><div class="notes-box">${escapeHtml(d.notes)}</div></div>` : ""}
      ${fieldsHtml ? `<div class="detail-section"><h4>Campos adicionais</h4>${fieldsHtml}</div>` : ""}

      ${isCrypto ? "" : `<div class="detail-section">
        <h4>Autenticação em dois fatores (TOTP)</h4>
        <div id="totp-slot">${d.has_totp ? `<div class="muted small">${icon("loader-circle", "sm")} Carregando código…</div>` : `<p class="small dim">Esta entrada não tem TOTP configurado.</p>`}</div>
        <div class="row" style="margin-top:10px;flex-wrap:wrap">
          <button class="btn sm" id="totp-toggle-form">${icon("timer", "sm")} ${d.has_totp ? "Editar segredo / QR Code" : "Adicionar TOTP"}</button>
          ${d.has_totp ? `<button class="btn sm ghost" id="totp-remove">${icon("trash-2", "sm")} Remover</button>` : ""}
        </div>
        <div id="totp-form-slot" style="display:none;margin-top:14px"></div>
      </div>`}

      <div class="detail-section">
        <h4>Anexos</h4>
        <div id="attachments-slot">
          ${(d.attachments || []).length
            ? d.attachments
                .map(
                  (a) => `
              <div class="attach-row">
                ${icon("paperclip")}
                <span class="a-main"><span class="a-name">${escapeHtml(a.name)}</span><br><span class="a-sub">${bytesLabel(a.size)}</span></span>
                <button class="icon-btn" data-att-preview="${escapeHtml(a.name)}" title="Pré-visualizar">${icon("eye")}</button>
                <button class="icon-btn" data-att-save="${escapeHtml(a.name)}" title="Salvar cópia">${icon("download")}</button>
                <button class="icon-btn" data-att-del="${escapeHtml(a.name)}" title="Remover anexo">${icon("trash-2")}</button>
              </div>`
                )
                .join("")
            : `<p class="small dim">Nenhum anexo.</p>`}
        </div>
        <button class="btn sm" id="att-add" style="margin-top:6px">${icon("paperclip", "sm")} Adicionar anexo</button>
      </div>

      <div class="detail-section">
        <h4>Histórico de versões</h4>
        <div id="history-slot"><p class="small dim">${d.history_count ? `${d.history_count} versão(ões) anterior(es).` : "Sem versões anteriores."}</p></div>
        ${d.history_count ? `<button class="btn sm" id="history-open" style="margin-top:6px">${icon("history", "sm")} Ver histórico</button>` : ""}
      </div>

      <div class="detail-section">
        <h4>Metadados</h4>
        <p class="small muted">Criada em ${formatDateTime(d.times.creation)}<br>Modificada em ${formatDateTime(d.times.last_modification)}</p>
      </div>

      <div class="detail-actions">
        <button class="btn primary sm" id="detail-edit-2">${icon("pencil", "sm")} Editar</button>
        <button class="btn sm" id="detail-dup">${icon("copy", "sm")} Duplicar</button>
        <button class="btn sm" id="detail-move">${icon("folder", "sm")} Mover</button>
        <button class="btn sm danger" id="detail-del">${icon("trash-2", "sm")} Excluir</button>
      </div>
    </div>`;

  bindDetailEvents(pane, d);
  if (d.has_totp && !isCrypto) startTotpTicker(pane, d.id);
}

function bindDetailEvents(pane, d) {
  pane.querySelector("#detail-close")?.addEventListener("click", () => deselectEntry());
  const edit = () => openEntryEditor(d.id);
  pane.querySelector("#detail-edit")?.addEventListener("click", edit);
  pane.querySelector("#detail-edit-2")?.addEventListener("click", edit);
  pane.querySelector("#detail-fav")?.addEventListener("click", async () => {
    try {
      await invoke("entry_set_favorite", { entryId: d.id, favorite: !d.favorite });
      await afterMutationRefresh();
    } catch (err) {
      toastError(err);
    }
  });
  pane.querySelector("[data-detail-reveal]")?.addEventListener("click", async () => {
    if (S.detailPassword != null) {
      S.detailPassword = null;
      cancelRevealAutoHide();
    } else {
      try {
        S.detailPassword = await invoke("entry_password", { entryId: d.id });
        scheduleRevealAutoHide();
      } catch (err) {
        toastError(err);
        return;
      }
    }
    renderDetail();
  });
  pane.querySelectorAll("[data-crypto-reveal]").forEach((btn) =>
    btn.addEventListener("click", async () => {
      const kind = btn.dataset.cryptoReveal;
      const key = kind === "phrase" ? "detailRecoveryPhrase" : "detailWalletPassphrase";
      try {
        S[key] = S[key] != null ? null : await invoke("entry_crypto_secret", { entryId: d.id, kind });
        if (S[key] != null) scheduleRevealAutoHide();
        else cancelRevealAutoHide();
      } catch (err) {
        toastError(err);
        return;
      }
      renderDetail();
    })
  );
  pane.querySelectorAll("[data-crypto-copy]").forEach((btn) =>
    btn.addEventListener("click", async () => {
      try {
        const value = await invoke("entry_crypto_secret", { entryId: d.id, kind: btn.dataset.cryptoCopy });
        await copyText(value);
        toast("ok", "Copiado", S.settings?.clipboard_clear_seconds > 0 ? `Será removido da área de transferência em ${S.settings.clipboard_clear_seconds}s.` : "");
      } catch (err) {
        toastError(err);
      }
    })
  );
  pane.querySelectorAll("[data-copy]").forEach((btn) =>
    btn.addEventListener("click", async () => {
      try {
        let value = "";
        if (btn.dataset.copy === "password") value = await invoke("entry_password", { entryId: d.id });
        else value = d[btn.dataset.copy] || "";
        await copyText(value);
        toast("ok", "Copiado", S.settings?.clipboard_clear_seconds > 0 ? `Será removido da área de transferência em ${S.settings.clipboard_clear_seconds}s.` : "");
      } catch (err) {
        toastError(err);
      }
    })
  );
  pane.querySelectorAll("[data-copy-field]").forEach((btn) =>
    btn.addEventListener("click", async () => {
      const f = (d.fields || []).find((x) => x.name === btn.dataset.copyField);
      if (f) {
        await copyText(f.value);
        toast("ok", "Copiado");
      }
    })
  );
  pane.querySelectorAll("[data-reveal-field]").forEach((btn) =>
    btn.addEventListener("click", () => {
      const row = btn.closest(".kv-row")?.querySelector(".kv-value");
      const f = (d.fields || []).find((x) => x.name === btn.dataset.revealField);
      if (row && f) row.textContent = row.textContent.startsWith("•") ? f.value : "••••••••••";
    })
  );
  pane.querySelector("#detail-dup")?.addEventListener("click", async () => {
    try {
      const newId = await invoke("entry_duplicate", { entryId: d.id });
      await afterMutationRefresh();
      await selectEntry(newId);
      toast("ok", "Entrada duplicada");
    } catch (err) {
      toastError(err);
    }
  });
  pane.querySelector("#detail-del")?.addEventListener("click", async () => {
    const ok = await confirmDialog({
      title: "Excluir entrada",
      message: `“${escapeHtml(d.title)}” será movida para a lixeira do cofre (se houver) e poderá ser restaurada a partir dela. Sem lixeira configurada, a exclusão é permanente.`,
      confirmLabel: "Excluir entrada",
      danger: true,
    });
    if (!ok) return;
    try {
      await invoke("entry_delete", { entryId: d.id });
      deselectEntry();
      await afterMutationRefresh();
      toast("ok", "Entrada excluída");
    } catch (err) {
      toastError(err);
    }
  });
  pane.querySelector("#detail-move")?.addEventListener("click", () => openMoveEntryModal(d));
  pane.querySelector("#totp-toggle-form")?.addEventListener("click", () => toggleTotpForm(pane, d));
  pane.querySelector("#totp-remove")?.addEventListener("click", async () => {
    const ok = await confirmDialog({
      title: "Remover TOTP",
      message: "O segredo TOTP será removido desta entrada. Os códigos 2FA atuais deixarão de poder ser gerados aqui.",
      confirmLabel: "Remover TOTP",
      danger: true,
      iconName: "timer",
    });
    if (!ok) return;
    try {
      await invoke("totp_remove", { entryId: d.id });
      await afterMutationRefresh();
      toast("ok", "TOTP removido");
    } catch (err) {
      toastError(err);
    }
  });
  pane.querySelector("#att-add")?.addEventListener("click", async () => {
    const path = await pickOpenFile("Selecione o arquivo para anexar", []);
    if (!path) return;
    try {
      await invoke("attachment_add", { entryId: d.id, filePath: path });
      await afterMutationRefresh();
      toast("ok", "Anexo adicionado");
    } catch (err) {
      toastError(err, "Não foi possível anexar o arquivo");
    }
  });
  pane.querySelectorAll("[data-att-del]").forEach((btn) =>
    btn.addEventListener("click", async () => {
      try {
        await invoke("attachment_remove", { entryId: d.id, name: btn.dataset.attDel });
        await afterMutationRefresh();
        toast("ok", "Anexo removido");
      } catch (err) {
        toastError(err);
      }
    })
  );
  pane.querySelectorAll("[data-att-save]").forEach((btn) =>
    btn.addEventListener("click", async () => {
      const dest = await pickSaveFile("Salvar anexo", btn.dataset.attSave, []);
      if (!dest) return;
      try {
        await invoke("attachment_save_to", { entryId: d.id, name: btn.dataset.attSave, destPath: dest });
        toast("ok", "Anexo salvo");
      } catch (err) {
        toastError(err);
      }
    })
  );
  pane.querySelector("#history-open")?.addEventListener("click", () => openHistoryModal(d));
  pane.querySelector("#wifi-qr-btn")?.addEventListener("click", async (ev) => {
    const slot = pane.querySelector("#wifi-qr-slot");
    const btn = ev.currentTarget;
    if (!slot) return;
    setButtonLoading(btn, true, "Gerando…");
    try {
      const pw = await invoke("entry_password", { entryId: d.id });
      const payload = `WIFI:T:WPA;S:${wifiQrEscape(d.username)};P:${wifiQrEscape(pw)};;`;
      const svg = await invoke("qr_svg", { text: payload });
      slot.innerHTML = `<div class="qr-box">${svg}</div><p class="small dim" style="margin-top:8px">Aponte a câmera do celular para conectar. Feche o painel ao terminar.</p>`;
    } catch (err) {
      toastError(err, "Não foi possível gerar o QR da rede");
    } finally {
      setButtonLoading(btn, false);
    }
  });
  pane.querySelectorAll("[data-att-preview]").forEach((btn) =>
    btn.addEventListener("click", async () => {
      try {
        const att = await invoke("attachment_content", { entryId: d.id, name: btn.dataset.attPreview });
        const dataUrl = `data:${att.mime};base64,${att.data_base64}`;
        let body;
        if (att.mime.startsWith("image/")) {
          body = `<img src="${dataUrl}" alt="${escapeHtml(att.name)}" style="max-width:100%;height:auto;display:block">`;
        } else {
          const bin = atob(att.data_base64);
          const bytes = Uint8Array.from(bin, (c) => c.charCodeAt(0));
          const text = new TextDecoder().decode(bytes);
          body = `<div class="notes-box" style="white-space:pre-wrap;word-break:break-word;max-height:60vh;overflow:auto">${escapeHtml(text)}</div>`;
        }
        openModal({
          title: att.name,
          wide: true,
          bodyHTML: body,
          actions: [{ id: "close", label: "Fechar", kind: "ghost" }],
        });
      } catch (err) {
        toastError(err, "Não foi possível pré-visualizar o anexo");
      }
    })
  );
}

async function startTotpTicker(pane, entryId) {
  const slot = pane.querySelector("#totp-slot");
  if (!slot) return;
  let current = null;
  const refresh = async () => {
    try {
      current = await invoke("totp_get", { entryId });
    } catch {
      current = null;
    }
    if (!current) {
      slot.innerHTML = `<p class="small dim">Não foi possível gerar o código (segredo inválido?).</p>`;
      return;
    }
    draw();
  };
  const draw = () => {
    if (!current) return;
    const remaining = Math.max(0, current.valid_for_secs);
    const pct = current.period > 0 ? Math.round((remaining / current.period) * 100) : 0;
    const grouped = current.code.length > 3 ? `${current.code.slice(0, 3)} ${current.code.slice(3)}` : current.code;
    slot.innerHTML = `
      <div class="totp-box">
        <div class="row between">
          <span class="totp-code">${escapeHtml(grouped)}</span>
          <span class="progress-ring-wrap" title="Tempo restante">
            <svg width="44" height="44" viewBox="0 0 44 44">
              <circle cx="22" cy="22" r="18" fill="none" stroke="#262626" stroke-width="4"></circle>
              <circle cx="22" cy="22" r="18" fill="none" stroke="#ffffff" stroke-width="4" stroke-linecap="round"
                stroke-dasharray="${2 * Math.PI * 18}" stroke-dashoffset="${2 * Math.PI * 18 * (1 - pct / 100)}"></circle>
            </svg>
            <span class="ring-num">${remaining}s</span>
          </span>
        </div>
        <div class="totp-bar"><div style="width:${pct}%"></div></div>
        <div class="row" style="margin-top:12px">
          <button class="btn sm" id="totp-copy">${icon("copy", "sm")} Copiar código</button>
          <span class="small dim">${escapeHtml(current.issuer || current.label || "")} · ${current.algorithm} · ${current.digits} dígitos</span>
        </div>
      </div>`;
    slot.querySelector("#totp-copy")?.addEventListener("click", async () => {
      await copyText(current.code);
      toast("ok", "Código copiado");
    });
  };
  await refresh();
  S.totpTimer = setInterval(() => {
    if (!document.body.contains(slot)) {
      clearInterval(S.totpTimer);
      S.totpTimer = null;
      return;
    }
    if (current) {
      current = { ...current, valid_for_secs: Math.max(0, current.valid_for_secs - 1) };
      if (current.valid_for_secs <= 0) refresh();
      else draw();
    }
  }, 1000);
}

async function toggleTotpForm(pane, d) {
  const slot = pane.querySelector("#totp-form-slot");
  if (!slot) return;
  if (slot.style.display !== "none") {
    slot.style.display = "none";
    return;
  }
  slot.style.display = "block";
  slot.innerHTML = `
    <div class="field"><label>Segredo (Base32) ou URL otpauth://</label>
      <input class="input mono" id="totp-secret" placeholder="JBSWY3DPEHPK3PXP ou otpauth://totp/…">
      <p class="hint">Se colar a URL completa, os campos abaixo são ignorados.</p></div>
    <div class="grid-2 odd-fill">
      <div class="field"><label>Emissor</label><input class="input" id="totp-issuer" placeholder="Ex.: Minha Loja"></div>
      <div class="field"><label>Conta/Rótulo</label><input class="input" id="totp-label" value="${escapeHtml(d.username || d.title || "")}"></div>
      <div class="field"><label>Dígitos</label><select class="input" id="totp-digits"><option value="6">6</option><option value="7">7</option><option value="8">8</option></select></div>
      <div class="field"><label>Período (segundos)</label><input class="input" type="number" id="totp-period" value="30" min="15" max="120"></div>
      <div class="field"><label>Algoritmo</label><select class="input" id="totp-alg"><option>SHA1</option><option>SHA256</option><option>SHA512</option></select></div>
    </div>
    <div class="row" style="flex-wrap:wrap">
      <button class="btn primary sm" id="totp-save">${icon("save", "sm")} Salvar TOTP</button>
      <button class="btn sm" id="totp-qr">${icon("qr-code", "sm")} Mostrar QR Code</button>
    </div>
    <div id="totp-qr-slot" style="margin-top:14px;text-align:center"></div>`;

  slot.querySelector("#totp-save").addEventListener("click", async (e) => {
    const btn = e.currentTarget;
    setButtonLoading(btn, true, "Salvando…");
    try {
      await invoke("totp_set", {
        entryId: d.id,
        input: {
          secret: slot.querySelector("#totp-secret").value,
          issuer: slot.querySelector("#totp-issuer").value,
          label: slot.querySelector("#totp-label").value,
          digits: Number(slot.querySelector("#totp-digits").value),
          period: Number(slot.querySelector("#totp-period").value),
          algorithm: slot.querySelector("#totp-alg").value,
        },
      });
      await loadDetail(d.id);
      toast("ok", "TOTP configurado");
    } catch (err) {
      toastError(err, "Não foi possível salvar o TOTP");
    } finally {
      setButtonLoading(btn, false);
    }
  });
  slot.querySelector("#totp-qr").addEventListener("click", async () => {
    const qrSlot = slot.querySelector("#totp-qr-slot");
    try {
      const svg = await invoke("totp_qr", { entryId: d.id });
      qrSlot.innerHTML = `<div class="qr-box">${svg}</div><p class="small dim" style="margin-top:8px">Escaneie com o autenticador para importar o segredo.</p>`;
    } catch (err) {
      toastError(err, "QR Code indisponível");
    }
  });
}

/* ----------------------------- Histórico ------------------------------ */

async function openHistoryModal(d) {
  let items = [];
  try {
    items = await invoke("entry_history", { entryId: d.id });
  } catch (err) {
    toastError(err);
    return;
  }
  const m = openModal({
    title: "Histórico de alterações",
    wide: true,
    bodyHTML: `
      <p class="small muted" style="margin-bottom:14px">Versões anteriores de “${escapeHtml(d.title)}”, da mais recente para a mais antiga. Restaurar cria uma nova versão com o conteúdo escolhido.</p>
      <div id="hist-list">
        ${items
          .map(
            (h) => `
          <div class="history-row">
            ${icon("history")}
            <span class="h-main"><span class="h-title">${escapeHtml(h.title || "(sem título)")}</span><br><span class="h-sub">${escapeHtml(h.username || "—")} · ${formatDateTime(h.modified)}</span></span>
            <button class="btn sm ghost" data-hist-view="${h.index}">${icon("eye", "sm")} Ver</button>
            <button class="btn sm" data-hist-restore="${h.index}">${icon("rotate-ccw", "sm")} Restaurar</button>
            <button class="icon-btn" data-hist-del="${h.index}" title="Excluir versão">${icon("trash-2")}</button>
          </div>`
          )
          .join("")}
      </div>`,
    actions: [{ id: "close", label: "Fechar", kind: "ghost" }],
    onOpen: (overlay, close) => {
      overlay.querySelectorAll("[data-hist-view]").forEach((btn) =>
        btn.addEventListener("click", async () => {
          try {
            const snap = await invoke("entry_history_detail", { entryId: d.id, index: Number(btn.dataset.histView) });
            openModal({
              title: "Versão anterior (somente leitura)",
              bodyHTML: `
                ${kvRow("Título", snap.title)}
                ${kvRow("Usuário", snap.username)}
                ${kvRow("Senha", "••••••••••••", { mono: true })}
                ${kvRow("URL", snap.url)}
                ${snap.notes ? `<div class="field"><label>Observações</label><div class="notes-box">${escapeHtml(snap.notes)}</div></div>` : ""}
                <p class="small dim">Modificada em ${formatDateTime(snap.times.last_modification)}</p>`,
              actions: [{ id: "close", label: "Fechar", kind: "primary" }],
            });
          } catch (err) {
            toastError(err);
          }
        })
      );
      overlay.querySelectorAll("[data-hist-restore]").forEach((btn) =>
        btn.addEventListener("click", async () => {
          try {
            await invoke("entry_restore_history", { entryId: d.id, index: Number(btn.dataset.histRestore) });
            close("done");
            await afterMutationRefresh();
            toast("ok", "Versão restaurada");
          } catch (err) {
            toastError(err);
          }
        })
      );
      overlay.querySelectorAll("[data-hist-del]").forEach((btn) =>
        btn.addEventListener("click", async () => {
          const ok = await confirmDialog({
            title: "Excluir versão do histórico",
            message: "Esta versão será removida do histórico desta entrada. A entrada atual não é afetada.",
            confirmLabel: "Excluir versão",
            danger: true,
            iconName: "history",
          });
          if (!ok) return;
          try {
            await invoke("entry_delete_history", { entryId: d.id, index: Number(btn.dataset.histDel) });
            close("done");
            await afterMutationRefresh();
            toast("ok", "Versão excluída do histórico");
          } catch (err) {
            toastError(err);
          }
        })
      );
    },
  });
  return m;
}

/* --------------------------- Mover entrada ---------------------------- */

function groupOptionsHtml(selectedId) {
  return flattenGroups(S.tree)
    .map((g) => `<option value="${g.id}" ${g.id === selectedId ? "selected" : ""}>${"— ".repeat(g.depth)}${escapeHtml(g.name || "Cofre")}</option>`)
    .join("");
}

async function openMoveEntryModal(d) {
  openModal({
    title: "Mover entrada",
    bodyHTML: `
      <div class="field"><label>Grupo de destino</label>
        <select class="input" id="move-group">${groupOptionsHtml(d.group_id)}</select>
      </div>`,
    actions: [
      { id: "cancel", label: "Cancelar", kind: "ghost" },
      {
        id: "ok",
        label: "Mover",
        kind: "primary",
        icon: "folder",
        onClick: async (overlay, close) => {
          try {
            await invoke("entry_move", { entryId: d.id, groupId: overlay.querySelector("#move-group").value });
            close("done");
            await afterMutationRefresh();
            toast("ok", "Entrada movida");
          } catch (err) {
            showFormError(overlay, typeof err === "string" ? err : "Não foi possível mover a entrada.");
            return true;
          }
        },
      },
    ],
  });
}

/* ------------------------- Editor de entrada -------------------------- */

function fieldRepeatersHtml(fields, customData) {
  const rows = (list, kind) =>
    (list || [])
      .map(
        (f, i) => `
      <div class="field-repeater-row" data-kind="${kind}">
        <input class="input fr-name" placeholder="Nome" value="${escapeHtml(f.name || "")}">
        <input class="input fr-value mono" placeholder="Valor" value="${escapeHtml(f.value || "")}">
        ${kind === "fields" ? `<label class="fr-prot"><input type="checkbox" class="fr-protected" ${f.protected ? "checked" : ""}> protegido</label>` : `<span style="width:74px"></span>`}
        <button type="button" class="icon-btn fr-del" title="Remover campo">${icon("trash-2")}</button>
      </div>`
      )
      .join("");
  return { fields: rows(fields, "fields"), customData: rows(customData, "customData") };
}

export async function openEntryEditor(entryId, presetGroupId) {
  let detail = null;
  if (entryId) {
    try {
      detail = await invoke("entry_detail", { entryId });
    } catch (err) {
      toastError(err, "Não foi possível abrir a entrada para edição");
      return;
    }
  }
  // Senha e segredo TOTP nunca vêm no detalhe: buscar sob demanda. Se a
  // busca falhar, não abrir o editor com campos vazios (salvar apagaria).
  let editorPassword = "";
  let editorOtp = "";
  if (detail) {
    try {
      [editorPassword, editorOtp] = await Promise.all([
        invoke("entry_password", { entryId }),
        invoke("entry_otp", { entryId }),
      ]);
    } catch (err) {
      toastError(err, "Não foi possível carregar os segredos da entrada");
      return;
    }
  }
  const groupId = detail?.group_id || presetGroupId || S.selectedGroupId || S.tree?.id;
  const isCryptoInitial = detail?.entry_type === "crypto";
  const pubVal = (name) => detail?.fields?.find((f) => f.name === name)?.value || "";
  // Segredos crypto são buscados ao abrir; salvar antes disso apagaria a frase.
  let cryptoSecretsReady = !(
    detail?.entry_type === "crypto" &&
    (detail.has_recovery_phrase || detail.has_wallet_passphrase)
  );
  // Campos crypto públicos vão para a seção dedicada; segredos nunca vêm no
  // detalhe. Nada disso entra nos repetidores genéricos.
  const repFields = (detail?.fields || []).filter(
    (f) => !CRYPTO_PUBLIC_NAMES.has(f.name) && f.name !== "Recovery Phrase" && f.name !== "Wallet Passphrase"
  );
  const rep = fieldRepeatersHtml(repFields, detail?.custom_data);
  const typeOptions = ENTRY_TYPES.map(
    (t) => `<option value="${t.id}" ${detail?.entry_type === t.id ? "selected" : ""}>${escapeHtml(t.label)}</option>`
  ).join("");
  const iconOptions = [`<option value="">Padrão (nenhum)</option>`]
    .concat(Array.from({ length: 25 }, (_, i) => `<option value="${i}" ${detail?.icon_builtin === i ? "selected" : ""}>Ícone padrão KeePass nº ${i}</option>`))
    .join("");

  const m = openModal({
    title: detail ? "Editar entrada" : "Nova entrada",
    wide: true,
    bodyHTML: `
      ${errorBoxHtml()}
      <h4 class="form-section-title">${icon("key-round", "sm")} Identificação</h4>
      <div class="grid-2">
        <div class="field"><label>Título *</label><input class="input" id="ed-title" value="${escapeHtml(detail?.title || "")}" placeholder="Ex.: Conta do banco"></div>
        <div class="field"><label>Tipo</label><select class="input" id="ed-type">${typeOptions}</select></div>
        <div class="field"><label>Grupo</label><select class="input" id="ed-group">${groupOptionsHtml(groupId)}</select></div>
        <div class="field"><label>Ícone</label><select class="input" id="ed-icon">${iconOptions}</select></div>
        <div class="field" id="ed-username-field"><label>Nome de usuário</label><input class="input" id="ed-username" value="${escapeHtml(detail?.username || "")}" autocomplete="off"></div>
        <div class="field" id="ed-url-field"><label>URL</label><input class="input" id="ed-url" value="${escapeHtml(detail?.url || "")}" placeholder="https://…"></div>
      </div>
      <h4 class="form-section-title">${icon("lock", "sm")} Credenciais</h4>
      <div class="field"><label id="ed-password-label">Senha</label>
        <div class="password-field-row">
          <input class="input" id="ed-password" type="password" value="${escapeHtml(editorPassword)}" autocomplete="new-password">
          <button type="button" class="btn" id="ed-pass-eye" title="Mostrar/ocultar senha">${icon("eye")}</button>
          <button type="button" class="btn" id="ed-pass-gen" title="Gerar senha segura">${icon("dices")}</button>
          <button type="button" class="btn" id="ed-pass-copy" title="Copiar senha">${icon("copy")}</button>
        </div>
        <div id="ed-strength"></div>
        <p class="hint dim" id="ed-password-hint" style="display:none;margin-top:4px">É a senha/PIN definida no app da carteira. Gerar uma nova aqui não altera o app — só anote a senha que você já usa.</p>
      </div>
      <div id="ed-crypto-section" style="display:${isCryptoInitial ? "" : "none"}">
        <h4 class="form-section-title">${icon("wallet", "sm")} Carteira crypto</h4>
        <div class="field"><label>Frase de recuperação (BIP39)</label>
          <div class="password-field-row" style="align-items:flex-start">
            <textarea class="input mono crypto-phrase-blurred" id="ed-crypto-phrase" rows="3" spellcheck="false" autocomplete="off" placeholder="abandon abandon … about"></textarea>
            <button type="button" class="btn" id="ed-crypto-phrase-eye" title="Mostrar/ocultar frase">${icon("eye")}</button>
          </div>
          <div id="ed-crypto-phrase-status" class="small dim" style="margin-top:4px"></div>
          <p class="hint dim">Guardada como campo protegido no cofre. Nunca cole a frase em sites ou apps não oficiais.</p>
        </div>
        <div class="field"><label>Passphrase BIP39 (opcional — diferente da senha da carteira)</label>
          <div class="password-field-row">
            <input class="input" id="ed-crypto-passphrase" type="password" autocomplete="new-password">
            <button type="button" class="btn" id="ed-crypto-passphrase-eye" title="Mostrar/ocultar passphrase">${icon("eye")}</button>
          </div>
        </div>
        <div class="grid-2 odd-fill">
          <div class="field"><label>Rede</label><input class="input" id="ed-crypto-network" value="${escapeHtml(pubVal("Network"))}" placeholder="Ex.: Bitcoin, Ethereum, Solana"></div>
          <div class="field"><label>Software da carteira</label><input class="input" id="ed-crypto-software" value="${escapeHtml(pubVal("Wallet Software"))}" placeholder="Ex.: MetaMask, Electrum, Ledger"></div>
          <div class="field"><label>Endereço público principal</label><input class="input mono" id="ed-crypto-address" value="${escapeHtml(pubVal("Public Address"))}" placeholder="bc1… / 0x…"></div>
          <div class="field"><label>XPUB / chave pública estendida</label><input class="input mono" id="ed-crypto-xpub" value="${escapeHtml(pubVal("Extended Public Key"))}" placeholder="xpub… / ypub… / zpub…"></div>
          <div class="field"><label>Derivation path</label><input class="input mono" id="ed-crypto-derivation" value="${escapeHtml(pubVal("Derivation Path"))}" placeholder="m/44'/0'/0'"></div>
        </div>
      </div>
      <h4 class="form-section-title">${icon("folder", "sm")} Classificação</h4>
      <div class="field"><label>Observações</label><textarea class="input" id="ed-notes">${escapeHtml(detail?.notes || "")}</textarea></div>
      <div class="grid-2">
        <div class="field"><label>Tags (separadas por vírgula)</label><input class="input" id="ed-tags" value="${escapeHtml((detail?.tags || []).join(", "))}"></div>
        <div class="field" id="ed-otp-field"><label>Código 2FA — URL otpauth:// ou segredo (opcional)</label><input class="input mono" id="ed-otp" value="${escapeHtml(editorOtp)}" placeholder="otpauth://totp/…"></div>
      </div>
      <div class="row" style="margin-bottom:16px;flex-wrap:wrap">
        <label class="row" style="cursor:pointer"><input type="checkbox" id="ed-favorite" ${detail?.favorite ? "checked" : ""}> <span>Adicionar aos favoritos</span></label>
        <label class="row" style="cursor:pointer"><input type="checkbox" id="ed-expires" ${detail?.times?.expires ? "checked" : ""}> <span>Definir expiração</span></label>
        <input class="input" type="datetime-local" id="ed-expiry" style="width:220px" value="${detail?.times?.expiry ? String(detail.times.expiry).slice(0, 16) : ""}">
      </div>
      <h4 class="form-section-title">${icon("list-checks", "sm")} Campos personalizados</h4>
      <div id="ed-fields">${rep.fields}</div>
      <button type="button" class="btn sm ghost" id="ed-add-field">${icon("plus", "sm")} Adicionar campo</button>
      <h4 class="form-section-title">${icon("database", "sm")} Dados personalizados</h4>
      <div id="ed-custom">${rep.customData}</div>
      <button type="button" class="btn sm ghost" id="ed-add-custom">${icon("plus", "sm")} Adicionar dado</button>
      <p class="hint dim" style="margin-top:12px">Anexos são gerenciados no painel de detalhes da entrada, após salvar.</p>`,
    actions: [
      { id: "cancel", label: "Cancelar", kind: "ghost" },
      {
        id: "save",
        label: detail ? "Salvar alterações" : "Criar entrada",
        kind: "primary",
        icon: "save",
        onClick: async (overlay, close) => {
          const q = (s) => overlay.querySelector(s);
          const title = q("#ed-title").value.trim();
          if (!title) {
            showFormError(overlay, "Informe um título para a entrada.");
            return true;
          }
          const readRows = (kind) =>
            [...overlay.querySelectorAll(`[data-kind="${kind}"]`)].map((row) => ({
              name: row.querySelector(".fr-name").value.trim(),
              value: row.querySelector(".fr-value").value,
              protected: !!row.querySelector(".fr-protected")?.checked,
            })).filter((f) => f.name && f.name !== "Recovery Phrase" && f.name !== "Wallet Passphrase");
          const isCrypto = q("#ed-type").value === "crypto";
          if (isCrypto && !cryptoSecretsReady) {
            showFormError(overlay, "Aguarde os dados da carteira carregarem antes de salvar.");
            return true;
          }
          const cryptoPhrase = isCrypto ? q("#ed-crypto-phrase").value : "";
          const input = {
            groupId: q("#ed-group").value,
            title,
            // Ao converter para crypto, usuário/URL/2FA preexistentes são
            // preservados (backend não os usa), não apagados pelo formulário.
            username: isCrypto ? detail?.username || "" : q("#ed-username").value,
            password: q("#ed-password").value,
            url: isCrypto ? detail?.url || "" : q("#ed-url").value,
            notes: q("#ed-notes").value,
            tags: q("#ed-tags").value,
            entryType: q("#ed-type").value,
            favorite: q("#ed-favorite").checked,
            expires: q("#ed-expires").checked,
            expiry: q("#ed-expiry").value ? `${q("#ed-expiry").value}:00` : null,
            iconBuiltin: q("#ed-icon").value === "" ? null : Number(q("#ed-icon").value),
            otp: isCrypto ? editorOtp : q("#ed-otp").value,
            fields: readRows("fields"),
            customData: readRows("customData"),
            crypto: isCrypto
              ? {
                  recoveryPhrase: cryptoPhrase,
                  walletPassphrase: q("#ed-crypto-passphrase").value,
                  network: q("#ed-crypto-network").value,
                  walletSoftware: q("#ed-crypto-software").value,
                  publicAddress: q("#ed-crypto-address").value,
                  extendedPublicKey: q("#ed-crypto-xpub").value,
                  derivationPath: q("#ed-crypto-derivation").value,
                  allowUnverifiedPhrase: false,
                }
              : null,
          };
          if (isCrypto && !cryptoPhrase.trim()) {
            const okEmpty = await confirmDialog({
              title: "Salvar sem frase de recuperação",
              message: "Este cofre <strong>não guardará a frase</strong> desta carteira. Isso é esperado em carteiras de hardware ou watch-only — mas, numa carteira de software, perder o acesso sem a frase significa perder os fundos.",
              confirmLabel: "Salvar sem frase",
              danger: true,
              iconName: "wallet",
            });
            if (!okEmpty) return true;
          }
          const attemptSave = (allowUnverified) => {
            const inp = allowUnverified
              ? { ...input, crypto: { ...input.crypto, allowUnverifiedPhrase: true } }
              : input;
            return detail
              ? invoke("entry_update", { entryId: detail.id, input: inp })
              : invoke("entry_create", { input: inp });
          };
          try {
            let saved;
            try {
              saved = await attemptSave(false);
            } catch (err) {
              if (!(typeof err === "string" && err.startsWith("CRYPTO_PHRASE_UNVERIFIED"))) throw err;
              const okUnverified = await confirmDialog({
                title: "Frase fora do padrão BIP39 em inglês",
                message: "As palavras ou o checksum desta frase <strong>não conferem</strong> com o BIP39 em inglês. Pode ser uma frase em outro idioma ou de outro formato (SLIP-39, Electrum), mas também pode ser um erro de digitação — confira antes de continuar.",
                confirmLabel: "Salvar assim mesmo",
                danger: true,
                iconName: "triangle-alert",
              });
              if (!okUnverified) return true;
              saved = await attemptSave(true);
            }
            close("saved");
            await afterMutationRefresh();
            await selectEntry(saved.id);
            toast("ok", detail ? "Entrada atualizada" : "Entrada criada");
          } catch (err) {
            showFormError(overlay, typeof err === "string" ? err : "Não foi possível salvar a entrada.");
            return true;
          }
        },
      },
    ],
    onOpen: (overlay) => {
      bindFieldRepeater(overlay, "#ed-fields", "fields");
      bindFieldRepeater(overlay, "#ed-custom", "customData");
      overlay.querySelector("#ed-add-field").addEventListener("click", () => addFieldRow(overlay, "#ed-fields", "fields"));
      overlay.querySelector("#ed-add-custom").addEventListener("click", () => addFieldRow(overlay, "#ed-custom", "customData"));
      overlay.querySelector("#ed-pass-eye").addEventListener("click", () => {
        const inp = overlay.querySelector("#ed-password");
        inp.type = inp.type === "password" ? "text" : "password";
      });
      overlay.querySelector("#ed-pass-copy").addEventListener("click", async () => {
        await copyText(overlay.querySelector("#ed-password").value);
        toast("ok", "Senha copiada");
      });
      overlay.querySelector("#ed-pass-gen").addEventListener("click", async () => {
        try {
          const pw = await invoke("generator_password", {
            options: { length: 20, uppercase: true, lowercase: true, digits: true, special: true, excludeAmbiguous: false, customChars: "" },
          });
          const inp = overlay.querySelector("#ed-password");
          inp.value = pw;
          inp.type = "text";
          await updateEditorStrength(overlay, pw);
        } catch (err) {
          toastError(err);
        }
      });
      let debounce = null;
      overlay.querySelector("#ed-password").addEventListener("input", (e) => {
        clearTimeout(debounce);
        debounce = setTimeout(() => updateEditorStrength(overlay, e.target.value), 350);
      });
      if (editorPassword) updateEditorStrength(overlay, editorPassword);
      const typeSel = overlay.querySelector("#ed-type");
      const applyTypeMode = () => {
        const isCrypto = typeSel.value === "crypto";
        const show = (sel, on) => {
          const el = overlay.querySelector(sel);
          if (el) el.style.display = on ? "" : "none";
        };
        show("#ed-crypto-section", isCrypto);
        show("#ed-username-field", !isCrypto);
        show("#ed-url-field", !isCrypto);
        show("#ed-otp-field", !isCrypto);
        show("#ed-pass-gen", !isCrypto);
        show("#ed-password-hint", isCrypto);
        const label = overlay.querySelector("#ed-password-label");
        if (label) label.textContent = isCrypto ? "Senha/PIN atual da carteira" : "Senha";
      };
      typeSel.addEventListener("change", applyTypeMode);
      applyTypeMode();
      overlay.querySelector("#ed-crypto-phrase-eye")?.addEventListener("click", () => {
        overlay.querySelector("#ed-crypto-phrase")?.classList.toggle("crypto-phrase-blurred");
      });
      overlay.querySelector("#ed-crypto-passphrase-eye")?.addEventListener("click", () => {
        const inp = overlay.querySelector("#ed-crypto-passphrase");
        if (inp) inp.type = inp.type === "password" ? "text" : "password";
      });
      let phraseDebounce = null;
      overlay.querySelector("#ed-crypto-phrase")?.addEventListener("input", (e) => {
        clearTimeout(phraseDebounce);
        phraseDebounce = setTimeout(() => updateCryptoPhraseStatus(overlay, e.target.value), 350);
      });
      if (detail?.entry_type === "crypto") {
        (async () => {
          try {
            if (detail.has_recovery_phrase) {
              const phrase = await invoke("entry_crypto_secret", { entryId: detail.id, kind: "phrase" });
              const el = overlay.querySelector("#ed-crypto-phrase");
              if (el) {
                el.value = phrase;
                await updateCryptoPhraseStatus(overlay, phrase);
              }
            }
            if (detail.has_wallet_passphrase) {
              const el = overlay.querySelector("#ed-crypto-passphrase");
              if (el) el.value = await invoke("entry_crypto_secret", { entryId: detail.id, kind: "passphrase" });
            }
            cryptoSecretsReady = true;
          } catch {
            // Falha ao carregar: mantém bloqueado para não apagar a frase ao salvar.
          }
        })();
      }
    },
  });
  return m;
}

async function updateCryptoPhraseStatus(overlay, phrase) {
  const host = overlay.querySelector("#ed-crypto-phrase-status");
  if (!host) return;
  if (!phrase.trim()) {
    host.innerHTML = "";
    return;
  }
  try {
    const st = await invoke("crypto_phrase_status", { phrase });
    if (st.count_ok && st.known_words && st.checksum_ok) {
      host.innerHTML = `${icon("check-circle-2", "sm")} ${st.word_count} palavras · checksum BIP39 válido`;
    } else if (!st.count_ok) {
      host.innerHTML = `${icon("triangle-alert", "sm")} ${st.word_count} palavra(s) — use 12, 15, 18, 21 ou 24`;
    } else {
      host.innerHTML = `${icon("triangle-alert", "sm")} ${st.word_count} palavras · palavras/checksum não conferem (outro idioma/formato?) — salvar exigirá confirmação`;
    }
  } catch {
    host.innerHTML = "";
  }
}

async function updateEditorStrength(overlay, password) {
  const host = overlay.querySelector("#ed-strength");
  if (!host) return;
  if (!password) {
    host.innerHTML = "";
    return;
  }
  try {
    const s = await invoke("password_strength", { password });
    host.innerHTML = strengthHtml(s);
  } catch {
    host.innerHTML = "";
  }
}

function bindFieldRepeater(overlay, selector, _kind) {
  overlay.querySelectorAll(`${selector} .fr-del`).forEach((btn) =>
    btn.addEventListener("click", () => btn.closest(".field-repeater-row")?.remove())
  );
}

function addFieldRow(overlay, selector, kind) {
  const host = overlay.querySelector(selector);
  if (!host) return;
  const div = document.createElement("div");
  div.className = "field-repeater-row";
  div.dataset.kind = kind;
  div.innerHTML = `
    <input class="input fr-name" placeholder="Nome">
    <input class="input fr-value mono" placeholder="Valor">
    ${kind === "fields" ? `<label class="fr-prot"><input type="checkbox" class="fr-protected"> protegido</label>` : `<span style="width:74px"></span>`}
    <button type="button" class="icon-btn fr-del" title="Remover campo">${icon("trash-2")}</button>`;
  host.appendChild(div);
  div.querySelector(".fr-del").addEventListener("click", () => div.remove());
  div.querySelector(".fr-name").focus();
}

/* --------------------------- Modais de grupo -------------------------- */

export async function openGroupModal(parentId, editGroupId) {
  const editing = editGroupId ? findGroup(S.tree, editGroupId) : null;
  openModal({
    title: editing ? "Editar grupo" : "Novo grupo",
    bodyHTML: `
      ${errorBoxHtml()}
      <div class="field"><label>Nome *</label><input class="input" id="grp-name" value="${escapeHtml(editing?.name || "")}" placeholder="Ex.: Bancos"></div>
      <div class="field"><label>Observações</label><textarea class="input" id="grp-notes">${escapeHtml(editing?.notes || "")}</textarea></div>
      ${editing ? "" : `<p class="hint dim">Será criado dentro de “${escapeHtml(findGroup(S.tree, parentId || S.tree?.id)?.name || "Cofre")}”.</p>`}`,
    actions: [
      { id: "cancel", label: "Cancelar", kind: "ghost" },
      {
        id: "save",
        label: editing ? "Salvar" : "Criar grupo",
        kind: "primary",
        icon: "folder-plus",
        onClick: async (overlay, close) => {
          const name = overlay.querySelector("#grp-name").value.trim();
          if (!name) {
            showFormError(overlay, "Informe o nome do grupo.");
            return true;
          }
          try {
            if (editing) {
              await invoke("group_update", { groupId: editing.id, name, notes: overlay.querySelector("#grp-notes").value || null });
            } else {
              const newId = await invoke("group_create", {
                parentId: parentId || S.tree.id,
                name,
                notes: overlay.querySelector("#grp-notes").value || null,
              });
              S.selectedGroupId = newId;
              S.expandedGroups.add(newId);
            }
            close("saved");
            await afterMutationRefresh();
            toast("ok", editing ? "Grupo atualizado" : "Grupo criado");
          } catch (err) {
            showFormError(overlay, typeof err === "string" ? err : "Não foi possível salvar o grupo.");
            return true;
          }
        },
      },
    ],
  });
}

async function openGroupDeleteModal(groupId) {
  const group = findGroup(S.tree, groupId);
  if (!group) return;
  openModal({
    title: "Excluir grupo",
    bodyHTML: `
      <p style="color:var(--text-2);font-size:13.5px;line-height:1.6">
        O que fazer com as ${group.entry_count_total} entrada(s) de “${escapeHtml(group.name)}” (incluindo subgrupos)?
      </p>
      <div style="margin-top:14px;display:flex;flex-direction:column;gap:8px">
        <label class="row" style="cursor:pointer;align-items:flex-start"><input type="radio" name="grp-del-mode" value="trash" checked style="margin-top:2px"><span><strong>Mover para a lixeira</strong><br><span class="small dim">Envia o grupo (com entradas e subgrupos) para a lixeira do cofre, se ela existir.</span></span></label>
        <label class="row" style="cursor:pointer;align-items:flex-start"><input type="radio" name="grp-del-mode" value="promote" style="margin-top:2px"><span><strong>Manter entradas no grupo pai</strong><br><span class="small dim">Move entradas e subgrupos para o grupo pai e exclui apenas este grupo vazio.</span></span></label>
        <label class="row" style="cursor:pointer;align-items:flex-start"><input type="radio" name="grp-del-mode" value="delete" style="margin-top:2px"><span><strong>Excluir permanentemente</strong><br><span class="small dim">Apaga o grupo, suas entradas e subgrupos do cofre. Não pode ser desfeito.</span></span></label>
      </div>`,
    actions: [
      { id: "cancel", label: "Cancelar", kind: "ghost" },
      {
        id: "ok",
        label: "Aplicar",
        kind: "danger",
        icon: "trash-2",
        onClick: async (overlay, close) => {
          const mode = overlay.querySelector('input[name="grp-del-mode"]:checked')?.value || "trash";
          try {
            await invoke("group_delete", { groupId, mode });
            close("done");
            if (S.selectedGroupId === groupId) S.selectedGroupId = S.tree.id;
            await afterMutationRefresh();
            toast("ok", "Grupo excluído");
          } catch (err) {
            showFormError(overlay, typeof err === "string" ? err : "Não foi possível excluir o grupo.");
            return true;
          }
        },
      },
    ],
  });
}
