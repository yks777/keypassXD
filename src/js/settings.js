/* Configurações: aparência, segurança, banco de dados, credenciais. */

import { S, saveSettings, pickOpenFile, pickOpenDirectory, invoke, escapeHtml, copyText } from "./api.js";
import { icon } from "./icons.js";
import { toast, toastError, openModal, confirmDialog, errorBoxHtml, showFormError, setButtonLoading } from "./ui.js";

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
          <div class="field"><label>Tema</label>
            <select class="input" id="set-theme">
              ${[["dark", "Escuro"], ["light", "Claro"], ["system", "Sistema"]].map(([v, l]) => `<option value="${v}" ${String(s.theme || "dark") === v ? "selected" : ""}>${l}</option>`).join("")}
            </select>
          </div>
          <div class="field"><label>Idioma</label>
            <select class="input" id="set-language" disabled><option>Português (Brasil)</option></select>
            <p class="hint">Inglês está no plano (requer extração completa das strings).</p>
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
        ${switchRow("set-close-tray", "Fechar a janela vai para a bandeja", "O X minimiza para o ícone da bandeja (clique para reabrir); sair de verdade pelo menu da bandeja. Desligado, fechar sai do aplicativo.", s.close_to_tray)}
      </div>

      <h2 class="section-title">${icon("lock-open", "sm")} Desbloqueio rápido</h2>
      <div class="card">
        <p class="small muted" style="margin-bottom:12px">PIN opcional (mínimo 8 caracteres, não só números) para reabrir este cofre depois de bloqueado, sem digitar a senha mestra. O material de chave fica cifrado (Argon2id + XChaCha20-Poly1305) no cofre de chaves do sistema (Secret Service) — a senha mestra em claro nunca é salva. Após 5 erros, só a senha mestra desbloqueia.</p>
        <div class="row between">
          <span class="small muted" id="set-quick-status">Verificando…</span>
          <span class="row" style="gap:8px">
            <button class="btn sm" id="set-quick-set">${icon("key", "sm")} Configurar PIN</button>
            <button class="btn sm ghost" id="set-quick-remove">${icon("eraser", "sm")} Remover</button>
          </span>
        </div>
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

        <hr class="hr-soft">
        <div class="field"><label>Derivação de chave (KDF) deste cofre</label>
          <p class="small muted" id="set-kdf-current">${S.vault?.locked ? "Desbloqueie o cofre para ver." : `${escapeHtml(S.vault?.kdf_label || "—")} · ${escapeHtml(S.vault?.cipher_label || "")} · ${escapeHtml(S.vault?.compression_label || "")}`}</p>
        </div>
        <div class="grid-3">
          <div class="field"><label>Algoritmo</label>
            <select class="input" id="set-kdf-kind">
              <option value="argon2id" selected>Argon2id</option>
              <option value="argon2d">Argon2d</option>
              <option value="aes">AES-KDF</option>
            </select>
          </div>
          <div class="field"><label>Memória (MiB, Argon2)</label><input class="input" type="number" id="set-kdf-mem" min="8" max="1024" value="64"></div>
          <div class="field"><label>Iterações (t)</label><input class="input" type="number" id="set-kdf-iter" min="1" max="100" value="3"></div>
          <div class="field"><label>Paralelismo (p)</label><input class="input" type="number" id="set-kdf-par" min="1" max="16" value="4"></div>
          <div class="field"><label>Rodadas (só AES-KDF)</label><input class="input" type="number" id="set-kdf-rounds" min="1000" max="100000000" value="600000"></div>
        </div>
        <div class="row wrap" style="gap:8px;margin-top:10px">
          <button class="btn sm" id="set-kdf-bench">${icon("timer", "sm")} Medir esta máquina (~1s)</button>
          <button class="btn sm primary" id="set-kdf-apply">${icon("save", "sm")} Aplicar e salvar cofre</button>
        </div>
        <p class="hint" id="set-kdf-bench-result">O benchmark sugere memória/iteracões mirando ~1 segundo de derivação. Aplicar regrava o cofre com os novos parâmetros (mesma senha e cifra).</p>
      </div>

      <h2 class="section-title">${icon("scroll-text", "sm")} Recuperação e suporte</h2>
      <div class="card">
        <div class="row wrap" style="gap:8px">
          <button class="btn sm" id="set-emergency">${icon("file-text", "sm")} Folha de emergência (imprimir)</button>
          <button class="btn sm ghost" id="set-diagnostics">${icon("info", "sm")} Copiar diagnóstico sem segredos</button>
        </div>
        <p class="hint">A folha de emergência reúne caminho do cofre, formato, KDF/cifra e a impressão digital do arquivo-chave para restaurar o acesso sem o app. Nenhum segredo é pré-preenchido.</p>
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
        theme: q("#set-theme").value,
        close_to_tray: q("#set-close-tray").checked,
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

  const refreshQuickStatus = async () => {
    const host = q("#set-quick-status");
    if (!host) return;
    try {
      const on = await invoke("quick_unlock_status");
      host.textContent = on ? "PIN rápido ativo para este cofre." : "PIN rápido não configurado.";
    } catch {
      host.textContent = "Cofre de chaves do sistema indisponível.";
    }
  };
  refreshQuickStatus();
  q("#set-quick-remove")?.addEventListener("click", async () => {
    try {
      await invoke("quick_unlock_remove");
      await saveSettings({ quick_unlock_enabled: false });
      toast("ok", "PIN rápido removido", "O item foi apagado do cofre de chaves do sistema.");
      refreshQuickStatus();
    } catch (err) {
      toastError(err, "Não foi possível remover o PIN rápido");
    }
  });
  q("#set-quick-set")?.addEventListener("click", () => {
    openModal({
      title: "Configurar PIN rápido",
      bodyHTML: `
        ${errorBoxHtml("quick-error")}
        <div class="field"><label>PIN (mínimo 8 caracteres, não só números)</label><input class="input" type="password" id="quick-pin" autocomplete="new-password" placeholder="Ex.: 371947-alfa"></div>
        <div class="field"><label>Confirmar PIN</label><input class="input" type="password" id="quick-pin-confirm" autocomplete="new-password"></div>
        <p class="hint">Desbloqueie a sessão atual com a senha mestra antes — o PIN é configurado com o cofre aberto.</p>`,
      actions: [
        { id: "cancel", label: "Cancelar", kind: "ghost" },
        {
          id: "ok",
          label: "Salvar PIN no sistema",
          kind: "primary",
          icon: "key",
          onClick: async (overlay, close) => {
            const pin = overlay.querySelector("#quick-pin").value;
            const confirm = overlay.querySelector("#quick-pin-confirm").value;
            if (pin.length < 8) {
              showFormError(overlay, "Use pelo menos 8 caracteres.");
              return true;
            }
            if (/^\d+$/.test(pin)) {
              showFormError(overlay, "Não use só números.");
              return true;
            }
            if (pin !== confirm) {
              showFormError(overlay, "PIN e confirmação não coincidem.");
              return true;
            }
            try {
              await invoke("quick_unlock_set", { pin });
              await saveSettings({ quick_unlock_enabled: true });
              close("done");
              toast("ok", "PIN rápido ativado", "Após bloquear, reabra com o PIN ou a senha mestra.");
              refreshQuickStatus();
            } catch (err) {
              showFormError(overlay, typeof err === "string" ? err : err?.message || "Não foi possível salvar o PIN.");
              return true;
            }
          },
        },
      ],
    });
  });

  q("#set-kdf-bench")?.addEventListener("click", async (e) => {
    const btn = e.currentTarget;
    setButtonLoading(btn, true, "Medindo…");
    try {
      const b = await invoke("vault_kdf_benchmark");
      q("#set-kdf-kind").value = "argon2id";
      q("#set-kdf-mem").value = b.memory_mb;
      q("#set-kdf-iter").value = b.iterations;
      q("#set-kdf-par").value = b.parallelism;
      const host = q("#set-kdf-bench-result");
      if (host) {
        host.textContent = `Medição: 1 rodada Argon2id (64 MiB, t=1, p=4) levou ${b.elapsed_ms} ms. Sugestão aplicada nos campos: memória ${b.memory_mb} MiB, t=${b.iterations}, p=${b.parallelism}. ${b.note}`;
      }
    } catch (err) {
      toastError(err, "Falha no benchmark de KDF");
    } finally {
      setButtonLoading(btn, false);
    }
  });
  q("#set-kdf-apply")?.addEventListener("click", async () => {
    const ok = await confirmDialog({
      title: "Alterar derivação de chave",
      message: "O cofre será regravado com os parâmetros de KDF acima (mesma senha, arquivo-chave e cifra). A abertura seguinte usará a nova derivação (~1s é o alvo recomendado).",
      confirmLabel: "Aplicar e salvar",
    });
    if (!ok) return;
    try {
      S.vault = await invoke("vault_update_kdf", {
        kind: q("#set-kdf-kind").value,
        memoryMb: Number(q("#set-kdf-mem").value || 64),
        iterations: Number(q("#set-kdf-iter").value || 3),
        parallelism: Number(q("#set-kdf-par").value || 4),
        aesRounds: Number(q("#set-kdf-rounds").value || 600000),
      });
      window.dispatchEvent(new CustomEvent("kpx:vault-changed"));
      toast("ok", "KDF atualizado", "Parâmetros aplicados e cofre salvo.");
      renderSettings(container);
    } catch (err) {
      toastError(err, "Não foi possível aplicar o KDF");
    }
  });

  q("#set-emergency")?.addEventListener("click", openEmergencySheet);
  q("#set-diagnostics")?.addEventListener("click", async () => {
    try {
      const d = await invoke("get_diagnostics");
      d.quick_unlock_enabled = !!S.settings?.quick_unlock_enabled;
      d.theme = S.settings?.theme || "dark";
      await copyText(JSON.stringify(d, null, 2));
      toast("ok", "Diagnóstico copiado", "Sem caminhos completos, senhas ou conteúdo de entradas.");
    } catch (err) {
      toastError(err, "Não foi possível gerar o diagnóstico");
    }
  });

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

