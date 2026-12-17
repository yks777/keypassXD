import type { ReactNode } from "react";
import { cn } from "../../lib/utils";
import { crackTime, type Strength } from "../../lib/password";

const FILL: Record<Strength["variant"], string> = {
  danger: "bg-danger",
  warning: "bg-warning",
  neutral: "bg-secondary",
  ok: "bg-ok",
};

const TEXT: Record<Strength["variant"], string> = {
  danger: "text-danger",
  warning: "text-warning",
  neutral: "text-primary",
  ok: "text-ok",
};

export function StrengthBar({ strength, className }: { strength: Strength; className?: string }) {
  return (
    <div className={cn("flex flex-1 gap-1", className)} role="meter" aria-label={`Password strength: ${strength.label}`}>
      {[1, 2, 3, 4].map((i) => (
        <span key={i} className={cn("h-1 flex-1 rounded-sm transition-colors duration-200", i <= strength.score ? FILL[strength.variant] : "bg-hover")} />
      ))}
    </div>
  );
}

/** Inline meter used under password fields (form, generator). */
export function StrengthMeter({ strength, compact, className }: { strength: Strength; compact?: boolean; className?: string }) {
  if (!compact) return null;
  return (
    <div className={cn("flex items-center gap-2.5", className)}>
      <StrengthBar strength={strength} />
      <span className="whitespace-nowrap text-[var(--text-xs)] text-muted">
        <span className={cn("font-mono", TEXT[strength.variant])}>{Math.round(strength.bits)}</span> bits · {strength.label}
      </span>
    </div>
  );
}

/** Label + bar + bits, used in the generator preview card. */
export function StrengthFooter({ strength, className, extra }: { strength: Strength; className?: string; extra?: ReactNode }) {
  return (
    <div className={cn("flex items-center gap-3 px-[18px] py-[13px]", className)}>
      <StrengthBar strength={strength} />
      <span className={cn("whitespace-nowrap text-[var(--text-sm)] font-medium", TEXT[strength.variant])}>{strength.label}</span>
      <span className="whitespace-nowrap font-mono text-[var(--text-xs)] text-muted">~{Math.round(strength.bits)} bits</span>
      {extra}
    </div>
  );
}

export function CrackTime({ bits }: { bits: number }) {
  return <span className="text-[var(--text-sm)] text-secondary">Crackable {crackTime(bits)}</span>;
}