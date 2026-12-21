/* Telas iniciais: boas-vindas (criar/abrir cofre) e bloqueio do cofre. */

import { S, invoke, pickOpenFile, pickSaveFile, pickOpenDirectory, saveSettings, escapeHtml, twindow } from "./api.js";
import { icon, logo } from "./icons.js";
import { openModal, errorBoxHtml, showFormError, toast, toastError, strengthHtml, setButtonLoading } from "./ui.js";

export function showScreen(which) {
  document.getElementById("screen-welcome")?.classList.toggle("show", which === "welcome");
  document.getElementById("screen-lock")?.classList.toggle("show", which === "lock");
  document.getElementById("screen-open")?.classList.toggle("show", which === "open");
  const shell = document.getElementById("shell");
  if (shell) shell.style.display = which === null ? "" : "none";
}

/* ----------------------- Pasta dos cofres (keypassxd/) ------------------- */

export function slugifyVaultName(name) {
  const safe = String(name || "").replace(/[^\w\- ]+/g, "").trim().replace(/\s+/g, "-").toLowerCase();
  return safe || "cofre";
}

export function joinVaultPath(dir, fileName) {
  return `${String(dir || "").replace(/[/\\]+$/, "")}/${fileName}`;
}

export function suggestedVaultPath(name) {
  const dir = S.settings?.vaults_dir;
  if (!dir) return "";
  return joinVaultPath(dir, `${slugifyVaultName(name)}.kdbx`);
}

/**
 * Garante que `vaults_dir` está configurado. Na primeira execução abre um
 * modal obrigatório pedindo a pasta pai e cria `<pai>/keypassxd/`.
 * Resolve com o caminho da pasta de cofres.
 */
export function ensureVaultsDirConfigured(notice = "") {
  const existing = S.settings?.vaults_dir;
  if (existing) return Promise.resolve(existing);
  return new Promise((resolve) => {
    let settled = false;
    const finish = async (parent) => {
      const dir = await invoke("vaults_ensure_dir", { parent: parent || null });
      settled = true;
      await saveSettings({ vaults_dir: dir });
      return dir;
    };
    const openSetup = () => {
      openModal({
        title: "Onde salvar seus cofres?",
        dismissable: false,
        bodyHTML: `
          ${errorBoxHtml()}
          ${notice ? `<div class="alert" style="margin-bottom:16px">${icon("triangle-alert")}<div><strong>Pasta de cofres não encontrada</strong><p>${escapeHtml(notice)}</p></div></div>` : ""}
          <p style="color:var(--text-2);font-size:13.5px;line-height:1.65;margin-bottom:12px">
            Escolha uma pasta. O KeyPassXD cria dentro dela uma subpasta chamada <span class="mono">keypassxd/</span>
            e é lá que seus arquivos de cofre (<span class="mono">.kdbx</span>) serão listados e abertos automaticamente.
          </p>
          <p class="hint">Nada é movido ou apagado: cofres antigos fora dessa pasta não são migrados.</p>`,
        actions: [
          {
            id: "quit",
            label: "Fechar aplicativo",
            kind: "ghost",
            onClick: async () => {
              try {
                if (twindow?.close) await twindow.close();
                else window.close();
              } catch {}
              return true;
            },
          },
          {
            id: "default",
            label: "Usar ~/keypassxd",
            kind: "ghost",
            icon: "database",
            onClick: async (overlay, close) => {
              try {
                const dir = await finish(null);
                close(dir);
              } catch (err) {
                showFormError(overlay, typeof err === "string" ? err : "Não foi possível criar a pasta ~/keypassxd.");
                return true;
              }
            },
          },
          {
            id: "pick",
            label: "Escolher pasta…",
            kind: "primary",
            icon: "folder",
            onClick: async (overlay, close) => {
              let picked = null;
              try {
                picked = await pickOpenDirectory("Pasta pai de keypassxd/");
              } catch (err) {
                showFormError(overlay, typeof err === "string" ? err : "Não foi possível abrir o seletor de pasta.");
                return true;
              }
              if (!picked) return true;
              try {
                const dir = await finish(picked);
                close(dir);
              } catch (err) {
                showFormError(overlay, typeof err === "string" ? err : "Não foi possível criar a pasta keypassxd na pasta escolhida.");
                return true;
              }
            },
          },
        ],
        onClose: (result) => {
          if (typeof result === "string" && result) {
            resolve(result);
          } else if (settled) {
            resolve(S.settings?.vaults_dir || "");
          } else {
            // Modal obrigatório: se fechar sem escolher, reabrir.
            openSetup();
          }
        },
      });
    };
    openSetup();
  });
}

