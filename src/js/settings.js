/* Configurações: aparência, segurança, banco de dados, credenciais. */

import { S, saveSettings, pickOpenFile, pickOpenDirectory, invoke, escapeHtml } from "./api.js";
import { icon } from "./icons.js";
import { toast, toastError, openModal, errorBoxHtml, showFormError, setButtonLoading } from "./ui.js";

export async function renderSettings(container) {
  const s = S.settings || {};
  container.innerHTML = `
    <div class="content-inner">
      <div class="page-head">
        <div>
          <h1 class="page-title">Configurações</h1>
          <p class="page-sub">Preferências salvas localmente. Nenhuma configuração contém senhas ou segredos.</p>
        </div>
        <div class="spacer"></div>
        <button class="btn primary" id="set-save">${icon("save", "sm")} Salvar configurações</button>
      </div>

      <h2 class="section-title">${icon("monitor", "sm")} Aparência</h2>
      <div class="card">
        <div class="grid-2">
          <div class="field"><label>Escala da interface</label>
            <select class="input" id="set-ui-scale">
              ${["90", "100", "110", "120"].map((v) => `<option value="${v}" ${String(s.ui_scale) === v ? "selected" : ""}>${v}%</option>`).join("")}
            </select>
          </div>
          <div class="field"><label>Idioma</label>
            <select class="input" id="set-language" disabled><option>Português (Brasil)</option></select>
            <p class="hint">Outros idiomas estão no plano.</p>
          </div>
        </div>
        ${switchRow("set-sidebar", "Iniciar com a barra lateral recolhida", "Sua escolha é lembrada entre sessões.", s.sidebar_collapsed)}
      </div>

      <h2 class="section-title">${icon("shield", "sm")} Segurança</h2>
      <div class="card">
        <div class="grid-2">
          <div class="field"><label>Bloqueio automático por inatividade</label>
            <select class="input" id="set-autolock">
              ${[[0, "Nunca"], [1, "1 minuto"], [5, "5 minutos"], [15, "15 minutos"], [30, "30 minutos"], [60, "1 hora"]].map(([v, l]) => `<option value="${v}" ${Number(s.auto_lock_minutes) === v ? "selected" : ""}>${l}</option>`).join("")}
            </select>
          </div>
          <div class="field"><label>Limpar a área de transferência após copiar</label>
            <select class="input" id="set-clipboard-clear">
              ${[[0, "Nunca"], [10, "10 segundos"], [30, "30 segundos"], [60, "1 minuto"], [120, "2 minutos"]].map(([v, l]) => `<option value="${v}" ${Number(s.clipboard_clear_seconds) === v ? "selected" : ""}>${l}</option>`).join("")}
            </select>
          </div>
        </div>
        ${switchRow("set-lock-min", "Bloquear ao minimizar", "Bloqueia o cofre quando a janela é minimizada.", s.lock_on_minimize)}
        ${switchRow("set-lock-focus", "Bloquear ao perder o foco", "Bloqueia quando outra janela recebe o foco.", s.lock_on_focus_lost)}
        ${switchRow("set-hide-pw", "Ocultar senhas por padrão", "Senhas começam ocultas e só são reveladas sob demanda.", s.hide_passwords_default)}
      </div>

      <h2 class="section-title">${icon("database", "sm")} Banco de dados</h2>
      <div class="card">
        ${switchRow("set-autosave", "Salvamento automático", "Grava o cofre (atomicamente) após cada alteração. Desligado, use Ctrl+S.", s.autosave)}
        ${switchRow("set-backup-before", "Cópia .bak antes de salvar", "Guarda uma cópia de segurança ao lado do cofre antes de sobrescrevê-lo.", s.backup_before_save)}
        <hr class="hr-soft">
        ${switchRow("set-backup-auto", "Backup automático", "Cria cópias KDBX ao abrir/salvar, na frequência abaixo.", s.backup_auto_enabled)}
        <div class="grid-2" style="margin-top:8px">
          <div class="field"><label>Frequência (horas)</label><input class="input" type="number" id="set-backup-freq" min="1" max="720" value="${Number(s.backup_auto_freq_hours || 24)}"></div>
          <div class="field"><label>Máximo de cópias mantidas</label><input class="input" type="number" id="set-backup-max" min="1" max="100" value="${Number(s.backup_auto_max || 5)}"></div>
        </div>
        <div class="field"><label>Pasta de destino dos backups automáticos</label>
          <div class="input-group">
            <input class="input mono" id="set-backup-dir" value="${escapeHtml(s.backup_dir || "")}" placeholder="Nenhuma pasta escolhida">
            <button type="button" class="btn" id="set-backup-dir-pick">${icon("folder", "sm")} Escolher</button>
          </div>
        </div>
        <div class="field"><label>Pasta dos cofres</label>
          <div class="row between">
            <span class="mono small muted" style="overflow:hidden;text-overflow:ellipsis;white-space:nowrap">${escapeHtml(s.vaults_dir || "—")}</span>
            <button type="button" class="btn sm ghost" id="set-change-vaults-dir">${icon("folder", "sm")} Mudar pasta</button>
          </div>
          <p class="hint">Pasta <span class="mono">keypassxd/</span> onde ficam seus arquivos <span class="mono">.kdbx</span>. Mudar a pasta não move nem apaga arquivos — só passa a ser usada na abertura automática, no menu de cofres e como padrão de novos cofres.</p>
        </div>
        <div class="field"><label>Último cofre aberto</label>
          <div class="row between">
            <span class="mono small muted" style="overflow:hidden;text-overflow:ellipsis;white-space:nowrap">${escapeHtml(s.last_vault_path || "—")}</span>
            <button type="button" class="btn sm ghost" id="set-forget-vault">${icon("eraser", "sm")} Esquecer</button>
          </div>
          <p class="hint">Esquecer só limpa a sugestão de abertura automática; a pasta dos cofres não é alterada.</p>
        </div>
      </div>

      <h2 class="section-title">${icon("dices", "sm")} Gerador de senhas</h2>
      <div class="card">
        ${switchRow("set-gen-history", "Histórico temporário do gerador", "Guarda as últimas senhas geradas apenas em memória, até bloquear o cofre.", s.generator_history)}
      </div>

      <h2 class="section-title">${icon("key-round", "sm")} Credenciais do cofre</h2>
      <div class="card">
        <p class="small muted" style="margin-bottom:14px">Altere a senha mestra e/ou o arquivo-chave. O arquivo é regravado com a nova chave de forma atômica; em caso de falha, nada muda.</p>
        <button class="btn" id="set-change-creds">${icon("key", "sm")} Alterar senha mestra / arquivo-chave</button>
      </div>

      <h2 class="section-title">${icon("info", "sm")} Aplicativo</h2>
      <div class="card">
        <div id="set-app-info"><p class="muted small">Carregando…</p></div>
      </div>
    </div>`;

  const q = (sel) => container.querySelector(sel);
  q("#set-backup-dir-pick")?.addEventListener("click", async () => {
    const dir = await pickOpenDirectory("Pasta para backups automáticos");
    if (dir) q("#set-backup-dir").value = dir;
  });
  q("#set-change-vaults-dir")?.addEventListener("click", async () => {
    try {
      const parent = await pickOpenDirectory("Pasta pai de keypassxd/");
      if (!parent) return;
      const dir = await invoke("vaults_ensure_dir", { parent });
      await saveSettings({ vaults_dir: dir });
      window.dispatchEvent(new CustomEvent("kpx:settings-changed"));
      toast("ok", "Pasta dos cofres atualizada", dir);
      renderSettings(container);
    } catch (err) {
      toastError(err, "Não foi possível mudar a pasta dos cofres");
    }
  });
  q("#set-forget-vault")?.addEventListener("click", async () => {
    await saveSettings({ last_vault_path: null });
    toast("ok", "Caminho esquecido");
    renderSettings(container);
  });
  q("#set-save")?.addEventListener("click", async (e) => {
    const btn = e.currentTarget;
    setButtonLoading(btn, true, "Salvando…");
    try {
      await saveSettings({
        ui_scale: q("#set-ui-scale").value,
        sidebar_collapsed: q("#set-sidebar").checked,
        auto_lock_minutes: Number(q("#set-autolock").value),
        clipboard_clear_seconds: Number(q("#set-clipboard-clear").value),
        lock_on_minimize: q("#set-lock-min").checked,
        lock_on_focus_lost: q("#set-lock-focus").checked,
        hide_passwords_default: q("#set-hide-pw").checked,
        autosave: q("#set-autosave").checked,
        backup_before_save: q("#set-backup-before").checked,
        backup_auto_enabled: q("#set-backup-auto").checked,
        backup_auto_freq_hours: Number(q("#set-backup-freq").value || 24),
        backup_auto_max: Number(q("#set-backup-max").value || 5),
        backup_dir: q("#set-backup-dir").value.trim() || null,
        generator_history: q("#set-gen-history").checked,
      });
      window.dispatchEvent(new CustomEvent("kpx:settings-changed"));
      toast("ok", "Configurações salvas");
    } catch (err) {
      toastError(err, "Não foi possível salvar as configurações");
    } finally {
      setButtonLoading(btn, false);
    }
  });
  q("#set-change-creds")?.addEventListener("click", openChangeCredentialsModal);

  try {
    const info = await invoke("get_app_info");
    const host = q("#set-app-info");
    if (host) {
      host.innerHTML = `
        <div class="row wrap" style="font-size:13.5px">
          <span><strong>${escapeHtml(info.name)}</strong> ${escapeHtml(info.version)}</span>
          <span class="badge">${escapeHtml(info.engine)}</span>
          <span class="badge">Formato de escrita ${escapeHtml(info.kdbx_target_version)}</span>
          <span class="badge">${escapeHtml(info.platform)} · ${escapeHtml(info.arch)}</span>
        </div>
        <p class="small muted" style="margin-top:8px">Aplicativo desktop (Tauri 2 + Rust). Nenhuma funcionalidade acessa a rede.</p>`;
    }
  } catch {}
}

