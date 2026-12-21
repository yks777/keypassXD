/* Gerador de senhas: aleatórias, pronunciáveis e passphrases.
   Toda a aleatoriedade vem do backend Rust (fonte do sistema operacional). */

import { S, invoke, escapeHtml, copyText, collectEntries } from "./api.js";
import { icon } from "./icons.js";
import { toast, toastError, strengthHtml, setButtonLoading } from "./ui.js";
import { openEntryEditor } from "./vault.js";

let mode = "password";
let current = "";
let masked = false;

export async function renderGenerator(container) {
  container.innerHTML = `
    <div class="content-inner">
      <div class="page-head">
        <div>
          <h1 class="page-title">Gerador de senhas</h1>
          <p class="page-sub">Senhas geradas com fonte criptográfica de aleatoriedade do sistema operacional. Nada é enviado para fora do dispositivo.</p>
        </div>
      </div>

      <div class="tabs" role="tablist">
        <button class="tab ${mode === "password" ? "active" : ""}" data-mode="password">${icon("dices", "sm")} Senha aleatória</button>
        <button class="tab ${mode === "pronounceable" ? "active" : ""}" data-mode="pronounceable">${icon("case-sensitive", "sm")} Pronunciável</button>
        <button class="tab ${mode === "passphrase" ? "active" : ""}" data-mode="passphrase">${icon("scroll-text", "sm")} Passphrase</button>
      </div>

      <div class="grid-2 gen-grid" style="align-items:start">
        <div class="card" id="gen-options"></div>
        <div class="gen-side">
          <div class="generator-output card">
            <div class="gen-head"><span>Saída</span><span>Backend Rust · CSPRNG do sistema</span></div>
            <div class="gen-value" id="gen-value">—</div>
            <div id="gen-strength"></div>
            <div class="gen-meta" id="gen-meta"></div>
            <div class="row" style="justify-content:center;margin-top:18px;flex-wrap:wrap">
              <button class="btn primary" id="gen-regenerate">${icon("refresh-cw", "sm")} Gerar nova</button>
              <button class="btn icon-only" id="gen-eye" title="Mostrar/ocultar senha gerada">${icon("eye")}</button>
              <button class="btn" id="gen-copy" disabled>${icon("copy", "sm")} Copiar</button>
            </div>
          </div>

          <div class="card">
            <h2 class="section-title" style="margin-top:0">${icon("key-round", "sm")} Usar em uma entrada</h2>
            <p class="small muted" style="margin-bottom:12px">Aplica a senha gerada à entrada escolhida (a versão anterior fica no histórico da entrada).</p>
            <div class="row wrap">
              <select class="input" id="gen-target-entry" style="flex:1;min-width:200px"></select>
              <button class="btn" id="gen-apply" disabled>${icon("check", "sm")} Aplicar senha</button>
            </div>
            <div class="row" style="margin-top:12px">
              <button class="btn sm" id="gen-new-entry">${icon("plus", "sm")} Nova entrada com esta senha</button>
            </div>
          </div>

          <div class="card" id="gen-history-card">
            <div class="row between">
              <h2 class="section-title" style="margin:0">${icon("history", "sm")} Histórico temporário</h2>
              <button class="btn sm ghost" id="gen-history-clear">${icon("eraser", "sm")} Limpar</button>
            </div>
            <p class="small dim" style="margin:8px 0 12px">Mantido apenas em memória e apagado ao bloquear o cofre. ${S.settings?.generator_history ? "" : "<strong>Desativado nas configurações.</strong>"}</p>
            <div id="gen-history-list"></div>
          </div>
        </div>
      </div>
    </div>`;

  container.querySelectorAll("[data-mode]").forEach((tab) =>
    tab.addEventListener("click", () => {
      mode = tab.dataset.mode;
      renderGenerator(container);
    })
  );
  renderOptions(container);
  await fillEntryTargets(container);
  renderHistory(container);
  await generate(container);
}