/**
 * Tela dedicada de abertura (cold start): pede senha (+ arquivo-chave
 * opcional) e chama `vault_open` para o cofre alvo.
 * `target` é um VaultFileDto de `vault_list` ou um caminho (string).
 */
export function renderOpenScreen(target) {
  const el = document.getElementById("screen-open");
  if (!el) return;
  const path = typeof target === "string" ? target : target?.path || "";
  const fileName = typeof target === "string" ? path.split(/[/\\]/).pop() || path : target?.file_name || path;
  const stem = fileName.replace(/\.kdbx$/i, "");
  el.innerHTML = `
    <div class="auth-card card">
      <div class="auth-head">
        <div class="welcome-logo">${icon("lock-open")}</div>
        <p class="welcome-eyebrow">KeyPassXD — cofre local</p>
        <h1>Abrir cofre</h1>
        <p><span class="mono">${escapeHtml(stem)}</span></p>
        <p class="small dim mono" style="word-break:break-all">${escapeHtml(path)}</p>
      </div>
      <div class="card">
        ${errorBoxHtml("open-error")}
        <form id="open-form">
          <div class="field"><label>Senha mestra</label><input class="input" type="password" id="open-password" autocomplete="current-password" placeholder="Sua senha mestra"></div>
          <div class="field"><label>Arquivo-chave (opcional)</label>
            <div class="input-group"><input class="input mono" id="open-keyfile" placeholder="Nenhum arquivo-chave"><button type="button" class="btn" id="open-pick-keyfile">${icon("file-key-2", "sm")} Escolher</button></div>
          </div>
          <button class="btn primary block" type="submit" id="open-submit">${icon("lock-open", "sm")} Abrir cofre</button>
        </form>
        <button class="btn ghost block" id="open-choose-other" style="margin-top:8px">Escolher outro cofre</button>
        <button class="btn ghost block" id="open-create-new">Criar novo cofre</button>
        <p class="small dim" style="margin-top:12px;text-align:center">Senhas nunca são salvas em texto puro. Em caso de erro, nada é revelado sobre qual credencial falhou.</p>
      </div>
    </div>`;
  // Cofre lembrado que usa arquivo-chave: pré-preenche o campo com o caminho
  // (nunca o conteúdo) para a abertura não parecer "senha errada".
  const rememberedKeyfile =
    S.settings?.last_keyfile_path && S.settings?.last_vault_path === path
      ? S.settings.last_keyfile_path
      : "";
  if (rememberedKeyfile) {
    const kf = el.querySelector("#open-keyfile");
    if (kf && !kf.value) kf.value = rememberedKeyfile;
  }
  el.querySelector("#open-pick-keyfile")?.addEventListener("click", async () => {
    try {
      const p = await pickOpenFile("Arquivo-chave", []);
      if (p) el.querySelector("#open-keyfile").value = p;
    } catch (err) {
      toastError(err, "Não foi possível abrir o seletor de arquivo");
    }
  });
  el.querySelector("#open-form")?.addEventListener("submit", async (ev) => {
    ev.preventDefault();
    const btn = el.querySelector("#open-submit");
    setButtonLoading(btn, true, "Abrindo cofre…");
    try {
      S.vault = await invoke("vault_open", {
        path,
        password: el.querySelector("#open-password").value,
        keyfilePath: el.querySelector("#open-keyfile").value.trim() || null,
      });
      el.querySelector("#open-password").value = "";
      el.querySelector("#open-keyfile").value = "";
      window.dispatchEvent(new CustomEvent("kpx:unlocked"));
    } catch (err) {
      const box = el.querySelector("#open-error");
      if (box) {
        box.querySelector("[data-role=msg]").textContent = typeof err === "string" ? err : "Não foi possível abrir o cofre.";
        box.classList.add("show");
      }
    } finally {
      setButtonLoading(btn, false);
    }
  });
  el.querySelector("#open-create-new")?.addEventListener("click", () => createVaultModal());
  el.querySelector("#open-choose-other")?.addEventListener("click", async () => {
    const dir = S.settings?.vaults_dir;
    if (!dir) {
      renderWelcome();
      showScreen("welcome");
      return;
    }
    let files = [];
    try {
      files = await invoke("vault_list", { dir });
    } catch {
      files = [];
    }
    if (!files.length) {
      renderWelcome();
      showScreen("welcome");
      return;
    }
    openModal({
      title: "Escolher cofre",
      bodyHTML: `
        <div style="display:flex;flex-direction:column;gap:4px">
          ${files
            .map(
              (f) => `
            <button type="button" class="vault-menu-item" data-open-vault="${escapeHtml(f.path)}" title="${escapeHtml(f.path)}">
              ${icon("database", "sm")}
              <span class="vm-main"><span class="vm-title">${escapeHtml(f.name)}</span><span class="vm-sub">${escapeHtml(f.path)}</span></span>
              ${f.path === path ? `<span class="vm-check">${icon("check", "sm")}</span>` : ""}
            </button>`
            )
            .join("")}
        </div>`,
      actions: [
        { id: "pick-file", label: "Abrir outro arquivo…", kind: "ghost", icon: "folder" },
        { id: "close", label: "Cancelar", kind: "ghost" },
      ],
      onOpen: (overlay, close) => {
        overlay.querySelectorAll("[data-open-vault]").forEach((btn) =>
          btn.addEventListener("click", () => {
            close("chosen");
            renderOpenScreen(btn.dataset.openVault);
            showScreen("open");
          })
        );
      },
      onClose: (result) => {
        if (result === "pick-file") openVaultModal();
      },
    });
  });
  setTimeout(() => el.querySelector("#open-password")?.focus(), 60);
}

