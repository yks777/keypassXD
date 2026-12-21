/* Configurações: aparência, segurança, banco de dados, credenciais. */

import { S, saveSettings, pickOpenFile, pickOpenDirectory, invoke, escapeHtml, copyText, securityStatus, securityRecentEvents, securityLockAll, securityCleanupClipboard } from "./api.js";
import { icon } from "./icons.js";
import { toast, toastError, openModal, confirmDialog, errorBoxHtml, showFormError, setButtonLoading } from "./ui.js";

let activeSettingsTab = "general";
const SETTINGS_TABS = ["general", "appearance", "security", "database", "backup", "support"];

export async function renderSettings(container, opts = {}) {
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

      <div class="tabs set-tabs" role="tablist" aria-label="Categorias de configurações">
        <button class="tab" data-set-tab="general" role="tab">Geral</button>
        <button class="tab" data-set-tab="appearance" role="tab">Aparência</button>
        <button class="tab" data-set-tab="security" role="tab">Segurança</button>
        <button class="tab" data-set-tab="database" role="tab">Banco de dados</button>
        <button class="tab" data-set-tab="backup" role="tab">Backup</button>
        <button class="tab" data-set-tab="support" role="tab">Recuperação e suporte</button>
      </div>

      <h2 class="section-title" data-set-panel="general">${icon("sliders-horizontal", "sm")} Geral</h2>
      <div class="card" data-set-panel="general">
        <div class="field"><label>Idioma</label>
          <select class="input" id="set-language" disabled><option>Português (Brasil)</option></select>
          <p class="hint">Inglês está no plano (requer extração completa das strings).</p>
        </div>
        ${switchRow("set-close-tray", "Fechar a janela vai para a bandeja", "O X minimiza para o ícone da bandeja (clique para reabrir); sair de verdade pelo menu da bandeja. Desligado, fechar sai do aplicativo.", s.close_to_tray)}
        ${switchRow("set-gen-history", "Histórico temporário do gerador", "Guarda as últimas senhas geradas apenas em memória, até bloquear o cofre.", s.generator_history)}
        <p class="hint">Instância única: abrir o KeyPassXD duas vezes apenas foca a janela existente — nunca dois processos com o mesmo cofre em memória.</p>
      </div>

      <h2 class="section-title" data-set-panel="appearance">${icon("monitor", "sm")} Aparência</h2>
      <div class="card" data-set-panel="appearance">
        <div class="field"><label>Escala da interface</label>
          <select class="input" id="set-ui-scale">
            ${["90", "100", "110", "120"].map((v) => `<option value="${v}" ${String(s.ui_scale) === v ? "selected" : ""}>${v}%</option>`).join("")}
          </select>
          <p class="hint">Tema único escuro monocromático: fundo preto puro com o campo ASCII, sem cores saturadas.</p>
        </div>
      </div>

      <h2 class="section-title" data-set-panel="security">${icon("shield", "sm")} Segurança</h2>
      <div class="card" data-set-panel="security">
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
        <div class="row" style="margin-top:16px">
          <button class="btn primary" id="set-open-security-center">${icon("shield-check", "sm")} Security Center — painel de segurança e auditoria do cofre</button>
        </div>
      </div>

      <h2 class="section-title" data-set-panel="security">${icon("lock-open", "sm")} Desbloqueio rápido</h2>
      <div class="card" data-set-panel="security">
        <p class="small muted" style="margin-bottom:12px">PIN opcional (mínimo 8 caracteres, não só números) para reabrir este cofre depois de bloqueado, sem digitar a senha mestra. O material de chave fica cifrado (Argon2id + XChaCha20-Poly1305) no cofre de chaves do sistema (Secret Service) — a senha mestra em claro nunca é salva. Após 5 erros, só a senha mestra desbloqueia.</p>
        <div class="row between">
          <span class="small muted" id="set-quick-status">Verificando…</span>
          <span class="row" style="gap:8px">
            <button class="btn sm" id="set-quick-set">${icon("key", "sm")} Configurar PIN</button>
            <button class="btn sm ghost" id="set-quick-remove">${icon("eraser", "sm")} Remover</button>
          </span>
        </div>
      </div>

      <h2 class="section-title" data-set-panel="database">${icon("database", "sm")} Banco de dados</h2>
      <div class="card" data-set-panel="database">
        ${switchRow("set-autosave", "Salvamento automático", "Grava o cofre (atomicamente) após cada alteração. Desligado, use Ctrl+S.", s.autosave)}
        ${switchRow("set-backup-before", "Cópia .bak antes de salvar", "Guarda uma cópia de segurança ao lado do cofre antes de sobrescrevê-lo.", s.backup_before_save)}
        <hr class="hr-soft">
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
        <hr class="hr-soft">
        <h3 class="set-subhead">${icon("key-round", "sm")} Derivação de chave (KDF) deste cofre</h3>
        <div class="field"><label>Parâmetros atuais</label>
          <p class="small muted" id="set-kdf-current">${S.vault?.locked ? "Desbloqueie o cofre para ver." : `${escapeHtml(S.vault?.kdf_label || "—")} · ${escapeHtml(S.vault?.cipher_label || "")} · ${escapeHtml(S.vault?.compression_label || "")}`}</p>
        </div>
        <div class="grid-3 kdf-grid">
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

      <h2 class="section-title" data-set-panel="backup">${icon("archive", "sm")} Backup automático</h2>
      <div class="card" data-set-panel="backup">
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
        <p class="hint">Cópias KDBX criptografadas com a chave atual do cofre, criadas ao abrir/salvar conforme a frequência. O histórico completo fica na página Backup.</p>
      </div>

      <h2 class="section-title" data-set-panel="support">${icon("scroll-text", "sm")} Recuperação e suporte</h2>
      <div class="card" data-set-panel="support">
        <div class="row wrap" style="gap:8px">
          <button class="btn sm" id="set-emergency">${icon("file-text", "sm")} Folha de emergência (imprimir)</button>
          <button class="btn sm ghost" id="set-diagnostics">${icon("info", "sm")} Copiar diagnóstico sem segredos</button>
        </div>
        <p class="hint">A folha de emergência reúne caminho do cofre, formato, KDF/cifra e a impressão digital do arquivo-chave para restaurar o acesso sem o app. Nenhum segredo é pré-preenchido.</p>
      </div>

      <h2 class="section-title" data-set-panel="database">${icon("key-round", "sm")} Credenciais do cofre</h2>
      <div class="card" data-set-panel="database">
        <p class="small muted" style="margin-bottom:14px">Altere a senha mestra e/ou o arquivo-chave. O arquivo é regravado com a nova chave de forma atômica; em caso de falha, nada muda.</p>
        <button class="btn" id="set-change-creds">${icon("key", "sm")} Alterar senha mestra / arquivo-chave</button>
      </div>

      <h2 class="section-title" data-set-panel="support">${icon("info", "sm")} Aplicativo</h2>
      <div class="card" data-set-panel="support">
        <div id="set-app-info"><p class="muted small">Carregando…</p></div>
      </div>

      <h2 class="section-title" data-set-panel="support">${icon("plug", "sm")} Integrações nativas (Fase 1)</h2>
      <div class="card" data-set-panel="support">
        <p class="small muted" style="margin-bottom:14px">Integrações com o sistema operacional. Todas as operações ocorrem localmente, sem rede. Algumas estão disponíveis apenas em determinadas plataformas.</p>

        <h3 class="sub-section">${icon("terminal", "sm")} SSH Agent</h3>
        <div class="grid-2" style="margin-bottom:10px">
          <div class="field"><label>Estado</label><span class="mono small muted" id="set-ssh-status">—</span></div>
          <div class="field"><label>Socket do agente</label><span class="mono small muted" id="set-ssh-socket">—</span></div>
        </div>
        <div class="field"><label>Agente disponível</label><span class="mono small muted" id="set-ssh-agent-avail">—</span></div>
        <div class="row wrap" style="gap:8px;margin-bottom:12px">
          <button class="btn sm" id="set-ssh-enable">${icon("toggle-right", "sm")} Ativar agente</button>
          <button class="btn sm ghost" id="set-ssh-disable">${icon("toggle-left", "sm")} Desativar</button>
          <button class="btn sm ghost" id="set-ssh-identities">${icon("key", "sm")} Identidades carregadas</button>
        </div>
        <div id="set-ssh-list" style="margin:8px 0;border-top:1px solid var(--border);padding-top:8px"></div>

        <h3 class="sub-section">${icon("server", "sm")} Secret Service (Linux)</h3>
        <div class="grid-2" style="margin-bottom:10px">
          <div class="field"><label>Estado</label><span class="mono small muted" id="set-ss-status">—</span></div>
          <div class="field"><label>Cofre bloqueado</label><span class="mono small muted" id="set-ss-vault-locked">—</span></div>
        </div>
        <div class="field"><label>Coleções</label><span class="mono small muted" id="set-ss-collections">—</span></div>
        <div class="field"><label>Aplicativos autorizados</label><span class="mono small muted" id="set-ss-apps">—</span></div>
        <div class="row wrap" style="gap:8px;margin-bottom:12px">
          <button class="btn sm" id="set-ss-start">${icon("power", "sm")} Iniciar serviço</button>
          <button class="btn sm ghost" id="set-ss-stop">${icon("power-off", "sm")} Parar</button>
          <button class="btn sm ghost" id="set-ss-lock">${icon("lock", "sm")} Bloquear coleções</button>
        </div>

        <h3 class="sub-section">${icon("shield-key", "sm")} Chaves de hardware (YubiKey / OnlyKey)</h3>
        <div class="grid-2" style="margin-bottom:10px">
          <div class="field"><label>Dispositivos detectados</label><span class="mono small muted" id="set-hk-devices">—</span></div>
          <div class="field"><label>Configurado</label><span class="mono small muted" id="set-hk-configured">—</span></div>
        </div>
        <div class="row wrap" style="gap:8px;margin-bottom:12px">
          <button class="btn sm" id="set-hk-detect-yubi">${icon("shield", "sm")} Detectar YubiKey</button>
          <button class="btn sm" id="set-hk-detect-ok">${icon("shield-alert", "sm")} Detectar OnlyKey</button>
          <button class="btn sm ghost" id="set-hk-test">${icon("timer", "sm")} Testar dispositivo</button>
        </div>
        <div id="set-hk-list" style="margin:8px 0;border-top:1px solid var(--border);padding-top:8px"></div>
      </div>
    </div>`;


  const q = (sel) => container.querySelector(sel);
  const activateTab = (name) => {
    activeSettingsTab = SETTINGS_TABS.includes(name) ? name : "general";
    container.querySelectorAll("[data-set-tab]").forEach((b) => b.classList.toggle("active", b.dataset.setTab === activeSettingsTab));
    container.querySelectorAll("[data-set-panel]").forEach((el) => el.classList.toggle("set-panel-hidden", el.dataset.setPanel !== activeSettingsTab));
  };
  container.querySelectorAll("[data-set-tab]").forEach((b) => b.addEventListener("click", () => activateTab(b.dataset.setTab)));
  activateTab(opts.tab || activeSettingsTab);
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
        close_to_tray: q("#set-close-tray").checked,
        ui_scale: q("#set-ui-scale").value,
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
  q("#set-open-security-center")?.addEventListener("click", openSecurityCenterModal);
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

  const refreshSsh = async () => {
    try {
      const st = await invoke("ssh_status");
      q("#set-ssh-status").textContent = st.status;
      q("#set-ssh-socket").textContent = st.socket_path || "—";
      q("#set-ssh-agent-avail").textContent = st.agent_available ? "sim" : "não";
      const list = q("#set-ssh-list");
      if (st.loaded_keys && st.loaded_keys.length) {
        list.innerHTML = `<p class="small muted">Chaves carregadas:</p><ul class="small mono" style="margin-left:18px">${st.loaded_keys.map(k => `<li>${escapeHtml(k.fingerprint)} · ${escapeHtml(k.comment || "—")} · ${escapeHtml(k.algorithm || "—")}</li>`).join("")}</ul>`;
      } else {
        list.innerHTML = "<p class='small muted'>Nenhuma chave carregada.</p>";
      }
    } catch {
      q("#set-ssh-status").textContent = "indisponível";
    }
  };

  const refreshSs = async () => {
    try {
      const st = await invoke("secret_service_status");
      q("#set-ss-status").textContent = st.status;
      q("#set-ss-vault-locked").textContent = st.vault_locked ? "sim" : "não";
      q("#set-ss-collections").textContent = st.collection_count;
      q("#set-ss-apps").textContent = st.authorized_app_count;
    } catch {
      q("#set-ss-status").textContent = "indisponível";
    }
  };

  const refreshHk = async () => {
    try {
      const st = await invoke("hardware_keys_status");
      const devList = q("#set-hk-list");
      if (st.devices && st.devices.length) {
        devList.innerHTML = `<p class="small muted">Dispositivos:</p><ul class="small mono" style="margin-left:18px">${st.devices.map(d => `<li>${escapeHtml(d.device_type)} · ${escapeHtml(d.connection)} · ${escapeHtml(d.method || "—")}</li>`).join("")}</ul>`;
      } else {
        devList.innerHTML = "<p class='small muted'>Nenhum dispositivo detectado.</p>";
      }
      q("#set-hk-devices").textContent = st.devices ? st.devices.length : 0;
      q("#set-hk-configured").textContent = st.configured ? `${escapeHtml(st.configured.device_type)} (slot ${st.configured.slot || "—"})` : "não";
    } catch {
      q("#set-hk-devices").textContent = "indisponível";
    }
  };

  const refreshIntegrations = async () => {
    await Promise.all([refreshSsh(), refreshSs(), refreshHk()]);
  };

  refreshIntegrations();

  q("#set-ssh-enable")?.addEventListener("click", async () => {
    try {
      await invoke("ssh_enable");
      toast("ok", "SSH Agent ativado");
      refreshIntegrations();
    } catch (err) { toastError(err, "Não foi possível ativar o SSH Agent"); }
  });
  q("#set-ssh-disable")?.addEventListener("click", async () => {
    try {
      await invoke("ssh_disable");
      toast("ok", "SSH Agent desativado");
      refreshIntegrations();
    } catch (err) { toastError(err, "Não foi possível desativar o SSH Agent"); }
  });
  q("#set-ssh-identities")?.addEventListener("click", async () => {
    try {
      const idents = await invoke("ssh_list_agent_identities");
      toast("ok", `Identidades no agente: ${idents.length}`);
    } catch (err) { toastError(err, "Não foi possível listar identidades"); }
  });

  q("#set-ss-start")?.addEventListener("click", async () => {
    try {
      await invoke("secret_service_start");
      toast("ok", "Secret Service iniciado");
      refreshIntegrations();
    } catch (err) { toastError(err, "Não foi possível iniciar o Secret Service"); }
  });
  q("#set-ss-stop")?.addEventListener("click", async () => {
    try {
      await invoke("secret_service_stop");
      toast("ok", "Secret Service parado");
      refreshIntegrations();
    } catch (err) { toastError(err, "Não foi possível parar o Secret Service"); }
  });
  q("#set-ss-lock")?.addEventListener("click", async () => {
    try {
      await invoke("secret_service_set_vault_locked", { locked: true });
      toast("ok", "Coleções bloqueadas");
      refreshIntegrations();
    } catch (err) { toastError(err, "Não foi possível bloquear coleções"); }
  });

  q("#set-hk-detect-yubi")?.addEventListener("click", async () => {
    try {
      const devs = await invoke("hardware_keys_detect", { device_type: "YubiKey" });
      toast("ok", `YubiKeys detectadas: ${devs.length}`);
      refreshIntegrations();
    } catch (err) { toastError(err, "Falha ao detectar YubiKey"); }
  });
  q("#set-hk-detect-ok")?.addEventListener("click", async () => {
    try {
      const devs = await invoke("hardware_keys_detect", { device_type: "OnlyKey" });
      toast("ok", `OnlyKeys detectados: ${devs.length}`);
      refreshIntegrations();
    } catch (err) { toastError(err, "Falha ao detectar OnlyKey"); }
  });
  q("#set-hk-test")?.addEventListener("click", async () => {
    try {
      const ok = await invoke("hardware_keys_test");
      toast(ok ? "ok" : "error", ok ? "Dispositivo respondeu ao teste." : "Dispositivo não respondeu.");
    } catch (err) { toastError(err, "Falha no teste do dispositivo"); }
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

async function openSecurityCenterModal() {
  let status, events;
  try {
    status = await securityStatus();
    events = await securityRecentEvents(20);
  } catch (err) {
    toastError(err, "Não foi carregar o status de segurança");
    return;
  }

  const vaultsLocked = status.vaults_locked;
  const vaultsOpen = status.vaults_open;
  const total = vaultsLocked + vaultsOpen;
  const lockedPct = total > 0 ? Math.round((vaultsLocked / total) * 100) : 0;

  const findings = [];
  if (Number(S.settings?.clipboard_clear_seconds || 0) > 15 || Number(S.settings?.clipboard_clear_seconds || 0) === 0) {
    findings.push({
      level: "high",
      title: "Tempo de retenção do clipboard",
      text: `O clipboard mantém conteúdos copiados por ${S.settings?.clipboard_clear_seconds || 0}s (recomendado: ≤15s).`,
      action: "Reduzir para 15 segundos ou menos nas configurações de Segurança.",
    });
  }
  if (vaultsOpen > 0) {
    findings.push({
      level: "medium",
      title: "Cofres desbloqueados",
      text: `${vaultsOpen} cofre(s) aberto(s) e descriptografado(s) em memória.`,
      action: "Bloqueie cofres que não estejam em uso.",
    });
  }
  if (!S.settings?.auto_lock_minutes || S.settings.auto_lock_minutes === 0) {
    findings.push({
      level: "medium",
      title: "Bloqueio automático desativado",
      text: "O cofre não é bloqueado automaticamente após inatividade.",
      action: "Ativar bloqueio automático (ex.: 5 minutos) nas configurações de Segurança.",
    });
  }
  if (!S.settings?.lock_on_minimize) {
    findings.push({
      level: "low",
      title: "Sem bloqueio ao minimizar",
      text: "O cofre permanece desbloqueado quando a janela é minimizada.",
      action: "Ativar 'Bloquear ao minimizar' nas configurações de Segurança.",
    });
  }
  if (findings.length === 0) {
    findings.push({
      level: "informational",
      title: "Sem recomendações críticas",
      text: "As configurações de segurança estão alinhadas com as práticas recomendadas.",
      action: "Mantenha revisões periódicas no Security Center.",
    });
  }

  const eventsHtml = events
    .map(
      (e) => `
      <div class="event-row">
        <span class="event-time">${new Date(e.timestamp_ms).toLocaleTimeString("pt-BR")}</span>
        <span class="event-type">${e.event}</span>
        <span class="event-vault">${e.vault_id.slice(0, 8)}…</span>
      </div>
    `,
    )
    .join("") || "<div class='event-row empty'>Nenhum evento recente.</div>";

  openModal({
    title: "Security Center",
    bodyHTML: `
      ${errorBoxHtml()}
      <div class="security-center">
        <div class="security-header">
          <h2 style="margin:0;font-size:16px">Status de Segurança</h2>
          <div class="security-stats">
            <div class="stat"><div class="stat-value">${total}</div><div class="stat-label">cofres</div></div>
            <div class="stat"><div class="stat-value bad">${vaultsOpen}</div><div class="stat-label">desbloqueado(s)</div></div>
            <div class="stat"><div class="stat-value good">${vaultsLocked}</div><div class="stat-label">bloqueado(s)</div></div>
          </div>
          <div class="security-progress" style="margin-top:8px">
            <div class="progress-track">
              <div class="progress-fill" style="width:${lockedPct}%"></div>
            </div>
            <div class="progress-label" style="font-size:11px">${lockedPct}% dos cofres bloqueados</div>
          </div>
        </div>

        <h3 style="font-size:13px;margin-top:16px;margin-bottom:8px">${icon("shield-alert", "sm")} Recomendações</h3>
        <div class="findings-list">
          ${findings
            .map(
              (f) => `
            <div class="finding finding-${f.level}">
              <span class="finding-level">${f.level}</span>
              <span class="finding-title">${escapeHtml(f.title)}</span>
              <span class="finding-text">${escapeHtml(f.text)}</span>
              <span class="finding-action">${escapeHtml(f.action)}</span>
            </div>
          `,
            )
            .join("")}
        </div>

        <h3 style="font-size:13px;margin-top:16px;margin-bottom:8px">${icon("activity", "sm")} Eventos recentes da sessão</h3>
        <div class="events-list">${eventsHtml}</div>

        <div class="security-actions" style="margin-top:16px">
          <button class="btn" id="sc-lock-all">${icon("lock", "sm")} Bloquear todos os cofres</button>
          <button class="btn ghost" id="sc-clear-clipboard">${icon("clipboard", "sm")} Limpar área de transferência</button>
        </div>
      </div>
    `,
    actions: [
      { id: "close", label: "Fechar", kind: "ghost" },
    ],
    onOpen: (overlay) => {
      overlay.querySelector("#sc-lock-all")?.addEventListener("click", async () => {
        try {
          await securityLockAll();
          toast("ok", "Todos os cofres bloqueados", "Material de chave removido da memória.");
          close("done");
        } catch (err) {
          showFormError(overlay, typeof err === "string" ? err : "Não foi possível bloquear os cofres.");
          return true;
        }
      });
      overlay.querySelector("#sc-clear-clipboard")?.addEventListener("click", async () => {
        try {
          await securityCleanupClipboard(S.vault?.id || "");
          toast("ok", "Área de transferência limpa", "Conteúdo copiado pelo KeyPassXD foi removido.");
        } catch (err) {
          showFormError(overlay, typeof err === "string" ? err : "Não foi possível limpar o clipboard.");
          return true;
        }
      });
    },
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
