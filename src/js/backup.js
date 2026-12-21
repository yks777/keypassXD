/* Backup, restauração e importação/exportação. */

import {
  S,
  invoke,
  escapeHtml,
  formatDateTime,
  pickOpenFile,
  pickSaveFile,
} from "./api.js";
import { icon } from "./icons.js";
import { toast, toastError, openModal, confirmDialog, errorBoxHtml, showFormError, setButtonLoading, bytesLabel } from "./ui.js";

function stamp() {
  const d = new Date();
  const p = (n) => String(n).padStart(2, "0");
  return `${d.getFullYear()}${p(d.getMonth() + 1)}${p(d.getDate())}-${p(d.getHours())}${p(d.getMinutes())}${p(d.getSeconds())}`;
}

export async function renderBackup(container) {
  const vaultName = (S.vault?.name || "cofre").replace(/[^\w\- ]+/g, "").trim().replace(/\s+/g, "-") || "cofre";
  container.innerHTML = `
    <div class="content-inner">
      <div class="page-head">
        <div>
          <h1 class="page-title">Backup</h1>
          <p class="page-sub">Cópias locais do cofre. Backups em KDBX permanecem criptografados com a mesma chave; nenhum upload para nuvem é feito.</p>
        </div>
      </div>

      <div class="backup-zone">
        <div class="backup-action card">
          <span class="b-icon">${icon("hard-drive-download")}</span>
          <div>
            <h3>Criar backup (KDBX criptografado) <span class="fmt-tag">KDBX</span></h3>
            <p>Copia o arquivo atual do cofre para o destino escolhido, com o nome atual da sessão no histórico.</p>
          </div>
          <div class="b-btns"><button class="btn primary" id="bk-create">${icon("save", "sm")} Criar backup</button></div>
        </div>

        <div class="backup-action card">
          <span class="b-icon">${icon("file-down")}</span>
          <div>
            <h3>Exportar banco completo (KDBX) <span class="fmt-tag">KDBX</span></h3>
            <p>Gera um novo arquivo KDBX compatível com o KeePassXC, criptografado com a sua chave atual.</p>
          </div>
          <div class="b-btns"><button class="btn" id="bk-export-kdbx">${icon("download", "sm")} Exportar KDBX</button></div>
        </div>

        <div class="backup-action card">
          <span class="b-icon">${icon("file-text")}</span>
          <div>
            <h3>Exportar CSV / XML (texto puro) <span class="fmt-tag">CSV</span> <span class="fmt-tag">XML</span></h3>
            <p><strong style="color:var(--text)">Atenção:</strong> esses formatos gravam senhas — e, no XML, também frases de recuperação de carteiras crypto — sem criptografia. Exigem confirmação explícita.</p>
          </div>
          <div class="b-btns">
            <button class="btn" id="bk-export-csv">${icon("download", "sm")} CSV</button>
            <button class="btn" id="bk-export-xml">${icon("download", "sm")} XML</button>
          </div>
        </div>

        <div class="backup-action card">
          <span class="b-icon">${icon("upload")}</span>
          <div>
            <h3>Importar <span class="fmt-tag">KDBX</span> <span class="fmt-tag">CSV</span> <span class="fmt-tag">XML</span></h3>
            <p>Importa entradas de outro banco KDBX (KeePassXC), de CSV ou de XML do KeePass. Grupos são criados conforme a estrutura de origem.</p>
          </div>
          <div class="b-btns">
            <button class="btn" id="bk-import-kdbx">${icon("database", "sm")} KDBX</button>
            <button class="btn" id="bk-import-csv">${icon("file-text", "sm")} CSV</button>
            <button class="btn" id="bk-import-xml">${icon("file-text", "sm")} XML</button>
          </div>
        </div>
      </div>

      <h2 class="section-title">${icon("history", "sm")} Histórico de backups</h2>
      <div id="bk-history"><p class="muted small">${icon("loader-circle", "sm")} Carregando…</p></div>

      <div class="card" style="margin-top:20px">
        <div class="row">${icon("archive")}<div>
          <strong>Backup automático</strong>
          <p class="small muted">${S.settings?.backup_auto_enabled ? `Ativado a cada ${S.settings.backup_auto_freq_hours}h em <span class="mono">${escapeHtml(S.settings.backup_dir || "—")}</span> (máx. ${S.settings.backup_auto_max} cópias).` : "Desativado. Configure na aba Backup das Configurações."}</p>
        </div>
        <div style="margin-left:auto"><button class="btn sm" id="bk-goto-settings">${icon("settings-2", "sm")} Configurar</button></div></div>
      </div>
    </div>`;

  const refreshAfter = async () => {
    S.tree = await invoke("entries_tree");
    S.vault = await invoke("vault_info");
    window.dispatchEvent(new CustomEvent("kpx:vault-changed"));
    await loadHistory(container);
  };

  container.querySelector("#bk-create").addEventListener("click", async (e) => {
    const dest = await pickSaveFile("Criar backup do cofre", `${vaultName}-backup-${stamp()}.kdbx`, [{ name: "KeePass (KDBX)", extensions: ["kdbx"] }]);
    if (!dest) return;
    const btn = e.currentTarget;
    setButtonLoading(btn, true, "Criando backup…");
    try {
      const rec = await invoke("backup_create", { destPath: dest });
      toast("ok", "Backup criado", `${formatDateTime(rec.created_at)} · ${bytesLabel(rec.size)}`);
      await loadHistory(container);
    } catch (err) {
      toastError(err, "Não foi possível criar o backup");
    } finally {
      setButtonLoading(btn, false);
    }
  });

  container.querySelector("#bk-export-kdbx").addEventListener("click", async () => {
    const dest = await pickSaveFile("Exportar banco KDBX", `${vaultName}.kdbx`, [{ name: "KeePass (KDBX)", extensions: ["kdbx"] }]);
    if (!dest) return;
    try {
      await invoke("export_kdbx", { destPath: dest });
      toast("ok", "Banco exportado em KDBX");
    } catch (err) {
      toastError(err, "Falha na exportação");
    }
  });

  const exportPlain = async (kind) => {
    const ok = await confirmDialog({
      title: `Exportar ${kind.toUpperCase()} em texto puro`,
      message: `O arquivo ${kind.toUpperCase()} conterá <strong>senhas visíveis, sem criptografia</strong>${kind === "xml" ? " — incluindo <strong>frases de recuperação de carteiras crypto</strong>" : ""}. Qualquer pessoa com acesso ao arquivo poderá lê-las. Exportar mesmo assim?`,
      confirmLabel: `Exportar ${kind.toUpperCase()}`,
      danger: true,
      iconName: "triangle-alert",
      requireCheck: "Entendo que este arquivo conterá senhas e frases de recuperação em texto puro.",
    });
    if (!ok) return;
    const filters = kind === "csv" ? [{ name: "CSV", extensions: ["csv"] }] : [{ name: "XML", extensions: ["xml"] }];
    const dest = await pickSaveFile(`Exportar ${kind.toUpperCase()}`, `${vaultName}-export.${kind}`, filters);
    if (!dest) return;
    try {
      const count = await invoke(kind === "csv" ? "export_csv" : "export_xml", { destPath: dest });
      toast("ok", `${kind.toUpperCase()} exportado`, `${count} entrada(s) exportada(s). Trate o arquivo como segredo.`);
    } catch (err) {
      toastError(err, "Falha na exportação");
    }
  };
  container.querySelector("#bk-export-csv").addEventListener("click", () => exportPlain("csv"));
  container.querySelector("#bk-export-xml").addEventListener("click", () => exportPlain("xml"));

  container.querySelector("#bk-import-csv").addEventListener("click", async () => {
    const path = await pickOpenFile("Importar CSV", [{ name: "CSV", extensions: ["csv"] }]);
    if (!path) return;
    try {
      const r = await invoke("import_csv", { path });
      toast("ok", "Importação concluída", `${r.entries} entrada(s) importada(s), ${r.groups} grupo(s) criado(s), ${r.skipped} linha(s) ignorada(s).`);
      await refreshAfter();
    } catch (err) {
      toastError(err, "Falha ao importar CSV");
    }
  });

  container.querySelector("#bk-import-xml").addEventListener("click", async () => {
    const path = await pickOpenFile("Importar XML do KeePass", [{ name: "XML", extensions: ["xml"] }]);
    if (!path) return;
    try {
      const r = await invoke("import_xml", { path });
      toast("ok", "Importação concluída", `${r.entries} entrada(s) importada(s).`);
      await refreshAfter();
    } catch (err) {
      toastError(err, "Falha ao importar XML");
    }
  });

  container.querySelector("#bk-import-kdbx").addEventListener("click", async () => {
    const path = await pickOpenFile("Importar banco KDBX", [{ name: "KeePass (KDBX)", extensions: ["kdbx", "kdbx3", "kdbx4"] }]);
    if (!path) return;
    openModal({
      title: "Importar banco KDBX",
      bodyHTML: `
        ${errorBoxHtml()}
        <p class="small muted" style="margin-bottom:14px">As credenciais abaixo são do <strong style="color:var(--text)">banco de origem</strong>. As entradas serão incorporadas ao cofre atual, preservando grupos, campos e anexos.</p>
        <div class="field"><label>Senha mestra do banco de origem</label><input class="input" type="password" id="imp-password" autocomplete="off" placeholder="Senha do outro cofre"></div>
        <div class="field"><label>Arquivo-chave (opcional)</label>
          <div class="input-group"><input class="input mono" id="imp-keyfile" placeholder="Nenhum arquivo-chave"><button type="button" class="btn" id="imp-keyfile-pick">${icon("file-key-2", "sm")} Escolher</button></div>
        </div>`,
      actions: [
        { id: "cancel", label: "Cancelar", kind: "ghost" },
        {
          id: "ok",
          label: "Importar",
          kind: "primary",
          icon: "upload",
          onClick: async (overlay, close) => {
            try {
              const r = await invoke("import_kdbx", {
                path,
                password: overlay.querySelector("#imp-password").value,
                keyfilePath: overlay.querySelector("#imp-keyfile").value || null,
              });
              close("done");
              toast("ok", "Importação concluída", `${r.entries} entrada(s) importada(s) do banco de origem.`);
              await refreshAfter();
            } catch (err) {
              showFormError(overlay, typeof err === "string" ? err : "Não foi possível importar o banco.");
              return true;
            }
          },
        },
      ],
      onOpen: (overlay) => {
        overlay.querySelector("#imp-keyfile-pick").addEventListener("click", async () => {
          const p = await pickOpenFile("Arquivo-chave", []);
          if (p) overlay.querySelector("#imp-keyfile").value = p;
        });
      },
    });
  });

  container.querySelector("#bk-goto-settings")?.addEventListener("click", () => {
    window.dispatchEvent(new CustomEvent("kpx:navigate", { detail: { page: "settings", tab: "backup" } }));
  });

  await loadHistory(container);
}