export function renderWelcome() {
  const el = document.getElementById("screen-welcome");
  if (!el) return;
  const last = S.settings?.vaults_dir || S.settings?.last_vault_path;
  el.innerHTML = `
    <div class="screen-inner">
      <div class="welcome-hero">
        <div class="welcome-logo">${logo()}</div>
        <p class="welcome-eyebrow">Local · Offline · KDBX</p>
        <h1>KeyPassXD</h1>
        <p>Seu gerenciador de senhas 100% local, offline e sem contas.<br>Compatível com bancos KDBX do KeePassXC.</p>
        <div class="welcome-actions">
          <button class="btn primary" id="wl-open">${icon("lock-open", "sm")} Abrir cofre</button>
          <button class="btn" id="wl-create">${icon("plus", "sm")} Criar novo cofre</button>
        </div>
        ${last ? `<p class="small dim">Pasta dos cofres: <span class="mono">${escapeHtml(last)}</span></p>` : ""}
      </div>
      <div class="welcome-features">
        <div class="card feature-card">
          <h3>${icon("shield-check", "sm")} Criptografia real</h3>
          <p>Argon2id/Argon2d e AES-KDF, cifras AES-256, ChaCha20 e Twofish, campos protegidos e gravação atômica — via bibliotecas Rust consolidadas.</p>
        </div>
        <div class="card feature-card">
          <h3>${icon("wifi", "sm")} Zero rede</h3>
          <p>Funciona completamente sem internet: sem CDN, sem telemetria, sem servidor, sem verificação de atualizações online.</p>
        </div>
        <div class="card feature-card">
          <h3>${icon("database", "sm")} Compatível com KeePassXC</h3>
          <p>Formato KDBX 3.x/4.x: abra seus bancos atuais (senha e/ou arquivo-chave) e exporte arquivos que o KeePassXC lê.</p>
        </div>
      </div>
    </div>`;
  el.querySelector("#wl-open")?.addEventListener("click", () => openVaultModal());
  el.querySelector("#wl-create")?.addEventListener("click", () => createVaultModal());
}

