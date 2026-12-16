/* Componentes de interface: toasts, modais, confirmações e medidor de força. */

import { escapeHtml } from "./api.js";
import { icon } from "./icons.js";

let modalStack = [];

export function toast(kind, title, message = "") {
  const host = document.getElementById("toasts");
  if (!host) return;
  const icons = { ok: "check-circle-2", err: "circle-alert", info: "info", warn: "triangle-alert" };
  const el = document.createElement("div");
  el.className = "toast";
  el.innerHTML = `${icon(icons[kind] || "info")}<div><strong>${escapeHtml(title)}</strong>${
    message ? `<p>${escapeHtml(message)}</p>` : ""
  }</div>`;
  host.appendChild(el);
  setTimeout(() => {
    el.style.opacity = "0";
    el.style.transform = "translateX(12px)";
    el.style.transition = "opacity 200ms ease, transform 200ms ease";
    setTimeout(() => el.remove(), 220);
  }, 4200);
}

export function toastError(err, title = "Algo não saiu como esperado") {
  const msg = typeof err === "string" ? err : err?.message || String(err);
  toast("err", title, msg);
}

/**
 * Abre um modal genérico.
 * opts: { title, bodyHTML, actions:[{id,label,kind,icon,onClick}], wide, onOpen, dismissable }
 * O onClick recebe (modalEl, close) e pode retornar false para não fechar.
 */
export function openModal(opts) {
  const overlay = document.createElement("div");
  overlay.className = "modal-overlay";
  const actions = opts.actions || [{ id: "close", label: "Fechar", kind: "ghost" }];
  overlay.innerHTML = `
    <div class="modal ${opts.wide ? "wide" : ""}" role="dialog" aria-modal="true" aria-label="${escapeHtml(opts.title)}">
      <div class="modal-head">
        <h2>${escapeHtml(opts.title)}</h2>
        ${opts.dismissable === false ? "" : `<button class="icon-btn" data-close aria-label="Fechar">${icon("x")}</button>`}
      </div>
      <div class="modal-body">${opts.bodyHTML || ""}</div>
      <div class="modal-foot">
        ${actions
          .map(
            (a) =>
              `<button class="btn ${a.kind || ""}" data-action="${escapeHtml(a.id)}">${a.icon ? icon(a.icon, "sm") : ""}${escapeHtml(a.label)}</button>`
          )
          .join("")}
      </div>
    </div>`;
  document.body.appendChild(overlay);
  const entry = { overlay, opts, closed: false };
  modalStack.push(entry);

  const previouslyFocused = document.activeElement;
  const close = (result) => {
    if (entry.closed) return;
    entry.closed = true;
    modalStack = modalStack.filter((m) => m !== entry);
    overlay.remove();
    document.removeEventListener("keydown", onKey, true);
    if (previouslyFocused && document.contains(previouslyFocused)) {
      previouslyFocused.focus?.();
    }
    if (opts.onClose) opts.onClose(result);
  };
  entry.close = close;

  const onKey = (e) => {
    if (e.key === "Escape" && opts.dismissable !== false) {
      e.preventDefault();
      close(undefined);
      return;
    }
    // Trap de foco: Tab circula apenas dentro do modal (topo da pilha).
    if (e.key === "Tab" && modalStack[modalStack.length - 1] === entry) {
      const focusable = [...overlay.querySelectorAll(
        'button:not([disabled]), input:not([disabled]):not([type=hidden]), select:not([disabled]), textarea:not([disabled]), a[href], [tabindex]:not([tabindex="-1"])'
      )].filter((el) => el.offsetParent !== null || el === document.activeElement);
      if (!focusable.length) return;
      const first = focusable[0];
      const last = focusable[focusable.length - 1];
      if (e.shiftKey && document.activeElement === first) {
        e.preventDefault();
        last.focus();
      } else if (!e.shiftKey && document.activeElement === last) {
        e.preventDefault();
        first.focus();
      }
    }
  };
  document.addEventListener("keydown", onKey, true);

  overlay.querySelector("[data-close]")?.addEventListener("click", () => close(undefined));
  overlay.addEventListener("mousedown", (e) => {
    if (e.target === overlay && opts.dismissable !== false) close(undefined);
  });
  for (const btn of overlay.querySelectorAll("[data-action]")) {
    btn.addEventListener("click", async () => {
      const action = actions.find((a) => a.id === btn.dataset.action);
      if (!action) return close(undefined);
      if (action.onClick) {
        const keepOpen = await action.onClick(overlay, close);
        if (keepOpen === false) return;
        if (keepOpen === true) return;
      }
      close(action.id);
    });
  }

  if (opts.onOpen) opts.onOpen(overlay, close);
  const firstInput = overlay.querySelector("input:not([type=hidden]), select, textarea");
  setTimeout(() => (firstInput || overlay.querySelector(".modal-foot .btn"))?.focus(), 30);
  return entry;
}

