import { Star } from "lucide-react";
import type { Credential } from "../../types";
import { categoryLabel } from "../../data/categories";
import { cn, timeAgo } from "../../lib/utils";
import { Monogram } from "../Monogram";
import { Tooltip } from "../ui/Tooltip";

export interface CredentialItemProps {
  credential: Credential;
  selected?: boolean;
  onSelect: (credential: Credential) => void;
  onToggleFavorite: (credential: Credential) => void;
  timeKey?: "modified" | "used";
}

export const displayUrl = (url?: string): string => (url ?? "").replace(/^https?:\/\//, "").replace(/^www\./, "");

export function CredentialItem({ credential, selected, onSelect, onToggleFavorite, timeKey = "modified" }: CredentialItemProps) {
  const fav = credential.favorite;
  const time = timeKey === "used" ? `Used ${timeAgo(credential.lastUsedAt ?? credential.modifiedAt)}` : `Modified ${timeAgo(credential.modifiedAt)}`;
  const category = categoryLabel(credential.category);

  return (
    <div
      role="button"
      tabIndex={0}
      onClick={() => onSelect(credential)}
      onKeyDown={(e) => {
        if (e.key === "Enter" || e.key === " ") {
          e.preventDefault();
          onSelect(credential);
        }
      }}
      className={cn(
        "relative flex h-[var(--row-h)] w-full cursor-pointer items-center gap-3 px-3.5 text-left transition-colors duration-150",
        "focus-visible:outline-none focus-visible:bg-hover/60",
        selected ? "bg-row-selected" : "hover:bg-hover",
      )}
    >
      {selected && <span className="absolute inset-y-0 left-0 w-0.5 bg-primary" />}
      <Monogram name={credential.name} favorite={fav} />
      <span className="min-w-0 flex-1">
        <span className="flex items-center gap-1.5 text-[var(--text-lg)] font-medium leading-[var(--leading-snug)] text-primary">
          <span className="truncate">{credential.name}</span>
          {fav && <Star size={13} className="shrink-0 fill-warning text-warning" />}
        </span>
        <span className="mt-0.5 flex items-center gap-[5px] truncate text-[var(--text-xs)] text-muted">
          <span className="truncate">{credential.username || "—"}</span>
          <span className="text-disabled">·</span>
          <span className="shrink-0">{category}</span>
        </span>
      </span>
      <span className="flex shrink-0 items-center gap-2.5">
        {credential.url && (
          <span className="hidden max-w-[180px] truncate font-mono text-[var(--text-xs)] text-muted @md:block">{displayUrl(credential.url)}</span>
        )}
        <span className="hidden min-w-[64px] text-right text-[var(--text-xs)] text-muted @sm:block">{time}</span>
        <Tooltip content={fav ? "Remove favorite" : "Add favorite"} side="bottom">
          <button
            type="button"
            aria-label={fav ? "Remove favorite" : "Add favorite"}
            aria-pressed={fav}
            onClick={(e) => {
              e.stopPropagation();
              onToggleFavorite(credential);
            }}
            className={cn(
              "inline-flex h-[var(--h-icon-sm)] w-[var(--h-icon-sm)] items-center justify-center rounded-md transition-colors duration-150 hover:bg-hover",
              "focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--focus-ring)]",
              fav ? "text-warning hover:text-warning" : "text-muted hover:text-primary",
            )}
          >
            <Star size={14} fill={fav ? "currentColor" : "none"} />
          </button>
        </Tooltip>
      </span>
    </div>
  );
}