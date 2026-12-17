import { Fragment, useCallback, useRef, useState, type ReactNode } from "react";
import { Check, ChevronDown, type LucideIcon } from "lucide-react";
import { cn } from "../../lib/utils";
import { useClickOutside, useEscape } from "../../hooks/useDismiss";

export interface MenuItem {
  id: string;
  label: string;
  icon?: LucideIcon;
  selected?: boolean;
  onSelect?: () => void;
  danger?: boolean;
  dividerBefore?: boolean;
  hint?: string;
}

export function MenuPanel({ items, className, style, heading }: { items: MenuItem[]; className?: string; style?: React.CSSProperties; heading?: string }) {
  return (
    <div
      role="menu"
      style={style}
      className={cn(
        "z-40 min-w-[180px] animate-scale-in rounded-lg border border-border-strong bg-elevated p-[5px] shadow-[var(--shadow)]",
        className,
      )}
    >
      {heading && <div className="px-[9px] pb-1 pt-1.5 text-[var(--text-xs)] font-semibold uppercase tracking-[0.08em] text-muted">{heading}</div>}
      {items.map((item) => (
        <Fragment key={item.id}>
          {item.dividerBefore && <div className="mx-1 my-[5px] h-px bg-border" />}
          <button
            type="button"
            role="menuitem"
            onClick={() => item.onSelect?.()}
            className={cn(
              "flex h-[30px] w-full items-center gap-2 rounded-[5px] px-[9px] text-left text-[var(--text-sm)] transition-colors duration-150",
              item.danger ? "text-danger hover:bg-danger-dim" : "text-secondary hover:bg-hover hover:text-primary",
              item.selected && "bg-hover text-primary",
            )}
          >
            {item.icon && <item.icon size={14} className={cn("shrink-0", item.selected ? "text-primary" : "text-muted")} />}
            <span className="flex-1 truncate">{item.label}</span>
            {item.hint && <span className="font-mono text-[var(--text-xs)] text-muted">{item.hint}</span>}
            {item.selected && <Check size={13} className="shrink-0" />}
          </button>
        </Fragment>
      ))}
    </div>
  );
}

export function Dropdown({
  trigger,
  items,
  align = "start",
  className,
  width,
  heading,
}: {
  trigger: (open: boolean) => ReactNode;
  items: MenuItem[];
  align?: "start" | "end";
  className?: string;
  width?: number;
  heading?: string;
}) {
  const [open, setOpen] = useState(false);
  const ref = useRef<HTMLDivElement>(null);
  const close = useCallback(() => setOpen(false), []);
  useClickOutside(ref, close, open);
  useEscape(close, open);

  return (
    <div ref={ref} className={cn("relative", className)}>
      <div onClick={() => setOpen((o) => !o)}>{trigger(open)}</div>
      {open && (
        <MenuPanel
          heading={heading}
          items={items.map((i) => ({ ...i, onSelect: () => { i.onSelect?.(); setOpen(false); } }))}
          style={width ? { minWidth: width } : undefined}
          className={cn("absolute mt-1.5", align === "end" ? "right-0" : "left-0")}
        />
      )}
    </div>
  );
}

export interface SelectOption<T extends string> {
  value: T;
  label: string;
}

export function Select<T extends string>({
  value,
  options,
  onChange,
  className,
  size = "md",
  disabled,
  align = "start",
}: {
  value: T;
  options: SelectOption<T>[];
  onChange: (value: T) => void;
  className?: string;
  size?: "sm" | "md";
  disabled?: boolean;
  align?: "start" | "end";
}) {
  const current = options.find((o) => o.value === value);
  return (
    <Dropdown
      className={className}
      align={align}
      width={168}
      trigger={(open) => (
        <button
          type="button"
          disabled={disabled}
          aria-haspopup="listbox"
          className={cn(
            "flex w-full items-center justify-between gap-2 rounded-lg border border-border bg-surface text-left font-medium text-primary transition-colors duration-150",
            "hover:border-border-strong focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--focus-ring)]",
            open && "border-border-strong",
            size === "md" ? "h-[var(--h-btn)] px-3 text-[var(--text-sm)]" : "h-[var(--h-btn-sm)] px-2.5 text-[var(--text-xs)]",
            disabled && "pointer-events-none opacity-40",
          )}
        >
          <span className={cn("truncate", disabled && "text-disabled")}>{current?.label ?? ""}</span>
          <ChevronDown size={14} className={cn("shrink-0 text-muted transition-transform duration-150", open && "rotate-180")} />
        </button>
      )}
      items={options.map((o) => ({
        id: o.value,
        label: o.label,
        selected: o.value === value,
        onSelect: () => onChange(o.value),
      }))}
    />
  );
}