export function closeTopModal(result) {
  const top = modalStack[modalStack.length - 1];
  if (top && top.opts.dismissable !== false) top.close(result);
}

export function hasOpenModal() {
  return modalStack.length > 0;
}

export function errorBoxHtml(id = "form-error") {
  return `<div class="form-error" id="${id}">${icon("circle-alert")}<div data-role="msg"></div></div>`;
}

export function showFormError(overlay, message) {
  const box = overlay.querySelector(".form-error");
  if (!box) return;
  box.querySelector("[data-role=msg]").textContent = message;
  box.classList.add("show");
}

export async function confirmDialog({ title, message, confirmLabel = "Confirmar", danger = false, iconName = "triangle-alert", extraHtml = "", requireCheck = null }) {
  return new Promise((resolve) => {
    const m = openModal({
      title,
      bodyHTML: `
        <div class="row" style="align-items:flex-start">
          <span class="detail-icon" style="width:42px;height:42px">${icon(iconName, "lg")}</span>
          <div style="flex:1">
            <p style="color:var(--text-2);font-size:13.5px;line-height:1.6">${message}</p>
            ${extraHtml}
            ${requireCheck ? `<label class="row" style="margin-top:14px;cursor:pointer"><input type="checkbox" id="confirm-check"> <span>${escapeHtml(requireCheck)}</span></label>` : ""}
          </div>
        </div>`,
      actions: [
        { id: "cancel", label: "Cancelar", kind: "ghost", onClick: (_el, close) => close(false) },
        {
          id: "ok",
          label: confirmLabel,
          kind: danger ? "danger" : "primary",
          icon: danger ? "trash-2" : "check",
          onClick: (el, close) => {
            if (requireCheck && !el.querySelector("#confirm-check")?.checked) {
              toast("warn", "Confirmação necessária", "Marque a caixa de confirmação para continuar.");
              return true;
            }
            close(true);
          },
        },
      ],
      onClose: (result) => resolve(result === true),
    });
    m.overlay.title = title;
  });
}

const STRENGTH_LABELS = ["Muito fraca", "Fraca", "Moderada", "Forte", "Excelente"];

export function strengthHtml(strength) {
  if (!strength) return "";
  const pct = [8, 28, 52, 76, 100][strength.score] ?? 8;
  return `
    <div style="margin-top:10px">
      <div class="meter"><div style="width:${pct}%"></div></div>
      <div class="meter-labels"><span>${STRENGTH_LABELS[strength.score] || ""}</span><span>${Math.round(strength.entropy_bits)} bits de entropia · ${strength.length} caracteres</span></div>
      ${(strength.warnings || []).map((w) => `<p class="small dim" style="margin-top:4px">${icon("triangle-alert", "sm")} ${escapeHtml(w)}</p>`).join("")}
    </div>`;
}

export function setButtonLoading(btn, loading, label) {
  if (!btn) return;
  if (loading) {
    btn.dataset.orig = btn.innerHTML;
    btn.disabled = true;
    btn.innerHTML = `<span class="spinner"></span>${escapeHtml(label || "Processando…")}`;
  } else {
    btn.disabled = false;
    if (btn.dataset.orig) btn.innerHTML = btn.dataset.orig;
  }
}

export function bytesLabel(n) {
  if (n == null) return "—";
  if (n < 1024) return `${n} B`;
  if (n < 1024 * 1024) return `${(n / 1024).toFixed(1)} KB`;
  return `${(n / (1024 * 1024)).toFixed(1)} MB`;
}