export function renderLockScreen() {
  const el = document.getElementById("screen-lock");
  if (!el) return;
  el.innerHTML = `
    <div class="auth-card card">
      <div class="auth-head">
        <div class="welcome-logo">${icon("lock")}</div>
        <p class="welcome-eyebrow">KeyPassXD — cofre bloqueado</p>
        <h1>Cofre bloqueado</h1>
        <p>${escapeHtml(S.vault?.path || "")}</p>
      </div>
      <div class="card">
        ${errorBoxHtml("lock-error")}
        <form id="lock-form">
          <div class="field"><label>Senha mestra</label><input class="input" type="password" id="lock-password" autocomplete="current-password" placeholder="Sua senha mestra"></div>
          <div class="field" id="lock-keyfile-wrap" style="display:none">
            <label>Arquivo-chave</label>
            <div class="input-group">
              <input class="input mono" id="lock-keyfile" autocomplete="off" placeholder="Nenhum arquivo-chave">
              <button type="button" class="btn" id="lock-pick-keyfile">${icon("file-key-2", "sm")} Escolher</button>
            </div>
            <p class="hint">Este cofre usa arquivo-chave além da senha mestra. O caminho é lembrado e pré-preenchido: se o arquivo mudou de lugar, selecione-o novamente.</p>
          </div>
          <button class="btn primary block" type="submit" id="lock-submit">${icon("lock-open", "sm")} Desbloquear cofre</button>
        </form>
        <div id="lock-quick-wrap" style="display:none;margin-top:16px">
          <hr class="hr-soft">
          <p class="small muted" style="text-align:center;margin-bottom:10px">ou use o PIN rápido configurado neste dispositivo</p>
          <form id="lock-quick-form">
            <div class="field"><label>PIN rápido</label><input class="input" type="password" id="lock-pin" autocomplete="off" placeholder="Seu PIN"></div>
            <button class="btn block" type="submit" id="lock-quick-submit">${icon("key", "sm")} Desbloquear com PIN</button>
          </form>
        </div>
        <button class="btn ghost block" id="lock-close-vault" style="margin-top:8px">Fechar cofre e voltar ao início</button>
        <p class="small dim" style="margin-top:12px;text-align:center">O botão de Bloquear descarta os dados descriptografados da memória. Senhas nunca são salvas em texto puro.</p>
      </div>
    </div>`;
  // Cofres com 2º fator: revela o campo de arquivo-chave (caminho lembrado
  // pela sessão, não o conteúdo — os bytes são descartados no bloqueio).
  const keyfilePath = S.vault?.keyfile_path;
  if (keyfilePath || S.vault?.keyfile_fingerprint) {
    const wrap = el.querySelector("#lock-keyfile-wrap");
    if (wrap) {
      wrap.style.display = "";
      const input = el.querySelector("#lock-keyfile");
      if (input && !input.value) input.value = keyfilePath || "";
    }
  }
  el.querySelector("#lock-pick-keyfile")?.addEventListener("click", async () => {
    try {
      const p = await pickOpenFile("Arquivo-chave", []);
      if (p) el.querySelector("#lock-keyfile").value = p;
    } catch (err) {
      toastError(err, "Não foi possível abrir o seletor de arquivo");
    }
  });
  el.querySelector("#lock-form")?.addEventListener("submit", async (ev) => {
    ev.preventDefault();
    const btn = el.querySelector("#lock-submit");
    setButtonLoading(btn, true, "Desbloqueando…");
    try {
      S.vault = await invoke("vault_unlock", {
        password: el.querySelector("#lock-password").value,
        keyfilePath: el.querySelector("#lock-keyfile")?.value.trim() || null,
      });
      el.querySelector("#lock-password").value = "";
      window.dispatchEvent(new CustomEvent("kpx:unlocked"));
    } catch (err) {
      const box = el.querySelector("#lock-error");
      if (box) {
        box.querySelector("[data-role=msg]").textContent = typeof err === "string" ? err : "Senha incorreta.";
        box.classList.add("show");
      }
    } finally {
      setButtonLoading(btn, false);
    }
  });
  const showLockError = (msg) => {
    const box = el.querySelector("#lock-error");
    if (box) {
      box.querySelector("[data-role=msg]").textContent = msg;
      box.classList.add("show");
    }
  };
  el.querySelector("#lock-quick-form")?.addEventListener("submit", async (ev) => {
    ev.preventDefault();
    const btn = el.querySelector("#lock-quick-submit");
    setButtonLoading(btn, true, "Desbloqueando…");
    try {
      S.vault = await invoke("quick_unlock_unlock", { pin: el.querySelector("#lock-pin").value });
      el.querySelector("#lock-pin").value = "";
      window.dispatchEvent(new CustomEvent("kpx:unlocked"));
    } catch (err) {
      showLockError(typeof err === "string" ? err : err?.message || "PIN incorreto.");
    } finally {
      setButtonLoading(btn, false);
    }
  });
  invoke("quick_unlock_status")
    .then((on) => {
      if (on) el.querySelector("#lock-quick-wrap").style.display = "";
    })
    .catch(() => {});
  el.querySelector("#lock-close-vault")?.addEventListener("click", async () => {
    try {
      await invoke("vault_close");
    } catch {}
    S.vault = null;
    S.tree = null;
    S.detail = null;
    S.selectedEntryId = null;
    window.dispatchEvent(new CustomEvent("kpx:closed"));
  });
  setTimeout(() => {
    const quickShown = el.querySelector("#lock-quick-wrap")?.style.display !== "none";
    (quickShown ? el.querySelector("#lock-pin") : el.querySelector("#lock-password"))?.focus();
  }, 60);
}

