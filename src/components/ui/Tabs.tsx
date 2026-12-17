import type { LucideIcon } from "lucide-react";
import { cn } from "../../lib/utils";

export interface TabItem<T extends string> {
  id: T;
  label: string;
  icon?: LucideIcon;
  count?: number;
}

/** Segmented control (inline) or settings navigation (vertical). */
export function Tabs<T extends string>({
  tabs,
  value,
  onChange,
  orientation = "horizontal",
  className,
}: {
  tabs: TabItem<T>[];
  value: T;
  onChange: (value: T) => void;
  orientation?: "horizontal" | "vertical";
  className?: string;
}) {
  if (orientation === "vertical") {
    return (
      <nav className={cn("flex w-[190px] shrink-0 flex-col gap-0.5 py-3", className)} aria-label="Sections">
        {tabs.map((t) => {
          const active = t.id === value;
          return (
            <button
              key={t.id}
              type="button"
              onClick={() => onChange(t.id)}
              aria-current={active ? "page" : undefined}
              className={cn(
                "flex h-8 items-center gap-[9px] rounded-md px-2.5 text-left text-[var(--text-sm)] font-medium transition-colors duration-150",
                "hover:bg-hover hover:text-primary focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--focus-ring)]",
                active ? "bg-hover text-primary" : "text-secondary",
              )}
            >
              {t.icon && <t.icon size={15} className={active ? "text-primary" : "text-muted"} />}
              <span className="flex-1">{t.label}</span>
              {t.count !== undefined && <span className="font-mono text-[var(--text-xs)] text-muted">{t.count}</span>}
            </button>
          );
        })}
      </nav>
    );
  }
  return (
    <div role="tablist" className={cn("inline-flex gap-0.5 rounded-lg border border-border bg-surface p-[3px]", className)}>
      {tabs.map((t) => {
        const active = t.id === value;
        return (
          <button
            key={t.id}
            type="button"
            role="tab"
            aria-selected={active}
            onClick={() => onChange(t.id)}
            className={cn(
              "inline-flex h-7 items-center gap-1.5 rounded-md px-3 text-[var(--text-xs)] font-medium transition-colors duration-150",
              "hover:text-secondary focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--focus-ring)]",
              active ? "bg-hover text-primary" : "text-muted",
            )}
          >
            {t.icon && <t.icon size={14} className={active ? "text-primary" : "text-muted"} />}
            {t.label}
            {t.count !== undefined && <span className="font-mono text-[var(--text-xs)] text-muted">{t.count}</span>}
          </button>
        );
      })}
    </div>
  );
}