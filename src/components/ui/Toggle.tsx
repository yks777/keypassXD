import { cn } from "../../lib/utils";

export function Toggle({
  checked,
  onChange,
  disabled,
  label,
  className,
}: {
  checked: boolean;
  onChange: (checked: boolean) => void;
  disabled?: boolean;
  label: string;
  className?: string;
}) {
  return (
    <button
      type="button"
      role="switch"
      aria-checked={checked}
      aria-label={label}
      disabled={disabled}
      onClick={() => onChange(!checked)}
      className={cn(
        "relative h-5 w-[34px] shrink-0 rounded-full border transition-colors duration-150",
        "focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--focus-ring)] disabled:cursor-not-allowed disabled:opacity-40",
        checked ? "border-primary bg-primary" : "border-border-strong bg-surface",
        className,
      )}
    >
      <span
        className={cn(
          "absolute left-[3px] top-[3px] h-3 w-3 rounded-full transition-transform duration-150 ease-out",
          checked ? "translate-x-[14px] bg-bg" : "translate-x-0 bg-muted",
        )}
      />
    </button>
  );
}