function renderOptions(container) {
  const host = container.querySelector("#gen-options");
  if (!host) return;
  if (mode === "password") {
    host.innerHTML = `
      <h2 class="section-title" style="margin-top:0">Senha aleatória</h2>
      <div class="field"><label>Comprimento: <span class="mono" id="opt-len-value">20</span></label>
        <input type="range" id="opt-length" min="4" max="128" value="20">
        <div class="row between small dim"><span>4</span><span>128</span></div></div>
      ${[
        ["opt-upper", "Maiúsculas (A–Z)", true],
        ["opt-lower", "Minúsculas (a–z)", true],
        ["opt-digits", "Números (0–9)", true],
        ["opt-special", "Símbolos (!@#$…)", true],
        ["opt-ambig", "Excluir ambíguos (I, l, 1, O, 0)", false],
      ]
        .map(([id, label, checked]) => `<label class="switch-row" style="padding:8px 0;cursor:pointer"><span class="sw-text"><strong style="font-weight:500;font-size:13.5px">${label}</strong></span><input type="checkbox" id="${id}" ${checked ? "checked" : ""}></label>`)
        .join("")}
      <div class="field"><label>Caracteres personalizados (opcional)</label>
        <input class="input mono" id="opt-custom" placeholder="Ex.: €£¥">
        <p class="hint">Incluídos no conjunto sorteável; ao menos um deles é garantido quando preenchido.</p></div>`;
    const len = host.querySelector("#opt-length");
    len.addEventListener("input", () => host.querySelector("#opt-len-value").textContent = len.value);
  } else if (mode === "pronounceable") {
    host.innerHTML = `
      <h2 class="section-title" style="margin-top:0">Senha pronunciável</h2>
      <div class="field"><label>Comprimento aproximado: <span class="mono" id="opt-len-value">12</span></label>
        <input type="range" id="opt-pron-length" min="6" max="48" value="12">
        <div class="row between small dim"><span>6</span><span>48</span></div></div>
      <label class="switch-row" style="padding:8px 0;cursor:pointer"><span class="sw-text"><strong style="font-weight:500;font-size:13.5px">Capitalizar a primeira letra</strong></span><input type="checkbox" id="opt-pron-cap" checked></label>
      <label class="switch-row" style="padding:8px 0;cursor:pointer"><span class="sw-text"><strong style="font-weight:500;font-size:13.5px">Acrescentar um dígito ao final</strong></span><input type="checkbox" id="opt-pron-digit" checked></label>
      <p class="hint dim">Gerada por sílabas (consoante + vogal), mais fácil de lembrar e digitar — ainda assim avalie a força estimada.</p>`;
    const len = host.querySelector("#opt-pron-length");
    len.addEventListener("input", () => host.querySelector("#opt-len-value").textContent = len.value);
  } else {
    host.innerHTML = `
      <h2 class="section-title" style="margin-top:0">Passphrase</h2>
      <div class="field"><label>Quantidade de palavras: <span class="mono" id="opt-len-value">5</span></label>
        <input type="range" id="opt-words" min="3" max="10" value="5">
        <div class="row between small dim"><span>3</span><span>10</span></div></div>
      <div class="field"><label>Separador</label><input class="input mono" id="opt-sep" value="-" maxlength="3"></div>
      <label class="switch-row" style="padding:8px 0;cursor:pointer"><span class="sw-text"><strong style="font-weight:500;font-size:13.5px">Capitalizar cada palavra</strong></span><input type="checkbox" id="opt-pp-cap"></label>
      <label class="switch-row" style="padding:8px 0;cursor:pointer"><span class="sw-text"><strong style="font-weight:500;font-size:13.5px">Acrescentar número</strong></span><input type="checkbox" id="opt-pp-num" checked></label>
      <label class="switch-row" style="padding:8px 0;cursor:pointer"><span class="sw-text"><strong style="font-weight:500;font-size:13.5px">Acrescentar símbolo</strong></span><input type="checkbox" id="opt-pp-sym" checked></label>
      <p class="hint dim">Palavras da EFF Large Wordlist (inclusa localmente), escolhidas por sorteio criptográfico.</p>`;
    const len = host.querySelector("#opt-words");
    len.addEventListener("input", () => host.querySelector("#opt-len-value").textContent = len.value);
  }

  for (const input of host.querySelectorAll("input, select")) {
    input.addEventListener("change", () => generate(container));
  }
  container.querySelector("#gen-regenerate")?.addEventListener("click", () => generate(container));
  container.querySelector("#gen-copy")?.addEventListener("click", async () => {
    if (!current) return;
    await copyText(current);
    toast("ok", "Senha copiada");
  });
  container.querySelector("#gen-eye")?.addEventListener("click", (e) => {
    masked = !masked;
    const valueEl = container.querySelector("#gen-value");
    if (valueEl) valueEl.textContent = masked && current ? "•".repeat(Math.min(24, current.length)) : current || "—";
    e.currentTarget.innerHTML = icon(masked ? "eye-off" : "eye");
  });
  container.querySelector("#gen-apply")?.addEventListener("click", async (e) => {
    const id = container.querySelector("#gen-target-entry").value;
    if (!id || !current) return;
    setButtonLoading(e.currentTarget, true, "Aplicando…");
    try {
      const detail = await invoke("entry_detail", { entryId: id });
      const currentOtp = await invoke("entry_otp", { entryId: id });
      await invoke("entry_update", {
        entryId: id,
        input: {
          groupId: detail.group_id,
          title: detail.title,
          username: detail.username,
          password: current,
          url: detail.url,
          notes: detail.notes,
          tags: (detail.tags || []).join(", "),
          entryType: detail.entry_type,
          favorite: detail.favorite,
          expires: detail.times.expires,
          expiry: detail.times.expiry,
          iconBuiltin: detail.icon_builtin,
          otp: currentOtp || "",
          fields: detail.fields || [],
          customData: detail.custom_data || [],
        },
      });
      S.tree = await invoke("entries_tree");
      toast("ok", "Senha aplicada com a versão anterior preservada no histórico");
    } catch (err) {
      toastError(err, "Não foi possível aplicar a senha");
    } finally {
      setButtonLoading(e.currentTarget, false);
    }
  });
  container.querySelector("#gen-new-entry")?.addEventListener("click", async () => {
    window.dispatchEvent(new CustomEvent("kpx:navigate", { detail: { page: "vault" } }));
    setTimeout(async () => {
      await openEntryEditor(null);
      const inp = document.querySelector("#ed-password");
      if (inp && current) {
        inp.value = current;
        inp.dispatchEvent(new Event("input", { bubbles: true }));
      }
    }, 180);
  });
  container.querySelector("#gen-history-clear")?.addEventListener("click", () => {
    S.genHistory = [];
    renderHistory(container);
  });
}

