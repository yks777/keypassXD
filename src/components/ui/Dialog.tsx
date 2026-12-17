import type { ReactNode } from "react";
import { createPortal } from "react-dom";
import { X, type LucideIcon } from "lucide-react";
import { cn } from "../../lib/utils";
import { useEscape } from "../../hooks/useDismiss";
import { Button } from "./Button";
import { IconButton } from "./IconButton";

const SIZES = {
  sm: "max-w-[420px]",
  md: "max-w-[480px]",
  lg: "max-w-[640px]",
};

export interface DialogProps {
  open: boolean;
  onClose: () => void;
  title: string;
  description?: string;
  children: ReactNode;
  footer?: ReactNode;
  size?: keyof typeof SIZES;
}

const OVERLAY = "fixed inset-0 z-[100] grid place-items-center p-6";

export function Dialog({ open, onClose, title, description, children, footer, size = "md" }: DialogProps) {
  useEscape(onClose, open);
  if (!open) return null;
  return createPortal(
    <div className={OVERLAY}>
      <div className="absolute inset-0 animate-fade-in bg-[var(--overlay)]" onClick={onClose} />
      <div
        role="dialog"
        aria-modal="true"
        aria-label={title}
        className={cn(
          "relative max-h-[calc(100vh-64px)] w-full animate-scale-in overflow-auto rounded-xl border border-border-strong bg-surface shadow-[var(--shadow)]",
          SIZES[size],
        )}
      >
        <header className="flex items-center justify-between gap-4 px-[18px] pb-3 pt-4">
          <div className="min-w-0">
            <h2 className="text-[15px] font-semibold leading-5">{title}</h2>
            {description && <p className="mt-1 text-[12.5px] leading-5 text-muted">{description}</p>}
          </div>
          <IconButton label="Close" icon={X} size="sm" onClick={onClose} className="-mr-1.5 -mt-1" />
        </header>
        <div className="flex flex-col gap-3 px-[18px] pb-1.5 text-[13px] leading-[1.5] text-secondary">{children}</div>
        {footer && <footer className="flex justify-end gap-2 px-[18px] pb-4 pt-3.5">{footer}</footer>}
      </div>
    </div>,
    document.body,
  );
}

export function ConfirmDialog({
  open,
  onClose,
  onConfirm,
  title,
  description,
  confirmLabel = "Confirm",
  cancelLabel = "Cancel",
  variant = "danger",
  icon = X,
  children,
}: {
  open: boolean;
  onClose: () => void;
  onConfirm: () => void;
  title: string;
  description?: string;
  confirmLabel?: string;
  cancelLabel?: string;
  variant?: "danger" | "primary";
  icon?: LucideIcon;
  children?: ReactNode;
}) {
  useEscape(onClose, open);
  if (!open) return null;
  const Icon = icon;
  return createPortal(
    <div className={OVERLAY}>
      <div className="absolute inset-0 animate-fade-in bg-[var(--overlay)]" onClick={onClose} />
      <div
        role="alertdialog"
        aria-modal="true"
        aria-label={title}
        className="relative w-full max-w-[440px] animate-scale-in rounded-xl border border-border-strong bg-surface shadow-[var(--shadow)]"
      >
        <div className="flex gap-3 px-[18px] pb-1 pt-4">
          <span
            className={cn(
              "grid h-10 w-10 shrink-0 place-items-center rounded-[9px]",
              variant === "danger" ? "bg-danger-dim text-danger" : "bg-hover text-primary",
            )}
          >
            <Icon size={18} />
          </span>
          <div className="min-w-0 pt-0.5">
            <h2 className="text-[13px] font-medium text-primary">{title}</h2>
            <p className="mt-1 text-[13px] leading-[1.5] text-secondary">{description}</p>
            {children}
          </div>
        </div>
        <footer className="flex justify-end gap-2 px-[18px] pb-4 pt-3.5">
          <Button variant="ghost" onClick={onClose}>
            {cancelLabel}
          </Button>
          <Button variant={variant === "danger" ? "danger" : "primary"} onClick={onConfirm} autoFocus>
            {confirmLabel}
          </Button>
        </footer>
      </div>
    </div>,
    document.body,
  );
}