import type { CSSProperties, ReactNode } from "react";
import { cn } from "../../lib/utils";

export function Slider({
  value,
  min,
  max,
  step = 1,
  onChange,
  className,
}: {
  value: number;
  min: number;
  max: number;
  step?: number;
  onChange: (value: number) => void;
  className?: string;
}) {
  const pct = ((value - min) / (max - min)) * 100;
  return (
    <div className={cn("flex w-full items-center gap-3", className)}>
      <input
        type="range"
        className="slider"
        min={min}
        max={max}
        step={step}
        value={value}
        onChange={(e) => onChange(Number(e.target.value))}
        style={{ "--p": `${pct}%` } as CSSProperties}
      />
      <span className="min-w-[30px] rounded-[5px] border border-border bg-surface px-[7px] py-[3px] text-right font-mono text-[12.5px] tabular-nums text-primary">
        {value}
      </span>
    </div>
  );
}

export function OptionRow({ title, description, children }: { title: string; description?: string; children: ReactNode }) {
  return (
    <div className="flex items-center justify-between gap-3 border-t border-border py-[9px] first:border-t-0">
      <span className="min-w-0">
        <span className="block text-[13px] font-medium text-primary">{title}</span>
        {description && <span className="mt-px block text-[11.5px] text-muted">{description}</span>}
      </span>
      {children}
    </div>
  );
}