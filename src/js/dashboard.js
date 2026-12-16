/* Dashboard: vista de olhos no cofre.
   Estatísticas calculadas pelo backend a partir do cofre aberto e atalhos
   para as tarefas mais comuns. Preto, branco e cinza apenas — ícones locais,
   sem emojis, sem cor de acento. */

/* Assunto (pelo projeto, não inventado): KeyPassXD — gerenciador de senhas
   local, offline-first, KDBX, Tauri + Rust. Sem rede, sem nuvem, sem
   telemetria.
   Público: pessoas que guardam credenciais (sites, e-mails, servidores,
   chaves) e precisam encontrá-las e usá-las rápido, confiando que nada sai
   do dispositivo.
   Job único desta página: uma vista de olhos no cofre (quantas entradas,
   grupos, favoritas, fracas/repetidas/antigas) e abrir a entrada certa em
   poucos toques para copiar usuário/senha.

   Tokens (P&B estrito, derivados do design system existente):
     --void     #000000  fundo da aplicação
     --paper    #ffffff  texto primário / botão primário
     --charcoal #0a0a0a  painéis (sidebar, header) — preto levemente aceso
     --graphite #262626  bordas e hairlines
     --flint    #666666  rótulos e texto secundário
     --ash      #a0a0a0  texto mudo, placeholders, desativado
     --fog      #f5f5f5  hover e seleção sutil

   Tipografia:
     Display: Inter 800, tracking apertado — h1 e números de destaque, com
     contenção (não é corpo de texto).
     Body: Inter 400/550, 14px/1.6 — descrições e notas.
     Dados: JetBrains Mono, 12–13px — domínios, usuários, senhas, contagens,
     datas. Credenciais são dados de auditoria, não prosa; o mono trata com
     precisão e escaneabilidade.

   Assinatura (o risco, justificado): a linha de dados da entrada — cada
   entrada como uma única linha densa em JetBrains Mono, sem card
   arredondado, separada por hairline de 1px, domínio/usuário alinhados à
   direita. Risco: listas inteiramente em mono podem ler como "terminal fria"
   e perder leiturabilidade de prosa. Justificativa para um cofre de senhas:
   credenciais são dados de auditoria — precisão vence calor. Tudo ao redor
   fica quieto (sem gradiente, sem número grande com gradiente, sem cor).

   Crítica a defaults: sem fundo creme com serif e terracota; sem preto com
   acento verde ácido; sem marcadores 01/02/03 (o conteúdo não é sequência);
   sem "big number + rótulo pequeno + gradiente" como tese do hero (o valor
   grande aqui é o próprio dado, em uma grade de painel); sem card-soup
   (bordas finas, mais espaço, menos arredondamento).
*/

import { S, invoke, escapeHtml, formatDateTime } from "./api.js";
import { icon } from "./icons.js";
import { toastError } from "./ui.js";
import { openEntryEditor } from "./vault.js";

function navigate(page, entryId) {
  window.dispatchEvent(new CustomEvent("kpx:navigate", { detail: { page, entryId } }));
}

/* Fichas de dados do cofre. Aquelas com `nav` abrem os relatórios. */
const STATS = [
  { key: "total_entries", label: "Senhas", icon: "key-round", sub: "entradas no cofre" },
  { key: "total_groups", label: "Grupos", icon: "folder", sub: "incluindo subpastas" },
  { key: "favorites", label: "Favoritas", icon: "star", sub: "marcadas para acesso rápido" },
  { key: "weak", label: "Fracas", icon: "shield-alert", sub: "entropia baixa", nav: "reports" },
  { key: "reused", label: "Repetidas", icon: "copy", sub: "mesma senha em várias entradas", nav: "reports" },
  { key: "old", label: "Antigas", icon: "clock", sub: "sem alteração há mais de 1 ano", nav: "reports" },
];

export async function renderDashboard(container) {
  let stats = null;
  try {
    stats = await invoke("vault_stats");
  } catch (err) {
    toastError(err, "Não foi possível carregar o dashboard");
  }
  const vault = S.vault || {};
  const lastBackup = (S.settings?.backup_history || [])[0];
  const dirty = vault.dirty ? " · <strong>alterações não salvas</strong>" : "";

  container.innerHTML = `
    <div class="content-inner">
      <div class="dash-head">
        <div>
          <p class="dash-eyebrow">Cofre local · Offline</p>
          <h1 class="page-title">Dashboard</h1>
          <p class="page-sub">${escapeHtml(vault.name || "Cofre")} · ${escapeHtml(vault.format_version || "")}${dirty}</p>
        </div>
        <div class="spacer"></div>
        <button class="btn primary" id="dash-new-entry">${icon("plus", "sm")} Nova senha</button>
      </div>

      <div class="dash-stats">
        ${STATS.map((s) => `
          <div class="dash-stat"${s.nav ? ` data-nav="${s.nav}"` : ""}${s.nav ? ' title="Ver nos relatórios"' : ""}>
            <p class="dash-label">${icon(s.icon, "sm")} ${escapeHtml(s.label)}</p>
            <p class="dash-value">${stats?.[s.key] ?? "—"}</p>
            <p class="dash-sub">${escapeHtml(s.sub)}</p>
          </div>
        `).join("")}
      </div>

      <div class="grid-2" style="margin-top:16px">
        <div class="dash-card">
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
          </div>
        </div>

        <div class="dash-card">
          <h2 class="dash-section-title">${icon("activity", "sm")} Atividades recentes</h2>
          <div class="dash-list" id="dash-list">
            ${renderActivities(stats?.activities)}
          </div>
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
  container.querySelectorAll("[data-nav]").forEach((el) => el.addEventListener("click", () => navigate(el.dataset.nav)));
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
        ${icon("key-round", "sm")}
        <div style="flex:1;min-width:0">
          <p class="dash-line-title">${escapeHtml(a.title || "(sem título)")}</p>
          <p class="dash-line-meta">${escapeHtml(a.username || "—")} · ${formatDateTime(a.modified)}</p>
        </div>
        ${icon("chevron-right", "sm")}
      </button>`
    )
    .join("");
}
