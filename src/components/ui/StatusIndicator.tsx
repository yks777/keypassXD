import type { ReactNode } from "react";
import { cn } from "../../lib/utils";

export type StatusState = "ok" | "warning" | "danger" | "neutral" | "muted";

const DOT: Record<StatusState, string> = {
  ok: "bg-ok",
  warning: "bg-warning",
  danger: "bg-danger",
  neutral: "bg-secondary",
  muted: "bg-disabled",
};

/** 7px semantic dot — the only place color is used at full strength. */
export function Dot({ state, pulse, className }: { state: StatusState; pulse?: boolean; className?: string }) {
  return (
    <span className={cn("relative inline-flex h-[7px] w-[7px] shrink-0", className)}>
      {pulse && <span className={cn("absolute inline-flex h-full w-full animate-ping rounded-full opacity-40", DOT[state])} />}
      <span className={cn("relative inline-flex h-[7px] w-[7px] rounded-full", DOT[state])} />
    </span>
  );
}

export function StatusIndicator({ state, label, pulse }: { state: StatusState; label: ReactNode; pulse?: boolean }) {
  return (
    <span className="inline-flex items-center gap-1.5 text-xs text-secondary">
      <Dot state={state} pulse={pulse} />
      <span>{label}</span>
    </span>
  );
}

export type BadgeKind = "" | "danger" | "warning" | "ok";

const BADGE: Record<BadgeKind, string> = {
  "": "border-border bg-surface text-secondary",
  danger: "border-transparent bg-danger-dim text-danger",
  warning: "border-transparent bg-warning-dim text-warning",
  ok: "border-transparent bg-ok-dim text-ok",
};

export function Badge({ children, kind = "", className }: { children: ReactNode; kind?: BadgeKind; className?: string }) {
  return (
    <span
      className={cn(
        "inline-flex h-5 shrink-0 items-center gap-[5px] whitespace-nowrap rounded-[5px] border px-2 text-[11px] font-medium",
        BADGE[kind],
        className,
      )}
    >
      {children}
    </span>
  );
}