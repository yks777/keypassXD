/* Command Palette (Ctrl+K): busca instantânea, agrupamento por seção,
   navegação por teclado, histórico de uso. Nunca expõe senhas ou segredos.
   É um overlay autossuficiente: main.js apenas cria, monta e liga o atalho. */

import { S, invoke, entryTypeMeta, escapeHtml } from "./api.js";
import { icon } from "./icons.js";
import { toast, toastError } from "./ui.js";

const PANEL_ID = "cp-panel";
const INPUT_ID = "cp-input";
const LIST_ID = "cp-list";

const MAX_HISTORY = 12;
const MAX_ENTRIES = 14;

let root = null;
let input = null;
let list = null;
let historyIds = [];

let visible = false;
let selected = 0;
let flat = []; // { kind, section, item }

let opts = {
  onEntrySelect: () => {},
  onAction: () => {},
  isVaultUnlocked: () => !!S.vault?.open && !S.vault?.locked,
};

/* ---------- Ações fixas (sem segredos) ---------- */

const FIXED = [
  { id: "nav.vault", title: "Meu Cofre", subtitle: "Entradas e grupos", icon: "vault", kind: "nav", page: "vault" },
  { id: "nav.dashboard", title: "Dashboard", subtitle: "Visão geral do cofre", icon: "layout-dashboard", kind: "nav", page: "dashboard" },
  { id: "nav.generator", title: "Gerador de Senhas", subtitle: "Gerar senha segura", icon: "dices", kind: "nav", page: "generator" },
  { id: "nav.reports", title: "Relatórios", subtitle: "Expiração e força de senhas", icon: "heart-pulse", kind: "nav", page: "reports" },
  { id: "nav.backup", title: "Backup", subtitle: "Exportar/importar cofre", icon: "archive", kind: "nav", page: "backup" },
  { id: "nav.settings", title: "Configurações", subtitle: "Preferências do aplicativo", icon: "settings", kind: "nav", page: "settings" },
  { id: "nav.help", title: "Ajuda", subtitle: "Atalhos de teclado", icon: "circle-help", kind: "nav", page: "help" },
  { id: "nav.about", title: "Sobre o KeyPassXD", subtitle: "Versão e licença", icon: "info", kind: "nav", page: "about" },
  { id: "entry.new", title: "Nova entrada", subtitle: "Adicionar credencial ao cofre", icon: "plus", kind: "entry-new" },
  { id: "group.new", title: "Novo grupo", subtitle: "Organizar entradas por grupo", icon: "folder-plus", kind: "group-new" },
  { id: "vault.lock", title: "Bloquear cofre", subtitle: "Exigir senha para acessar novamente", icon: "lock", kind: "vault-lock" },
  { id: "vault.save", title: "Salvar cofre", subtitle: "Gravar alterações em disco", icon: "save", kind: "vault-save" },
  { id: "vault.lockall", title: "Bloquear todos os cofres", subtitle: "Limpar sessões em memória", icon: "lock", kind: "vault-lockall" },
];

/* ---------- Histórico (memória da sessão, sem segredos) ---------- */

function historyPush(id) {
  historyIds = historyIds.filter((x) => x !== id);
  historyIds.unshift(id);
  if (historyIds.length > MAX_HISTORY) historyIds.length = MAX_HISTORY;
}

function historyItems() {
  return historyIds.map((id) => {
    const fixed = FIXED.find((f) => f.id === id);
    if (fixed) return { ...fixed, fromHistory: true };
    return { id, title: id, subtitle: "Histórico", icon: "history", kind: "history" };
  });
}

/* ---------- Correspondência simples ---------- */

function matches(text, q) {
  if (!q) return true;
  const t = String(text || "").toLowerCase();
  const qq = q.toLowerCase();
  return t.includes(qq);
}

function score(item, q) {
  if (!q) return 0;
  const t = String((item.title || "") + " " + (item.subtitle || "")).toLowerCase();
  const qq = q.toLowerCase();
  const i = t.indexOf(qq);
  return i < 0 ? 99 : i;
}

/* ---------- Montagem dos resultados ---------- */

async function buildResults(q) {
  const sections = [];

  // Histórico
  const hist = historyItems().filter((h) => matches(h.title || h.id, q));
  if (hist.length) {
    sections.push({ section: "Histórico", items: hist.slice(0, 6) });
  }

  // Ações fixas
  const actions = FIXED.filter((a) =>
    matches(a.title, q) || matches(a.subtitle, q) || matches(a.id, q)
  );
  if (actions.length) {
    sections.push({ section: "Ações", items: actions.sort((a, b) => score(a, q) - score(b, q)).slice(0, 10) });
  }

  // Entradas (apenas cofre desbloqueado)
  if (opts.isVaultUnlocked()) {
    try {
      const entries = await invoke("search_entries", { query: q || "" });
      const ent = entries
        .slice(0, MAX_ENTRIES)
        .map((e) => ({
          id: `entry:${e.id}`,
          title: e.title || "(sem título)",
          subtitle: `${e.username || "—"}${e.group_path ? ` · ${e.group_path}` : ""}`,
          icon: entryTypeMeta(e.entry_type).icon,
          kind: "entry",
          entryId: e.id,
          favorite: !!e.favorite,
        }))
        .filter((e) => matches(e.title, q) || matches(e.subtitle, q));
    if (ent.length) {
      sections.push({ section: "Entradas", items: ent.sort((a, b) => score(a, q) - score(b, q)) });
    }
    } catch {
      // Falha silenciosa: pesquisa global já trata erros.
    }
  }

  // Achata para seleção por índice, mantendo seções para renderização.
  flat = [];
  sections.forEach((s) => {
    flat.push({ __section: s.section });
    s.items.forEach((it) => flat.push({ ...it, section: s.section }));
  });

  if (!flat.length) {
    flat.push({ __empty: true });
  }

  selected = Math.max(0, Math.min(selected, flat.length - 1));
  render();
}

