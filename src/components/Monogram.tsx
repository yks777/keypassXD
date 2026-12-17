import { cn, monogramFor } from "../lib/utils";

export function Monogram({
  name,
  favorite,
  lg,
  className,
}: {
  name: string;
  favorite?: boolean;
  lg?: boolean;
  className?: string;
}) {
  return (
    <span
      className={cn(
        "grid shrink-0 place-items-center rounded-[7px] border border-border bg-elevated font-mono font-semibold tracking-[0.02em] text-secondary",
        lg ? "h-11 w-11 rounded-[9px] text-base" : "h-[var(--monogram)] w-[var(--monogram)] text-[length:var(--monogram-fs)]",
        favorite && "border-border-strong text-primary",
        className,
      )}
    >
      {monogramFor(name)}
    </span>
  );
}