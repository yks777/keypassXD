/* Relatórios de saúde das senhas — análise 100% local no backend. */

import { invoke, escapeHtml } from "./api.js";
import { icon } from "./icons.js";
import { toastError } from "./ui.js";

const SECTIONS = [
  { key: "weak", title: "Senhas fracas", desc: "Entropia estimada baixa (pontuação 0–1 na avaliação local).", icon: "shield-alert" },
  { key: "reused", title: "Senhas repetidas ou semelhantes", desc: "Mesma senha em várias entradas, ou variações do mesmo núcleo (ex.: trocar só o ano).", icon: "copy" },
  { key: "old", title: "Senhas antigas", desc: "Sem alteração há mais de um ano.", icon: "clock" },
  { key: "expired", title: "Entradas expiradas", desc: "Data de expiração já ultrapassada.", icon: "calendar" },
  { key: "no_password", title: "Sem senha", desc: "Entradas sem campo de senha preenchido.", icon: "key" },
  { key: "no_user", title: "Sem usuário", desc: "Entradas sem nome de usuário.", icon: "user" },
  { key: "no_url", title: "Sem URL", desc: "Entradas sem endereço associado.", icon: "globe" },
];

export async function renderReports(container) {
  container.innerHTML = `
    <div class="content-inner">
      <div class="page-head">
        <div>
          <h1 class="page-title">Relatórios</h1>
          <p class="page-sub">Análise local de saúde das senhas. Nenhum hash é enviado a terceiros e nenhuma lista externa de vazamentos é consultada — uma senha fraca <strong>não</strong> significa que ela vazou.</p>
        </div>
        <div class="spacer"></div>
        <button class="btn" id="reports-refresh">${icon("refresh-cw", "sm")} Recalcular</button>
      </div>
      <div id="reports-body"><div class="muted">${icon("loader-circle", "sm")} Analisando o cofre…</div></div>
    </div>`;

  const body = container.querySelector("#reports-body");
  const load = async () => {
    let data;
    try {
      data = await invoke("reports_get");
    } catch (err) {
      toastError(err, "Não foi possível gerar os relatórios");
      body.innerHTML = `<div class="alert">${icon("circle-alert")}<div><strong>Falha na análise</strong><p>Tente novamente após desbloquear o cofre.</p></div></div>`;
      return;
    }
    const total = SECTIONS.reduce((n, s) => n + (data[s.key]?.length || 0), 0);
    body.innerHTML = `
      <div class="rep-summary" aria-label="Resumo da auditoria">
        <div class="rep-cell rep-cell--hero card card--compact"><span class="rpc-k">Ocorrências</span><span class="rpc-v">${total}</span><span class="small dim">em ${SECTIONS.length} verificações locais</span></div>
        ${SECTIONS.map((s) => `<div class="rep-cell card card--compact"><span class="rpc-k">${escapeHtml(s.title)}</span><span class="rpc-v">${data[s.key]?.length || 0}</span></div>`).join("")}
      </div>
      <p class="small muted" style="margin-bottom:16px">${total === 0 ? "Nenhum problema encontrado." : "Clique em uma entrada para abri-la no cofre."} As listas abaixo refletem exatamente o estado atual do banco.</p>
      <div class="rep-stack">${SECTIONS.map((s) => sectionHtml(s, data[s.key] || [])).join("")}</div>`;
    body.querySelectorAll("[data-open-entry]").forEach((el) =>
      el.addEventListener("click", () => {
        window.dispatchEvent(new CustomEvent("kpx:navigate", { detail: { page: "vault", entryId: el.dataset.openEntry } }));
      })
    );
  };
  container.querySelector("#reports-refresh")?.addEventListener("click", load);
  await load();
}

function sectionHtml(section, items) {
  return `
    <section class="rep-panel card">
      <div class="rep-panel-head">
        <h2>${icon(section.icon, "sm")} ${escapeHtml(section.title)}</h2>
        <span class="badge">${items.length}</span>
      </div>
      <p class="small muted rep-panel-desc">${escapeHtml(section.desc)}</p>
      <div class="rep-list">
        ${
          items.length
            ? items
                .map(
                  (it) => `
            <button class="report-row card card--compact" data-open-entry="${it.entry_id}" style="width:100%;text-align:left;cursor:pointer;color:var(--text)">
              ${icon("key-round")}
              <span class="r-main"><span class="r-title">${escapeHtml(it.title || "(sem título)")}</span><br><span class="r-sub">${escapeHtml(it.username || "—")}${it.group_path ? ` · ${escapeHtml(it.group_path)}` : ""}</span></span>
              ${icon("chevron-right", "sm")}
            </button>`
                )
                .join("")
            : `<p class="small dim" style="padding:8px 10px">Nenhuma ocorrência.</p>`
        }
      </div>
    </section>`;
}
