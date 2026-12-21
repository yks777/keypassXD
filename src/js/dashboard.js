/* Dashboard: vista de olhos no cofre. Estatísticas calculadas pelo backend
   (vault_stats) — nenhum número é inventado no frontend. */

import { S, invoke, escapeHtml, formatDateTime, entryTypeMeta } from "./api.js";
import { icon } from "./icons.js";
import { toastError } from "./ui.js";
import { openEntryEditor } from "./vault.js";

function navigate(page, entryId) {
  window.dispatchEvent(new CustomEvent("kpx:navigate", { detail: { page, entryId } }));
}

/* Campos reais de Stats (dto.rs): total_entries, total_groups, favorites,
   weak, reused, old, expired, no_password. */
const STATS = [
  { key: "total_entries", label: "Senhas", icon: "key-round", sub: "entradas no cofre" },
  { key: "total_groups", label: "Grupos", icon: "folder", sub: "incluindo subpastas" },
  { key: "favorites", label: "Favoritas", icon: "star", sub: "marcadas para acesso rápido" },
  { key: "weak", label: "Fracas", icon: "shield-alert", sub: "entropia baixa", nav: "reports" },
  { key: "reused", label: "Repetidas", icon: "copy", sub: "mesma senha em várias entradas", nav: "reports" },
  { key: "old", label: "Antigas", icon: "clock", sub: "sem alteração há mais de 1 ano", nav: "reports" },
  { key: "expired", label: "Expiradas", icon: "calendar", sub: "data de expiração vencida", nav: "reports" },
  { key: "no_password", label: "Sem senha", icon: "key", sub: "entradas sem campo de senha", nav: "reports" },
];

const SEC_BARS = [
  { key: "weak", label: "Fracas" },
  { key: "reused", label: "Repetidas" },
  { key: "old", label: "Antigas" },
  { key: "expired", label: "Expiradas" },
  { key: "no_password", label: "Sem senha" },
];

function securityBarsHtml(stats) {
  const total = Number(stats?.total_entries || 0);
  if (!total) return `<p class="sec-empty">Nenhuma entrada para analisar.</p>`;
  const rows = SEC_BARS.map((s) => {
    const n = Number(stats?.[s.key] || 0);
    const pct = Math.min(100, Math.round((n / total) * 100));
    return `<div class="sec-row"><span>${escapeHtml(s.label)}</span><span class="sec-bar" data-zero="${pct === 0 ? "1" : "0"}"><div style="width:${pct}%"></div></span><span class="sec-num">${n} · ${pct}%</span></div>`;
  }).join("");
  const issues = SEC_BARS.reduce((sum, s) => sum + Number(stats?.[s.key] || 0), 0);
  const note = issues === 0
    ? `<p class="sec-empty">Nenhum indicador de risco nas categorias monitoradas.</p>`
    : `<p class="sec-empty">${issues} ocorrência(s) no total. Abra os Relatórios para ver as entradas afetadas.</p>`;
  return rows + note;
}

const PRIMARY_KEYS = new Set(["total_entries", "total_groups", "favorites"]);

