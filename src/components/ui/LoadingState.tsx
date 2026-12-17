import { cn } from "../../lib/utils";

export function LoadingState({
  label,
  description,
  className,
  size = "md",
}: {
  label?: string;
  description?: string;
  className?: string;
  size?: "sm" | "md" | "lg";
}) {
  return (
    <div className={cn("flex flex-col items-center justify-center gap-3 text-center", className ?? "py-11")} role="status">
      <div
        className={cn(
          "animate-spin rounded-full border-border-strong border-t-primary",
          size === "lg" ? "h-7 w-7 border-2" : size === "md" ? "h-[26px] w-[26px] border-2" : "h-4 w-4 border",
        )}
      />
      {label && <p className={cn("text-muted", size === "lg" ? "text-[13px]" : "text-xs")}>{label}</p>}
      {description && <p className="text-xs text-muted">{description}</p>}
    </div>
  );
}