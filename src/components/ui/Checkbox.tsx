import { Check } from "lucide-react";
import { cn } from "../../lib/utils";

export function Checkbox({
  checked,
  onChange,
  label,
  description,
  disabled,
  className,
}: {
  checked: boolean;
  onChange: (checked: boolean) => void;
  label?: string;
  description?: string;
  disabled?: boolean;
  className?: string;
}) {
  return (
    <label className={cn("inline-flex cursor-pointer items-start gap-[9px] text-[var(--text-sm)] text-secondary", disabled && "cursor-not-allowed opacity-50", className)}>
      <button
        type="button"
        role="checkbox"
        aria-checked={checked}
        disabled={disabled}
        onClick={() => onChange(!checked)}
        className={cn(
          "mt-0.5 grid h-4 w-4 shrink-0 place-items-center rounded border transition-colors duration-150",
          "focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--focus-ring)]",
          checked ? "border-primary bg-primary text-bg" : "border-border-strong bg-surface hover:border-disabled",
        )}
      >
        {checked && <Check size={12} strokeWidth={3} />}
      </button>
      {label && (
        <span className="min-w-0">
          <span className="block leading-[var(--leading-snug)] text-secondary">{label}</span>
          {description && <span className="mt-0.5 block text-[var(--text-xs)] text-muted">{description}</span>}
        </span>
      )}
    </label>
  );
}