async function fillEntryTargets(container) {
  const select = container.querySelector("#gen-target-entry");
  if (!select) return;
  try {
    if (!S.tree) S.tree = await invoke("entries_tree");
    const entries = collectEntries(S.tree).sort((a, b) => a.title.localeCompare(b.title));
    select.innerHTML = entries.length
      ? entries.map((e) => `<option value="${e.id}">${escapeHtml(e.title || "(sem título)")} — ${escapeHtml(e.username || "")}</option>`).join("")
      : `<option value="">Nenhuma entrada no cofre</option>`;
    select.disabled = !entries.length;
    const apply = container.querySelector("#gen-apply");
    if (apply) apply.disabled = !entries.length;
  } catch {
    select.innerHTML = `<option value="">Indisponível</option>`;
  }
}

function renderHistory(container) {
  const host = container.querySelector("#gen-history-list");
  const card = container.querySelector("#gen-history-card");
  if (!host) return;
  if (!S.settings?.generator_history) {
    if (card) card.style.display = "none";
    return;
  }
  if (!S.genHistory.length) {
    host.innerHTML = `<p class="small dim">Nenhuma senha gerada nesta sessão.</p>`;
    return;
  }
  host.innerHTML = S.genHistory
    .map(
      (g, i) => `
    <div class="gen-history-row">
      ${icon(g.kind === "passphrase" ? "scroll-text" : "dices")}
      <span class="r-main mono" style="overflow:hidden;text-overflow:ellipsis;white-space:nowrap">${escapeHtml(g.value)}</span>
      <span class="small dim">${new Date(g.at).toLocaleTimeString("pt-BR")}</span>
      <button class="icon-btn" data-gen-use="${i}" title="Copiar">${icon("copy")}</button>
    </div>`
    )
    .join("");
  host.querySelectorAll("[data-gen-use]").forEach((btn) =>
    btn.addEventListener("click", async () => {
      const g = S.genHistory[Number(btn.dataset.genUse)];
      if (g) {
        await copyText(g.value);
        toast("ok", "Copiado do histórico");
      }
    })
  );
}

