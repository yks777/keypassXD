import { useMemo, useState, type ReactNode } from "react";
import { ArrowUpDown, Boxes, PanelLeftClose, PanelLeftOpen, Search, SlidersHorizontal, Tag, X, type LucideIcon } from "lucide-react";
import type { Credential } from "../../types";
import { useApp } from "../../store/AppContext";
import { categoryLabel } from "../../data/categories";
import { cn } from "../../lib/utils";
import { Input } from "../ui/Input";
import { IconButton } from "../ui/IconButton";
import { Dropdown } from "../ui/Dropdown";
import { EmptyState } from "../ui/EmptyState";
import { CredentialItem } from "./CredentialItem";

export type ListSort = "name" | "modified" | "created" | "used";

const SORT_LABELS: Record<ListSort, string> = {
  name: "Name (A–Z)",
  modified: "Last modified",
  created: "Date created",
  used: "Recently used",
};

export interface CredentialListProps {
  items: Credential[];
  categoryCounts: Record<string, number>;
  uncategorizedCount: number;
  totalCount: number;
  emptyIcon: LucideIcon;
  emptyTitle: string;
  emptyDescription: string;
  emptyAction?: ReactNode;
  showUsedTime?: boolean;
  initialSort?: ListSort;
  headLabel?: string;
}

export function CredentialList({
  items,
  categoryCounts,
  uncategorizedCount,
  totalCount,
  emptyIcon,
  emptyTitle,
  emptyDescription,
  emptyAction,
  showUsedTime = false,
  initialSort = "name",
  headLabel,
}: CredentialListProps) {
  const { selectedId, select, toggleFavorite, categoryId, navigate, panelOpen, togglePanel, isWide } = useApp();
  const [query, setQuery] = useState("");
  const [sort, setSort] = useState<ListSort>(initialSort);

  const shown = useMemo(() => {
    const q = query.trim().toLowerCase();
    const filtered = items.filter((c) => {
      if (!q) return true;
      return [c.name, c.username, c.email, c.url, c.notes].some((v) => (v ?? "").toLowerCase().includes(q));
    });
    const byTime = (key: "modifiedAt" | "createdAt" | "lastUsedAt") => (a: Credential, b: Credential) =>
      new Date(b[key] ?? 0).getTime() - new Date(a[key] ?? 0).getTime();
    return [...filtered].sort(
      sort === "name" ? (a, b) => a.name.localeCompare(b.name) : sort === "modified" ? byTime("modifiedAt") : sort === "created" ? byTime("createdAt") : byTime("lastUsedAt"),
    );
  }, [items, query, sort]);

  const category = categoryId !== null ? categoryLabel(categoryId) : null;

  return (
    <>
      <div className="flex items-center gap-2 px-[var(--pad-x)] pb-3.5">
        <Input
          leading={<Search size={15} />}
          value={query}
          onChange={(e) => setQuery(e.target.value)}
          onKeyDown={(e) => {
            if (e.key === "Escape") setQuery("");
          }}
          placeholder="Search name, username, URL…"
          className="flex-1"
          trailing={query ? <IconButton size="sm" label="Clear search" icon={X} onClick={() => setQuery("")} /> : undefined}
        />
        <Dropdown
          heading="Filter by category"
          width={220}
          align="end"
          trigger={(open) => (
            <IconButton
              bordered
              label={`Filter: ${category ?? "All categories"}`}
              icon={SlidersHorizontal}
              active={open || !!category}
              onClick={() => undefined}
              className={cn(open && "border-border-strong")}
            />
          )}
          items={[
            { id: "all", label: "All categories", icon: Boxes, hint: String(totalCount), selected: categoryId === null, onSelect: () => navigate("items", { category: null }) },
            { id: "uncategorized", label: "Uncategorized", icon: Tag, hint: String(uncategorizedCount), selected: categoryId === "", onSelect: () => navigate("items", { category: "" }) },
            ...Object.keys(categoryCounts)
              .filter((category) => category !== "")
              .sort((a, b) => a.localeCompare(b))
              .map((category) => ({
                id: category,
                label: category,
                icon: Tag,
                hint: String(categoryCounts[category] ?? 0),
                selected: categoryId === category,
                onSelect: () => navigate("items", { category }),
              })),
          ]}
        />
        <Dropdown
          heading="Sort items by"
          width={200}
          align="end"
          trigger={(open) => (
            <IconButton bordered label={`Sort: ${SORT_LABELS[sort]}`} icon={ArrowUpDown} className={cn(open && "border-border-strong")} />
          )}
          items={(Object.keys(SORT_LABELS) as ListSort[]).map((id) => ({
            id,
            label: SORT_LABELS[id],
            selected: id === sort,
            onSelect: () => setSort(id),
          }))}
        />
        {isWide && (
          <IconButton
            bordered
            label={panelOpen ? "Hide details panel" : "Show details panel"}
            icon={panelOpen ? PanelLeftClose : PanelLeftOpen}
            onClick={togglePanel}
            active={!panelOpen}
          />
        )}
      </div>

      <div className="px-[var(--pad-x)] pb-[var(--pad-y)]">
        {shown.length === 0 ? (
          <div className="rounded-[10px] border border-border bg-surface">
            <EmptyState
              icon={emptyIcon}
              title={emptyTitle}
              description={emptyDescription}
              action={
                emptyAction ?? (
                  <button
                    type="button"
                    onClick={() => {
                      setQuery("");
                      navigate("items", { category: null });
                    }}
                    className="text-xs font-medium text-secondary transition-colors hover:text-primary"
                  >
                    Clear search
                  </button>
                )
              }
            />
          </div>
        ) : (
          <div className="@container overflow-hidden rounded-[10px] border border-border bg-surface">
            {headLabel && (
              <div className="border-b border-border bg-sidebar px-3.5 py-2 text-[var(--text-xs)] font-medium uppercase tracking-[0.07em] text-muted">{headLabel}</div>
            )}
            <div className="divide-y divide-border">
              {shown.map((c) => (
                <CredentialItem
                  key={c.id}
                  credential={c}
                  selected={c.id === selectedId}
                  onSelect={(cred) => select(cred.id)}
                  onToggleFavorite={(cred) => toggleFavorite(cred.id)}
                  timeKey={showUsedTime ? "used" : "modified"}
                />
              ))}
            </div>
          </div>
        )}
      </div>
    </>
  );
}