export async function renderDashboard(container) {
  let stats = null;
  try {
    stats = await invoke("vault_stats");
  } catch (err) {
    toastError(err, "Não foi possível carregar o dashboard");
  }
  const vault = S.vault || {};
  const lastBackup = (S.settings?.backup_history || [])[0];
  const dirty = vault.dirty ? " · alterações não salvas" : "";
  const vaultMeta = [
    ["Formato", vault.format_version || "—"],
    ["KDF", vault.kdf_label || "—"],
    ["Cifra", vault.cipher_label || "—"],
    ["Compressão", vault.compression_label || "—"],
  ].filter(([, v]) => v && v !== "—");

  container.innerHTML = `
    <div class="content-inner">
      <div class="dash-head">
        <div>
          <p class="welcome-eyebrow" style="margin-bottom:6px">Cofre local · Offline</p>
          <h1 class="page-title">Dashboard</h1>
          <p class="page-sub">Visão geral da segurança e organização do seu cofre — <span class="mono">${escapeHtml(vault.name || "Cofre")}</span>${escapeHtml(dirty)}</p>
        </div>
        <div class="spacer"></div>
        <button class="btn primary" id="dash-new-entry">${icon("plus", "sm")} Nova senha</button>
      </div>

      <div class="dash-stats" role="group" aria-label="Indicadores do cofre">
        ${STATS.map((s) => {
          const isPrimary = PRIMARY_KEYS.has(s.key);
          const cls = isPrimary ? "dash-stat--primary" : "dash-stat--secondary";
          return `
            <div class="dash-stat ${cls} card"${s.nav ? ` data-nav="${s.nav}" tabindex="0" role="button" title="Ver nos relatórios"` : ""}>
              <p class="dash-label">${icon(s.icon, "sm")} ${escapeHtml(s.label)}</p>
              <p class="dash-value">${stats?.[s.key] ?? "—"}</p>
              <p class="dash-sub">${escapeHtml(s.sub)}</p>
            </div>
          `;
        }).join("")}
      </div>

      <div class="pair-grid">
        <div class="dash-card card">
          <h2 class="dash-section-title">${icon("shield-alert", "sm")} Indicadores de segurança</h2>
          <div>${securityBarsHtml(stats)}</div>
          <hr class="dash-divider">
          <div class="dash-actions">
            <button class="btn sm" id="qa-reports">${icon("heart-pulse", "sm")} Abrir relatórios</button>
          </div>
        </div>

        <div class="dash-card card">
          <h2 class="dash-section-title">${icon("sparkles", "sm")} Ações rápidas</h2>
          <div class="dash-actions">
            <button class="btn" id="qa-new-entry">${icon("key-round", "sm")} Nova senha</button>
            <button class="btn" id="qa-new-group">${icon("folder-plus", "sm")} Novo grupo</button>
            <button class="btn" id="qa-generator">${icon("dices", "sm")} Gerar senha</button>
            <button class="btn" id="qa-backup">${icon("hard-drive-download", "sm")} Criar backup</button>
            <button class="btn" id="qa-import">${icon("upload", "sm")} Importar banco</button>
          </div>
          <hr class="dash-divider">
          <div class="dash-meta">
            <div class="dash-meta-row">${icon("save", "sm")} Último salvamento: <strong class="dash-meta-value">${formatDateTime(stats?.last_saved || vault.last_saved)}</strong></div>
            <div class="dash-meta-row">${icon("archive", "sm")} Último backup: <strong class="dash-meta-value">${lastBackup ? `${formatDateTime(lastBackup.created_at)} (${escapeHtml(lastBackup.kind)})` : "nenhum backup registrado"}</strong></div>
            ${vaultMeta.map(([k, v]) => `<div class="dash-meta-row">${icon("database", "sm")} ${escapeHtml(k)}: <strong class="dash-meta-value mono">${escapeHtml(v)}</strong></div>`).join("")}
          </div>
        </div>
      </div>

      <div class="dash-card card" style="margin-top:1px">
        <h2 class="dash-section-title">${icon("activity", "sm")} Entradas recentes</h2>
        <div class="dash-list" id="dash-list">
          ${renderActivities(stats?.activities)}
        </div>
      </div>

      <div class="dash-trust" style="margin-top:20px">
        <div class="row dash-trust-row">
          ${icon("shield-check")}
          <div>
            <strong>100% local e offline</strong>
            <p class="small muted">O KeyPassXD não acessa a rede, não usa contas e não envia telemetria. Cada número desta página foi calculado no seu dispositivo, a partir do cofre aberto.</p>
          </div>
        </div>
      </div>
    </div>`;

  container.querySelector("#dash-new-entry")?.addEventListener("click", () => openEntryEditor(null));
  container.querySelector("#qa-new-entry")?.addEventListener("click", () => openEntryEditor(null));
  container.querySelector("#qa-new-group")?.addEventListener("click", () => {
    navigate("vault");
    setTimeout(() => document.getElementById("btn-new-group")?.click(), 120);
  });
  container.querySelector("#qa-generator")?.addEventListener("click", () => navigate("generator"));
  container.querySelector("#qa-backup")?.addEventListener("click", () => navigate("backup"));
  container.querySelector("#qa-import")?.addEventListener("click", () => navigate("backup"));
  container.querySelector("#qa-reports")?.addEventListener("click", () => navigate("reports"));
  container.querySelectorAll("[data-nav]").forEach((el) => {
    el.addEventListener("click", () => navigate(el.dataset.nav));
    el.addEventListener("keydown", (e) => { if (e.key === "Enter" || e.key === " ") { e.preventDefault(); navigate(el.dataset.nav); } });
  });
  container.querySelectorAll("[data-open-entry]").forEach((el) =>
    el.addEventListener("click", () => navigate("vault", el.dataset.openEntry))
  );
}

function renderActivities(activities) {
  if (!activities?.length) {
    return `<p class="empty">Sem atividades recentes registradas neste cofre.</p>`;
  }
  return activities
    .map(
      (a) => `
      <button class="dash-line" data-open-entry="${a.entry_id}" type="button">
        ${icon(entryTypeMeta(a.entry_type).icon, "sm")}
        <div style="flex:1;min-width:0">
          <p class="dash-line-title">${escapeHtml(a.title || "(sem título)")}</p>
          <p class="dash-line-meta">${escapeHtml(a.username || "—")}${a.group_path ? ` · ${escapeHtml(a.group_path)}` : ""} · ${formatDateTime(a.modified)}</p>
        </div>
        ${icon("chevron-right", "sm")}
      </button>`
    )
    .join("");
}
