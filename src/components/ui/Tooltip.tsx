import type { ReactNode } from "react";
import { cn } from "../../lib/utils";

export type TooltipSide = "top" | "bottom" | "left" | "right";

const SIDE: Record<TooltipSide, string> = {
  top: "bottom-full left-1/2 mb-1.5 -translate-x-1/2",
  bottom: "top-full left-1/2 mt-1.5 -translate-x-1/2",
  right: "left-full top-1/2 ml-2 -translate-y-1/2",
  left: "right-full top-1/2 mr-2 -translate-y-1/2",
};

export function Tooltip({
  content,
  side = "top",
  children,
  className,
}: {
  content: string;
  side?: TooltipSide;
  children: ReactNode;
  className?: string;
}) {
  return (
    <span className={cn("group/tip relative inline-flex", className)}>
      {children}
      <span
        role="tooltip"
        className={cn(
          "pointer-events-none absolute z-50 whitespace-nowrap rounded-md border border-border-strong bg-elevated px-2 py-1",
          "text-[var(--text-xs)] font-medium leading-4 text-secondary shadow-[var(--shadow)]",
          "opacity-0 transition-opacity duration-150 delay-0 group-hover/tip:opacity-100 group-hover/tip:delay-[300ms]",
          "group-focus-within/tip:opacity-100 group-focus-within/tip:delay-[300ms]",
          SIDE[side],
        )}
      >
        {content}
      </span>
    </span>
  );
}