/* ---------- Renderização ---------- */

function escHtml(v) {
  return escapeHtml(v ?? "");
}

function itemHtml(it, active) {
  if (it.__section) {
    return `<div class="cp-section"><span class="cp-section-title">${escHtml(it.__section)}</span></div>`;
  }
  if (it.__empty) {
    return `<div class="cp-empty">Nenhum resultado para “${escHtml(input.value)}”.</div>`;
  }
  const fav = it.favorite ? `<span class="cp-fav">${icon("star", "sm")}</span>` : "";
  const act = it.kind === "entry" ? `<span class="cp-kbd hint">↵ abrir</span>` : "";
  const cls = `cp-item ${active ? "cp-active" : ""} cp-${it.kind}`;
  return `
    <button class="${cls}" data-cp-id="${escHtml(it.id)}" type="button">
      ${icon(it.icon, "sm")}
      <div class="cp-body">
        <div class="cp-title">${escHtml(it.title)} ${fav}</div>
        <div class="cp-sub">${escHtml(it.subtitle)}</div>
      </div>
      ${act}
    </button>`;
}

function render() {
  if (!root || !list) return;
  list.innerHTML = flat.map((it, i) => itemHtml(it, i === selected)).join("");
  // Garante item selecionado visível.
  const active = list.querySelector(".cp-active");
  if (active) {
    const rect = active.getBoundingClientRect();
    const listRect = list.getBoundingClientRect();
    if (rect.top < listRect.top || rect.bottom > listRect.bottom) {
      active.scrollIntoView({ block: "nearest" });
    }
  }
}

/* ---------- Ações ---------- */

async function runSelected() {
  const it = flat[selected];
  if (!it || it.__section || it.__empty) return;
  historyPush(it.id);
  try {
    switch (it.kind) {
      case "entry":
        await opts.onEntrySelect(it.entryId);
        close();
        break;
      case "nav":
        await opts.onAction(it.id);
        close();
        break;
      case "entry-new":
        await opts.onAction("entry.new");
        close();
        break;
      case "group-new":
        await opts.onAction("group.new");
        close();
        break;
      case "vault-lock":
        await opts.onAction("vault.lock");
        close();
        break;
      case "vault-save":
        await opts.onAction("vault.save");
        close();
        break;
      case "vault-lockall":
        await opts.onAction("vault.lockall");
        close();
        break;
      default:
        await opts.onAction(it.id);
        close();
    }
  } catch (err) {
    toastError(err, "Não foi possível executar o comando");
  }
}

/* ---------- Ciclo de vida ---------- */

function createUI() {
  if (root) return root;
  root = document.createElement("div");
  root.className = "cp-overlay";
  root.id = PANEL_ID;
  root.innerHTML = `
    <div class="cp-panel card" role="dialog" aria-modal="true" aria-label="Paleta de comandos">
      <div class="cp-head">
        ${icon("square-arrow", "sm")}
        <h2>Paleta de comandos</h2>
        <span class="cp-hint">Ctrl+K · ↑↓ navegar · Enter executar · Esc fechar</span>
      </div>
      <div class="cp-search">
        ${icon("search", "sm")}
        <input id="${INPUT_ID}" class="cp-input" type="search" placeholder="Digite um comando ou entrada…" autocomplete="off" autocorrect="off" autocapitalize="off" spellcheck="false">
      </div>
      <div id="${LIST_ID}" class="cp-list"></div>
    </div>`;
  input = root.querySelector(`#${INPUT_ID}`);
  list = root.querySelector(`#${LIST_ID}`);
  return root;
}

function bindEvents() {
  input.addEventListener("input", () => {
    selected = 0;
    void buildResults(input.value.trim());
  });
  input.addEventListener("keydown", (e) => {
    if (e.key === "Escape") { e.preventDefault(); close(); return; }
    if (e.key === "Enter") { e.preventDefault(); runSelected(); return; }
    if (e.key === "ArrowDown") { e.preventDefault(); selected = Math.min(selected + 1, flat.length - 1); render(); return; }
    if (e.key === "ArrowUp") { e.preventDefault(); selected = Math.max(0, selected - 1); render(); return; }
  });
  list.addEventListener("mousedown", (e) => {
    const btn = e.target.closest("[data-cp-id]");
    if (!btn) return;
    e.preventDefault();
    const idx = flat.findIndex((f, i) => {
      if (f.__section || f.__empty) return false;
      return f.id === btn.dataset.cpId;
    });
    if (idx >= 0) { selected = idx; runSelected(); }
  });
  // Clique fora fecha.
  root.addEventListener("mousedown", (e) => {
    if (e.target === root) close();
  });
}

export function init(o = {}) {
  opts = { ...opts, ...o };
  createUI();
  bindEvents();
}

export function toggle() {
  if (visible) { close(); return; }
  open();
}

export function open() {
  if (visible) return;
  if (!root) createUI();
  document.body.appendChild(root);
  visible = true;
  selected = 0;
  flat = [];
  render();
  input.value = "";
  void buildResults("");
  input.focus();
  document.addEventListener("keydown", onGlobalKey);
}

export function close() {
  if (!visible) return;
  visible = false;
  if (root && root.parentNode) root.parentNode.removeChild(root);
  document.removeEventListener("keydown", onGlobalKey);
}

export function isOpen() {
  return visible;
}

function onGlobalKey(e) {
  if (e.key === "Escape") { close(); return; }
}