/* --------------------------- Criar cofre ------------------------------ */

export function createVaultModal(opts = {}) {
  const defaultDir = opts.dir || S.settings?.vaults_dir || null;
  const presetPath = opts.defaultPath || "";
  openModal({
    title: "Criar novo cofre",
    wide: true,
    bodyHTML: `
      ${errorBoxHtml()}
      <h4 class="form-section-title">${icon("database", "sm")} Cofre e credenciais</h4>
      <div class="grid-2">
        <div class="field"><label>Nome do cofre *</label><input class="input" id="cv-name" placeholder="Ex.: Cofre principal"></div>
        <div class="field"><label>Salvar em *</label>
          <div class="input-group"><input class="input mono" id="cv-path" value="${escapeHtml(presetPath)}" placeholder="Escolha o local do arquivo .kdbx"><button type="button" class="btn" id="cv-pick-path">${icon("folder", "sm")} Escolher</button></div>
        </div>
        <div class="field"><label>Senha mestra *</label><input class="input" type="password" id="cv-password" autocomplete="new-password" placeholder="Senha forte e única"></div>
        <div class="field"><label>Confirmar senha *</label><input class="input" type="password" id="cv-confirm" autocomplete="new-password"></div>
      </div>
      <div id="cv-strength"></div>
      <div class="field" style="margin-top:8px"><label>Arquivo-chave (opcional, recomendado como segundo fator)</label>
        <div class="input-group"><input class="input mono" id="cv-keyfile" placeholder="Nenhum arquivo-chave"><button type="button" class="btn" id="cv-pick-keyfile">${icon("file-key-2", "sm")} Escolher</button></div>
        <p class="hint">A combinação senha + arquivo-chave só abre com os dois. Guarde a cópia do arquivo-chave em local seguro.</p>
      </div>
      <h4 class="form-section-title">${icon("lock", "sm")} Criptografia do banco</h4>
      <div class="grid-3" id="cv-crypto-grid">
        <div class="field"><label>Derivação de chave (KDF)</label>
          <select class="input" id="cv-kdf">
            <option value="argon2id" selected>Argon2id (recomendado)</option>
            <option value="argon2d">Argon2d</option>
            <option value="aes">AES-KDF (compatibilidade)</option>
          </select>
        </div>
        <div class="field"><label>Cifra do cofre</label>
          <select class="input" id="cv-cipher">
            <option value="aes256" selected>AES-256</option>
            <option value="chacha20">ChaCha20</option>
            <option value="twofish">Twofish</option>
          </select>
        </div>
        <div class="field" id="cv-kdf-params">
          <label>Memória Argon2 (MB)</label><input class="input" type="number" id="cv-memory" value="64" min="8" max="1024">
        </div>
      </div>
      <div class="grid-3" id="cv-kdf-params-2">
        <div class="field"><label>Iterações</label><input class="input" type="number" id="cv-iterations" value="3" min="1" max="50"></div>
        <div class="field"><label>Paralelismo (threads)</label><input class="input" type="number" id="cv-parallelism" value="2" min="1" max="8"></div>
        <div class="field" id="cv-aes-rounds-wrap" style="display:none"><label>Rodadas AES-KDF</label><input class="input" type="number" id="cv-aes-rounds" value="600000" min="1000" step="1000"></div>
      </div>
      <div class="alert">${icon("triangle-alert")}<div><strong>Sem recuperação possível</strong><p>Não existe servidor nem "senha esquecida". Se perder a senha mestra (e o arquivo-chave), o cofre não pode ser aberto por ninguém — nem por nós.</p></div></div>`,
    actions: [
      { id: "cancel", label: "Cancelar", kind: "ghost" },
      {
        id: "ok",
        label: "Criar cofre",
        kind: "primary",
        icon: "database",
        onClick: async (overlay, close) => {
          const q = (s) => overlay.querySelector(s);
          const name = q("#cv-name").value.trim();
          const path = q("#cv-path").value.trim();
          const password = q("#cv-password").value;
          const confirm = q("#cv-confirm").value;
          const keyfile = q("#cv-keyfile").value.trim() || null;
          if (!name) return showFormError(overlay, "Informe um nome para o cofre."), true;
          if (!path) return showFormError(overlay, "Escolha onde salvar o arquivo do cofre."), true;
          if (!path.toLowerCase().endsWith(".kdbx")) return showFormError(overlay, "O arquivo do cofre deve terminar em .kdbx."), true;
          if (!password && !keyfile) return showFormError(overlay, "Informe a senha mestra ou selecione um arquivo-chave."), true;
          if (password !== confirm) return showFormError(overlay, "A confirmação não coincide com a senha mestra."), true;
          try {
            S.vault = await invoke("vault_create", {
              path,
              name,
              password,
              keyfilePath: keyfile,
              kdfKind: q("#cv-kdf").value,
              cipherKind: q("#cv-cipher").value,
              kdfMemoryMb: Number(q("#cv-memory").value || 64),
              kdfIterations: Number(q("#cv-iterations").value || 3),
              kdfParallelism: Number(q("#cv-parallelism").value || 2),
              aesRounds: Number(q("#cv-aes-rounds").value || 600000),
            });
            close("created");
            window.dispatchEvent(new CustomEvent("kpx:unlocked"));
            toast("ok", "Cofre criado", "Guarde a senha mestra em local seguro.");
          } catch (err) {
            showFormError(overlay, typeof err === "string" ? err : "Não foi possível criar o cofre.");
            return true;
          }
        },
      },
    ],
    onOpen: (overlay) => {
      const q = (s) => overlay.querySelector(s);
      let pathTouched = Boolean(presetPath);
      q("#cv-path").addEventListener("input", () => {
        pathTouched = true;
      });
      q("#cv-name").addEventListener("input", () => {
        if (pathTouched || !defaultDir) return;
        const name = q("#cv-name").value.trim();
        q("#cv-path").value = name ? joinVaultPath(defaultDir, `${slugifyVaultName(name)}.kdbx`) : "";
      });
      q("#cv-pick-path").addEventListener("click", async () => {
        const name = q("#cv-name").value.trim() || "cofre";
        const safe = slugifyVaultName(name);
        const p = await pickSaveFile("Salvar cofre", `${safe || "cofre"}.kdbx`, [{ name: "KeePass (KDBX)", extensions: ["kdbx"] }]);
        if (p) {
          pathTouched = true;
          q("#cv-path").value = p;
        }
      });
      q("#cv-pick-keyfile").addEventListener("click", async () => {
        const p = await pickOpenFile("Arquivo-chave", []);
        if (p) q("#cv-keyfile").value = p;
      });
      const kdfSel = q("#cv-kdf");
      const syncKdf = () => {
        const isAes = kdfSel.value === "aes";
        q("#cv-kdf-params").style.display = isAes ? "none" : "";
        q("#cv-aes-rounds-wrap").style.display = isAes ? "" : "none";
        q("#cv-iterations").closest(".field").style.display = isAes ? "none" : "";
        q("#cv-parallelism").closest(".field").style.display = isAes ? "none" : "";
      };
      kdfSel.addEventListener("change", syncKdf);
      syncKdf();
      let debounce = null;
      q("#cv-password").addEventListener("input", (e) => {
        clearTimeout(debounce);
        debounce = setTimeout(async () => {
          const host = q("#cv-strength");
          if (!e.target.value) {
            host.innerHTML = "";
            return;
          }
          try {
            const s = await invoke("password_strength", { password: e.target.value });
            host.innerHTML = strengthHtml(s);
          } catch {}
        }, 300);
      });
    },
  });
}