async function loadHistory(container) {
  const host = container.querySelector("#bk-history");
  if (!host) return;
  let records = [];
  try {
    records = await invoke("backup_history_list");
  } catch {
    records = [];
  }
  if (!records.length) {
    host.innerHTML = `<div class="card"><p class="muted small">Nenhum backup registrado ainda. Backups criados ou automáticos aparecerão aqui.</p></div>`;
    return;
  }
  host.innerHTML = records
    .map(
      (r, i) => `
    <div class="attach-row card card--compact">
      ${icon("archive")}
      <span class="a-main"><span class="a-name mono" style="font-size:12.5px">${escapeHtml(r.path)}</span><br><span class="a-sub">${formatDateTime(r.created_at)} · ${bytesLabel(r.size)} · ${escapeHtml(r.kind)}</span></span>
      <button class="btn sm" data-restore="${i}">${icon("folder-restore", "sm")} Restaurar</button>
    </div>`
    )
    .join("");
  host.querySelectorAll("[data-restore]").forEach((btn) =>
    btn.addEventListener("click", async () => {
      const rec = records[Number(btn.dataset.restore)];
      let probe = null;
      try {
        probe = await invoke("vault_probe_file", { path: rec.path });
      } catch {}
      if (!probe?.valid) {
        toast("err", "Backup inválido", "O arquivo não parece ser um banco KDBX válido.");
        return;
      }
      const ok = await confirmDialog({
        title: "Restaurar backup",
        message: `Restaurar <span class="mono">${escapeHtml(rec.path)}</span> (${escapeHtml(probe.format_version)}) sobre o cofre atual?<br><br>Uma cópia preventiva do banco atual será guardada ao lado dele (<span class="mono">*.pre-restore.kdbx.bak</span>). O cofre será reaberto com a chave atual.`,
        confirmLabel: "Restaurar mesmo assim",
        danger: true,
        iconName: "folder-restore",
      });
      if (!ok) return;
      try {
        await invoke("restore_backup", { srcPath: rec.path });
        S.tree = await invoke("entries_tree");
        S.vault = await invoke("vault_info");
        S.detail = null;
        S.selectedEntryId = null;
        window.dispatchEvent(new CustomEvent("kpx:vault-changed"));
        toast("ok", "Backup restaurado");
        await loadHistory(container);
      } catch (err) {
        toastError(err, "Falha na restauração");
      }
    })
  );
}