async function generate(container) {
  const host = container.querySelector("#gen-options");
  const valueEl = container.querySelector("#gen-value");
  const strengthEl = container.querySelector("#gen-strength");
  const metaEl = container.querySelector("#gen-meta");
  const copyBtn = container.querySelector("#gen-copy");
  const applyBtn = container.querySelector("#gen-apply");
  if (!host || !valueEl) return;
  try {
    if (mode === "password") {
      current = await invoke("generator_password", {
        options: {
          length: Number(host.querySelector("#opt-length")?.value || 20),
          uppercase: host.querySelector("#opt-upper")?.checked ?? true,
          lowercase: host.querySelector("#opt-lower")?.checked ?? true,
          digits: host.querySelector("#opt-digits")?.checked ?? true,
          special: host.querySelector("#opt-special")?.checked ?? true,
          excludeAmbiguous: host.querySelector("#opt-ambig")?.checked ?? false,
          customChars: host.querySelector("#opt-custom")?.value || "",
        },
      });
    } else if (mode === "pronounceable") {
      current = await invoke("generator_pronounceable", {
        options: {
          length: Number(host.querySelector("#opt-pron-length")?.value || 12),
          capitalize: host.querySelector("#opt-pron-cap")?.checked ?? true,
          appendDigit: host.querySelector("#opt-pron-digit")?.checked ?? true,
        },
      });
    } else {
      current = await invoke("generator_passphrase", {
        options: {
          words: Number(host.querySelector("#opt-words")?.value || 5),
          separator: host.querySelector("#opt-sep")?.value || "-",
          capitalize: host.querySelector("#opt-pp-cap")?.checked ?? false,
          appendNumber: host.querySelector("#opt-pp-num")?.checked ?? true,
          appendSymbol: host.querySelector("#opt-pp-sym")?.checked ?? true,
        },
      });
    }
  } catch (err) {
    toastError(err, "Não foi possível gerar");
    return;
  }
  valueEl.textContent = masked && current ? "•".repeat(Math.min(24, current.length)) : current;
  if (copyBtn) copyBtn.disabled = false;
  if (applyBtn && container.querySelector("#gen-target-entry")?.value) applyBtn.disabled = false;

  let strength = null;
  try {
    strength = await invoke("password_strength", { password: current });
  } catch {}
  if (strengthEl) strengthEl.innerHTML = strengthHtml(strength);
  if (metaEl && strength) {
    metaEl.innerHTML = `<div class="gen-meta-grid"><div class="gen-meta-cell"><span class="gmk">Comprimento</span><span class="gmv">${strength.length} caracteres</span></div><div class="gen-meta-cell"><span class="gmk">Entropia</span><span class="gmv">${Math.round(strength.entropy_bits)} bits</span></div><div class="gen-meta-cell"><span class="gmk">Classes</span><span class="gmv">${escapeHtml((strength.classes || []).join(", ") || "—")}</span></div></div>`;
  }
  if (S.settings?.generator_history) {
    S.genHistory.unshift({ value: current, at: Date.now(), kind: mode });
    S.genHistory = S.genHistory.slice(0, 20);
    renderHistory(container);
  }
}