function switchRow(id, title, desc, checked) {
  return `
    <div class="switch-row">
      <span class="sw-text"><strong>${escapeHtml(title)}</strong><span>${escapeHtml(desc)}</span></span>
      <input type="checkbox" id="${id}" ${checked ? "checked" : ""}>
    </div>`;
}

function openChangeCredentialsModal() {
  openModal({
    title: "Alterar credenciais do cofre",
    bodyHTML: `
      ${errorBoxHtml()}
      <div class="field"><label>Senha mestra atual *</label><input class="input" type="password" id="cc-current" autocomplete="current-password"></div>
      <div class="field"><label>Nova senha mestra (deixe vazio para manter)</label><input class="input" type="password" id="cc-new" autocomplete="new-password"></div>
      <div class="field"><label>Confirmar nova senha</label><input class="input" type="password" id="cc-confirm" autocomplete="new-password"></div>
      <div class="field"><label>Novo arquivo-chave (opcional)</label>
        <div class="input-group"><input class="input mono" id="cc-keyfile" placeholder="Manter o atual"><button type="button" class="btn" id="cc-keyfile-pick">${icon("file-key-2", "sm")} Escolher</button></div>
      </div>
      <label class="row" style="cursor:pointer"><input type="checkbox" id="cc-remove-keyfile"> <span>Remover o arquivo-chave atual (usar somente a senha)</span></label>`,
    actions: [
      { id: "cancel", label: "Cancelar", kind: "ghost" },
      {
        id: "ok",
        label: "Alterar credenciais",
        kind: "primary",
        icon: "key",
        onClick: async (overlay, close) => {
          const current = overlay.querySelector("#cc-current").value;
          const fresh = overlay.querySelector("#cc-new").value;
          const confirm = overlay.querySelector("#cc-confirm").value;
          if (!current && S.vault?.name) {
            showFormError(overlay, "Informe a senha atual para confirmar a alteração.");
            return true;
          }
          if (fresh && fresh !== confirm) {
            showFormError(overlay, "A nova senha e a confirmação não coincidem.");
            return true;
          }
          if (!fresh && !overlay.querySelector("#cc-keyfile").value && !overlay.querySelector("#cc-remove-keyfile").checked) {
            showFormError(overlay, "Informe uma nova senha, um novo arquivo-chave ou marque remover o atual.");
            return true;
          }
          try {
            S.vault = await invoke("vault_change_credentials", {
              currentPassword: current,
              newPassword: fresh || null,
              newKeyfilePath: overlay.querySelector("#cc-keyfile").value || null,
              removeKeyfile: overlay.querySelector("#cc-remove-keyfile").checked,
            });
            close("done");
            window.dispatchEvent(new CustomEvent("kpx:vault-changed"));
            toast("ok", "Credenciais alteradas", "Guarde a nova senha em local seguro — sem ela, o cofre não pode ser recuperado.");
          } catch (err) {
            showFormError(overlay, typeof err === "string" ? err : "Não foi possível alterar as credenciais.");
            return true;
          }
        },
      },
    ],
    onOpen: (overlay) => {
      overlay.querySelector("#cc-keyfile-pick").addEventListener("click", async () => {
        const p = await pickOpenFile("Novo arquivo-chave", []);
        if (p) overlay.querySelector("#cc-keyfile").value = p;
      });
    },
  });
}