function openEmergencySheet() {
  const v = S.vault || {};
  const today = new Date().toLocaleDateString("pt-BR");
  openModal({
    title: "Folha de emergência",
    wide: true,
    bodyHTML: `
      <div class="emergency-sheet">
        <h2>KeyPassXD — folha de emergência</h2>
        <p class="small">Gerada em ${escapeHtml(today)}. Guarde em local seguro e separado do computador.
        Se você perder a senha mestra <strong>e</strong> o arquivo-chave, ninguém recupera o cofre — nem nós.</p>
        <table class="table" style="margin-top:12px">
          <tbody>
            <tr><td class="muted">Cofre</td><td>${escapeHtml(v.name || "—")}</td></tr>
            <tr><td class="muted">Arquivo</td><td class="mono">${escapeHtml(v.path || "—")}</td></tr>
            <tr><td class="muted">Formato</td><td>${escapeHtml(v.format_version || "—")}</td></tr>
            <tr><td class="muted">KDF / cifra</td><td>${escapeHtml(v.kdf_label || "—")} · ${escapeHtml(v.cipher_label || "")} · ${escapeHtml(v.compression_label || "")}</td></tr>
            <tr><td class="muted">Arquivo-chave</td><td>${v.keyfile_fingerprint ? `impressão digital curta: <span class="mono">${escapeHtml(v.keyfile_fingerprint)}</span>` : "não usado"}</td></tr>
            <tr><td class="muted">Entradas no último salvamento</td><td>${v.entries ?? "—"}</td></tr>
          </tbody>
        </table>
        <h3 style="margin-top:18px">Para restaurar o acesso</h3>
        <ol class="small" style="line-height:1.7;margin-left:18px">
          <li>Instale o KeyPassXD (mesmo AppImage) em qualquer Linux.</li>
          <li>Copie o arquivo <span class="mono">.kdbx</span> do backup para este computador.</li>
          <li>Abra o cofre com a senha mestra abaixo e o arquivo-chave, se houver.</li>
        </ol>
        <h3 style="margin-top:18px">Preencha à mão</h3>
        <p class="small muted">Senha mestra:</p>
        <div class="emergency-line"></div>
        <p class="small muted" style="margin-top:10px">Onde guardei o arquivo-chave (se usar):</p>
        <div class="emergency-line"></div>
        <p class="small muted" style="margin-top:10px">Onde guardei um backup atualizado do .kdbx:</p>
        <div class="emergency-line"></div>
      </div>`,
    actions: [
      { id: "close", label: "Fechar", kind: "ghost" },
      {
        id: "print",
        label: "Imprimir folha",
        kind: "primary",
        icon: "file-text",
        onClick: () => {
          window.print();
          return true;
        },
      },
    ],
  });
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
