import type { LucideIcon } from "lucide-react";
import type { ReactNode } from "react";
import { cn } from "../../lib/utils";

export function EmptyState({
  icon: Icon,
  title,
  description,
  action,
  className,
}: {
  icon: LucideIcon;
  title: string;
  description?: string;
  action?: ReactNode;
  className?: string;
}) {
  return (
    <div className={cn("flex flex-col items-center justify-center gap-1.5 px-5 py-11 text-center", className)}>
      <span className="mb-1.5 grid h-[42px] w-[42px] place-items-center rounded-[10px] border border-dashed border-border-strong text-muted">
        <Icon size={18} />
      </span>
      <div className="text-[var(--text-lg)] font-medium text-secondary">{title}</div>
      {description && <p className="max-w-[260px] text-[var(--text-xs)] leading-[var(--leading-normal)] text-muted">{description}</p>}
      {action && <div className="mt-2">{action}</div>}
    </div>
  );
}