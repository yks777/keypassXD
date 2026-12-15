/* Dashboard: estatísticas reais calculadas pelo backend a partir do cofre. */

import { S, invoke, escapeHtml, formatDateTime } from "./api.js";
import { icon } from "./icons.js";
import { toastError } from "./ui.js";
import { openEntryEditor } from "./vault.js";

function navigate(page, entryId) {
  window.dispatchEvent(new CustomEvent("kpx:navigate", { detail: { page, entryId } }));
}

export async function renderDashboard(container) {
  let stats = null;
  try {
    stats = await invoke("vault_stats");
  } catch (err) {
    toastError(err, "Não foi possível carregar o dashboard");
  }
  const vault = S.vault || {};
  const lastBackup = (S.settings?.backup_history || [])[0];
  const cards = [
    { label: "Senhas", icon: "key-round", value: stats?.total_entries ?? "—", sub: "entradas no cofre" },
    { label: "Grupos", icon: "folder", value: stats?.total_groups ?? "—", sub: "incluindo subpastas" },
    { label: "Favoritas", icon: "star", value: stats?.favorites ?? "—", sub: "marcadas para acesso rápido" },
    { label: "Fracas", icon: "shield-alert", value: stats?.weak ?? "—", sub: "entropia baixa", action: "reports" },
    { label: "Repetidas", icon: "copy", value: stats?.reused ?? "—", sub: "mesma senha em várias entradas", action: "reports" },
    { label: "Antigas", icon: "clock", value: stats?.old ?? "—", sub: "sem alteração há mais de 1 ano", action: "reports" },
  ];

  container.innerHTML = `
    <div class="content-inner">
      <div class="page-head">
        <div>
          <h1 class="page-title">Dashboard</h1>
          <p class="page-sub">${escapeHtml(vault.name || "Cofre")} · ${escapeHtml(vault.format_version || "")}${vault.dirty ? " · <strong>alterações não salvas</strong>" : ""}</p>
        </div>
        <div class="spacer"></div>
        <button class="btn primary" id="dash-new-entry">${icon("plus", "sm")} Nova senha</button>
      </div>

      <div class="grid-3">
        ${cards
          .map(
            (c) => `
          <div class="card stat-card ${c.action ? "hoverable" : ""}" ${c.action ? `data-nav="${c.action}" style="cursor:pointer" title="Ver nos relatórios"` : ""}>
            <div class="stat-label">${icon(c.icon, "sm")} ${escapeHtml(c.label)}</div>
            <div class="stat-value">${c.value}</div>
            <div class="stat-sub">${escapeHtml(c.sub)}</div>
          </div>`
          )
          .join("")}
      </div>

      <div class="grid-2" style="margin-top:16px">
        <div class="card">
          <h2 class="section-title" style="margin-top:0">${icon("sparkles", "sm")} Ações rápidas</h2>
          <div class="row wrap">
            <button class="btn" id="qa-new-entry">${icon("key-round", "sm")} Nova senha</button>
            <button class="btn" id="qa-new-group">${icon("folder-plus", "sm")} Novo grupo</button>
            <button class="btn" id="qa-generator">${icon("dices", "sm")} Gerar senha</button>
            <button class="btn" id="qa-backup">${icon("hard-drive-download", "sm")} Criar backup</button>
            <button class="btn" id="qa-import">${icon("upload", "sm")} Importar banco</button>
          </div>
          <hr class="divider">
          <div class="row wrap" style="color:var(--text-2);font-size:13px">
            <span>${icon("save", "sm")} Último salvamento: <strong style="color:var(--text)">${formatDateTime(stats?.last_saved || vault.last_saved)}</strong></span>
          </div>
          <div class="row wrap" style="color:var(--text-2);font-size:13px;margin-top:8px">
            <span>${icon("archive", "sm")} Último backup: <strong style="color:var(--text)">${lastBackup ? `${formatDateTime(lastBackup.created_at)} (${escapeHtml(lastBackup.kind)})` : "nenhum backup registrado"}</strong></span>
          </div>
        </div>
        <div class="card">
          <h2 class="section-title" style="margin-top:0">${icon("activity", "sm")} Atividades recentes</h2>
          ${
            stats?.activities?.length
              ? stats.activities
                  .map(
                    (a) => `
              <button class="search-result-item" data-open-entry="${a.entry_id}" style="border:1px solid transparent">
                ${icon("key-round", "sm")}
                <span style="flex:1;min-width:0">
                  <span class="sr-title" style="display:block">${escapeHtml(a.title || "(sem título)")}</span>
                  <span class="sr-sub">${escapeHtml(a.username || "—")} · ${formatDateTime(a.modified)}</span>
                </span>
                ${icon("chevron-right", "sm")}
              </button>`
                  )
                  .join("")
              : `<p class="muted small">Sem atividades recentes registradas neste cofre.</p>`
          }
        </div>
      </div>

      <div class="card" style="margin-top:16px">
        <div class="row">
          ${icon("shield-check")}
          <div>
            <strong>100% local e offline</strong>
            <p class="small muted">O KeyPassXD não acessa a rede, não usa contas e não envia telemetria. Todos os cálculos deste painel foram feitos no seu dispositivo, a partir do cofre aberto.</p>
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
  container.querySelectorAll("[data-nav]").forEach((el) => el.addEventListener("click", () => navigate(el.dataset.nav)));
  container.querySelectorAll("[data-open-entry]").forEach((el) =>
    el.addEventListener("click", () => navigate("vault", el.dataset.openEntry))
  );
}
