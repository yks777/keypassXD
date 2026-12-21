/* Dock flutuante auto-ocultável.
   A zona de ativação são os últimos 80px da janela, detectada via pointermove
   (nenhum elemento cobre a tela: cliques na faixa inferior nunca são bloqueados).
   Saiu da zona e do dock -> oculta após 400ms. Teclado: focar o trigger ou
   qualquer item do dock mostra o dock. */

(() => {
  const dock = document.getElementById("dock");
  const trigger = document.getElementById("dock-trigger");
  if (!dock) return;

  const ZONE = 80;
  const HIDE_DELAY = 400;
  let hideTimer = 0;

  const clearHide = () => {
    if (hideTimer) {
      clearTimeout(hideTimer);
      hideTimer = 0;
    }
  };

  const show = () => {
    clearHide();
    dock.classList.add("is-visible");
    dock.setAttribute("aria-hidden", "false");
  };

  const hide = () => {
    clearHide();
    hideTimer = window.setTimeout(() => {
      dock.classList.remove("is-visible");
      dock.setAttribute("aria-hidden", "true");
    }, HIDE_DELAY);
  };

  const inZone = (clientY) => clientY >= window.innerHeight - ZONE;
  const overDockOrZone = (e) =>
    inZone(e.clientY) || !!e.target?.closest?.("#dock");

  window.addEventListener(
    "pointermove",
    (e) => {
      if (e.pointerType !== "mouse") return;
      if (overDockOrZone(e)) show();
      else hide();
    },
    { passive: true }
  );

  dock.addEventListener("mouseenter", show);
  dock.addEventListener("mouseleave", (e) => {
    if (!inZone(e.clientY)) hide();
  });

  // Teclado: trigger focável (pointer-events:none) e itens do dock.
  trigger?.addEventListener("focus", show);
  trigger?.addEventListener("blur", () => {
    if (!dock.contains(document.activeElement)) hide();
  });
  dock.addEventListener("focusin", show);
  dock.addEventListener("focusout", (event) => {
    if (!dock.contains(event.relatedTarget)) hide();
  });

  window.addEventListener("blur", hide);
})();
