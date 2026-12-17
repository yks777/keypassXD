import { createPortal } from "react-dom";
import { Check, CircleAlert, CircleCheck, Info, X, type LucideIcon } from "lucide-react";
import { cn } from "../../lib/utils";
import { useApp } from "../../store/AppContext";
import type { ToastVariant } from "../../types";

const ICONS: Record<ToastVariant, { icon: LucideIcon; className: string }> = {
  default: { icon: Check, className: "text-secondary" },
  success: { icon: CircleCheck, className: "text-ok" },
  error: { icon: CircleAlert, className: "text-danger" },
  info: { icon: Info, className: "text-secondary" },
};

export function Toaster() {
  const { toasts, dismissToast } = useApp();
  if (toasts.length === 0) return null;
  return createPortal(
    <div className="pointer-events-none fixed bottom-[18px] right-[18px] z-[120] flex flex-col items-end gap-2" aria-live="polite">
      {toasts.map((t) => {
        const { icon: Icon, className } = ICONS[t.variant];
        return (
          <div
            key={t.id}
            role="status"
            className="pointer-events-auto flex max-w-[360px] animate-toast-in items-center gap-[9px] rounded-lg border border-border-strong bg-elevated py-2.5 pl-3.5 pr-2 text-[var(--text-sm)] text-primary shadow-[var(--shadow)]"
          >
            <Icon size={15} className={cn("shrink-0", className)} />
            <span className="min-w-0 flex-1">{t.title}</span>
            {t.description && <span className="text-muted">{t.description}</span>}
            {t.action && (
              <button
                type="button"
                onClick={() => {
                  t.action?.onClick();
                  dismissToast(t.id);
                }}
                className="rounded px-1.5 py-0.5 text-[var(--text-xs)] font-medium text-primary underline decoration-border underline-offset-4 transition-colors hover:decoration-primary"
              >
                {t.action.label}
              </button>
            )}
            <button
              type="button"
              aria-label="Dismiss"
              onClick={() => dismissToast(t.id)}
              className="inline-flex h-6 w-6 shrink-0 items-center justify-center rounded-md text-muted transition-colors hover:bg-hover hover:text-primary"
            >
              <X size={14} />
            </button>
          </div>
        );
      })}
    </div>,
    document.body,
  );
}