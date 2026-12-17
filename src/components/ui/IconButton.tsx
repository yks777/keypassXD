import type { ButtonHTMLAttributes } from "react";
import type { LucideIcon } from "lucide-react";
import { cn } from "../../lib/utils";
import { Tooltip, type TooltipSide } from "./Tooltip";

export interface IconButtonProps extends ButtonHTMLAttributes<HTMLButtonElement> {
  label: string;
  icon: LucideIcon;
  size?: "sm" | "md";
  bordered?: boolean;
  active?: boolean;
  filled?: boolean;
  danger?: boolean;
  tooltipSide?: TooltipSide;
  tooltip?: boolean;
}

export function IconButton({
  label,
  icon: Icon,
  size = "md",
  bordered,
  active,
  filled,
  danger,
  tooltipSide = "bottom",
  tooltip = true,
  className,
  ...rest
}: IconButtonProps) {
  const button = (
    <button
      type="button"
      aria-label={label}
      aria-pressed={active}
      className={cn(
        "inline-flex shrink-0 items-center justify-center text-muted transition-colors duration-150",
        "hover:bg-hover hover:text-primary focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--focus-ring)]",
        "disabled:pointer-events-none disabled:opacity-40",
        size === "sm" ? "h-[var(--h-icon-sm)] w-[var(--h-icon-sm)] rounded-md" : "h-[var(--h-icon)] w-[var(--h-icon)] rounded-[7px]",
        bordered && "border border-border bg-surface hover:border-border-strong",
        active && "bg-hover text-primary",
        danger && "hover:bg-danger-dim hover:text-danger",
        className,
      )}
      {...rest}
    >
      <Icon size={size === "sm" ? 14 : 16} fill={filled ? "currentColor" : "none"} />
    </button>
  );
  if (!tooltip) return button;
  return (
    <Tooltip content={label} side={tooltipSide}>
      {button}
    </Tooltip>
  );
}