/* ---------------------------- Abrir cofre ----------------------------- */

export async function openVaultModal(opts = {}) {
  const presetPath = opts.path || "";
  const initialPath = presetPath || S.settings?.last_vault_path || "";
  openModal({
    title: opts.title || "Abrir cofre",
    bodyHTML: `
      ${errorBoxHtml()}
      <div class="field"><label>Arquivo do cofre (.kdbx) *</label>
        <div class="input-group"><input class="input mono" id="op-path" value="${escapeHtml(initialPath)}" placeholder="Selecione o arquivo .kdbx"><button type="button" class="btn" id="op-pick">${icon("folder", "sm")} Escolher</button></div>
      </div>
      <div class="field"><label>Senha mestra</label><input class="input" type="password" id="op-password" autocomplete="current-password" placeholder="Senha do cofre"></div>
      <div class="field"><label>Arquivo-chave (opcional)</label>
        <div class="input-group"><input class="input mono" id="op-keyfile" placeholder="Nenhum arquivo-chave"><button type="button" class="btn" id="op-pick-keyfile">${icon("file-key-2", "sm")} Escolher</button></div>
      </div>
      <p class="hint dim">Bancos do KeePassXC (KDBX 3.x e 4.x) abrem diretamente. Em caso de erro de autenticação, nada é revelado sobre qual credencial falhou.</p>`,
    actions: [
      { id: "cancel", label: "Cancelar", kind: "ghost" },
      {
        id: "ok",
        label: "Abrir cofre",
        kind: "primary",
        icon: "lock-open",
        onClick: async (overlay, close) => {
          const q = (s) => overlay.querySelector(s);
          const path = q("#op-path").value.trim();
          if (!path) {
            showFormError(overlay, "Selecione o arquivo do cofre.");
            return true;
          }
          const btn = overlay.querySelector('[data-action="ok"]');
          setButtonLoading(btn, true, "Abrindo cofre…");
          try {
            S.vault = await invoke("vault_open", {
              path,
              password: q("#op-password").value,
              keyfilePath: q("#op-keyfile").value.trim() || null,
            });
            close("opened");
            window.dispatchEvent(new CustomEvent("kpx:unlocked"));
          } catch (err) {
            showFormError(overlay, typeof err === "string" ? err : "Não foi possível abrir o cofre.");
            return true;
          } finally {
            setButtonLoading(btn, false);
          }
        },
      },
    ],
    onOpen: (overlay) => {
      const q = (s) => overlay.querySelector(s);
      // Cofre lembrado que usa arquivo-chave: pré-preenche o caminho (nunca o
      // conteúdo) sempre que o campo do cofre aponta para o último aberto.
      const syncKeyfile = () => {
        const kf = q("#op-keyfile");
        if (!kf || kf.value) return;
        if (
          S.settings?.last_keyfile_path &&
          S.settings?.last_vault_path &&
          q("#op-path").value.trim() === S.settings.last_vault_path
        ) {
          kf.value = S.settings.last_keyfile_path;
        }
      };
      syncKeyfile();
      q("#op-path").addEventListener("input", syncKeyfile);
      q("#op-pick").addEventListener("click", async () => {
        const p = await pickOpenFile("Abrir cofre", [{ name: "KeePass (KDBX)", extensions: ["kdbx", "kdbx3", "kdbx4"] }]);
        if (p) {
          q("#op-path").value = p;
          syncKeyfile();
        }
      });
      q("#op-pick-keyfile").addEventListener("click", async () => {
        const p = await pickOpenFile("Arquivo-chave", []);
        if (p) q("#op-keyfile").value = p;
      });
      if (presetPath) {
        setTimeout(() => q("#op-password")?.focus(), 60);
      }
    },
  });
}
