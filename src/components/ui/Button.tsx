import type { ButtonHTMLAttributes, ReactNode } from "react";
import { LoaderCircle } from "lucide-react";
import { cn } from "../../lib/utils";

export type ButtonVariant = "primary" | "secondary" | "outline" | "ghost" | "danger";
export type ButtonSize = "sm" | "md" | "lg";

export interface ButtonProps extends ButtonHTMLAttributes<HTMLButtonElement> {
  variant?: ButtonVariant;
  size?: ButtonSize;
  leading?: ReactNode;
  trailing?: ReactNode;
  loading?: boolean;
}

const VARIANTS: Record<ButtonVariant, string> = {
  primary: "border-primary bg-primary font-semibold text-bg hover:border-secondary hover:bg-secondary",
  secondary: "border-border bg-surface text-primary hover:border-border-strong hover:bg-hover",
  outline: "border-border bg-transparent text-primary hover:border-border-strong hover:bg-hover/60",
  ghost: "border-transparent text-secondary hover:bg-hover hover:text-primary",
  danger: "border-border bg-transparent text-danger hover:border-danger hover:bg-danger-dim",
};

const SIZES: Record<ButtonSize, string> = {
  sm: "h-[var(--h-btn-sm)] gap-[5px] rounded-md px-2.5 text-[var(--text-xs)]",
  md: "h-[var(--h-btn)] gap-[7px] rounded-lg px-3.5 text-[var(--text-sm)]",
  lg: "h-[var(--h-btn-lg)] gap-2 rounded-lg px-4 text-[var(--text-sm)]",
};

export function Button({
  variant = "secondary",
  size = "md",
  leading,
  trailing,
  loading,
  className,
  children,
  disabled,
  ...rest
}: ButtonProps) {
  return (
    <button
      type="button"
      disabled={disabled || loading}
      className={cn(
        "inline-flex shrink-0 select-none items-center justify-center whitespace-nowrap border font-medium",
        "transition-[background-color,color,border-color,transform] duration-150 ease-out",
        "focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--focus-ring)] active:translate-y-px",
        "disabled:pointer-events-none disabled:opacity-45",
        VARIANTS[variant],
        SIZES[size],
        className,
      )}
      {...rest}
    >
      {loading ? <LoaderCircle size={size === "sm" ? 13 : 15} className="animate-spin" /> : leading}
      {children}
      {trailing}
    </button>
  );
}