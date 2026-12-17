import type { ReactNode } from "react";
import { cn } from "../../lib/utils";

export function PageHeader({
  title,
  description,
  leading,
  actions,
  back,
}: {
  title: ReactNode;
  description?: ReactNode;
  leading?: ReactNode;
  actions?: ReactNode;
  back?: { label: string; onClick: () => void };
}) {
  return (
    <div className="flex shrink-0 items-start justify-between gap-4 px-[var(--pad-x)] pb-1 pt-5">
      <div className="flex min-w-0 items-start gap-3.5">
        {leading}
        <div className="min-w-0">
          {back && (
            <button
              type="button"
              onClick={back.onClick}
              className="mb-1.5 inline-flex items-center gap-1 text-[var(--text-xs)] text-muted transition-colors hover:text-primary"
            >
              {back.label}
            </button>
          )}
          <h1 className="truncate text-[var(--text-3xl)] font-semibold leading-[var(--leading-tight)] tracking-[var(--tracking-tighter)]">{title}</h1>
          {description && <div className="mt-1.5 text-[var(--text-sm)] leading-[var(--leading-normal)] text-muted">{description}</div>}
        </div>
      </div>
      {actions && <div className="flex shrink-0 items-center gap-2 pt-1">{actions}</div>}
    </div>
  );
}

/** Content wrapper used by scrollable views. */
export function Content({ children, className }: { children: ReactNode; className?: string }) {
  return <div className={cn("@container w-full max-w-[1280px] px-[var(--pad-x)] py-[var(--pad-y)]", className)}>{children}</div>;
}

export function Panel({
  title,
  action,
  children,
  className,
  bodyClassName,
  headClassName,
}: {
  title?: ReactNode;
  action?: ReactNode;
  children: ReactNode;
  className?: string;
  bodyClassName?: string;
  headClassName?: string;
}) {
  return (
    <section className={cn("overflow-hidden rounded-[10px] border border-border bg-surface", className)}>
      {(title || action) && (
        <div className={cn("flex items-center justify-between border-b border-border px-[18px] py-3.5", headClassName)}>
          <h3 className="text-[var(--text-sm)] font-semibold leading-[var(--leading-snug)]">{title}</h3>
          {action}
        </div>
      )}
      <div className={cn("@container", bodyClassName)}>{children}</div>
    </section>
  );
}

export function LinkButton({ children, onClick, icon }: { children: ReactNode; onClick: () => void; icon?: ReactNode }) {
  return (
    <button
      type="button"
      onClick={onClick}
      className="inline-flex items-center gap-1 rounded-[5px] px-1.5 py-[3px] text-[var(--text-xs)] font-medium text-muted transition-colors hover:bg-hover hover:text-primary"
    >
      {children}
      {icon}
    </button>
  );
}

export function StatCard({
  label,
  icon: Icon,
  value,
  foot,
  children,
  className,
}: {
  label: string;
  icon: React.ElementType;
  value: ReactNode;
  foot?: ReactNode;
  children?: ReactNode;
  className?: string;
}) {
  return (
    <div className={cn("flex flex-col gap-2 rounded-[10px] border border-border bg-surface px-[18px] py-4 transition-colors hover:border-border-strong", className)}>
      <span className="flex items-center gap-[7px] text-[var(--text-xs)] font-medium text-muted">
        <Icon size={15} className="text-muted" />
        {label}
      </span>
      <span className="font-mono text-[var(--text-2xl)] font-semibold leading-none tracking-[var(--tracking-tight)] tabular-nums">{value}</span>
      {children}
      {foot && <span className="text-[var(--text-xs)] text-muted">{foot}</span>}
    </div>
  );
}

export function Rows({ children, className }: { children: ReactNode; className?: string }) {
  return <div className={cn("divide-y divide-border overflow-hidden rounded-[10px] border border-border bg-surface", className)}>{children}</div>;
}

export function Row({
  label,
  icon: Icon,
  children,
  className,
  mono,
}: {
  label: ReactNode;
  icon?: React.ElementType;
  children: ReactNode;
  className?: string;
  mono?: boolean;
}) {
  return (
    <div className={cn("flex min-h-[44px] items-center gap-3.5 px-4 py-[11px]", className)}>
      <span className="flex w-[150px] shrink-0 items-center gap-[7px] text-[var(--text-xs)] text-muted">
        {Icon && <Icon size={14} className="text-muted" />}
        {label}
      </span>
      <span className={cn("flex min-w-0 flex-1 items-center gap-1.5 text-[var(--text-sm)] text-primary", mono && "font-mono text-[var(--text-sm)]")}>{children}</span>
    </div>
  );
}

export function Value({ children, className, selectable = true }: { children: ReactNode; className?: string; selectable?: boolean }) {
  return (
    <span data-selectable={selectable || undefined} className={cn("min-w-0 flex-1 truncate", className)}>
      {children}
    </span>
  );
}