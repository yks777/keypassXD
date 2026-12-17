import { Plus, Star, Clock, LayoutDashboard } from "lucide-react";
import type { Credential } from "../../types";
import { useApp } from "../../store/AppContext";
import { categoryLabel } from "../../data/categories";
import { Button } from "../ui/Button";
import { Content, PageHeader } from "../layout/PageHeader";
import { CredentialList } from "../credentials/CredentialList";

type Filter = "all" | "favorites" | "recent";

const COPY: Record<Filter, { title: string; description: string; icon: typeof LayoutDashboard }> = {
  all: {
    title: "All Items",
    description: "Every credential in the active vault.",
    icon: LayoutDashboard,
  },
  favorites: {
    title: "Favorites",
    description: "The items you use most and want to keep close.",
    icon: Star,
  },
  recent: {
    title: "Recent",
    description: "Recently opened or modified entries.",
    icon: Clock,
  },
};

export function ItemsScreen({ filter }: { filter: Filter }) {
  const { credentials, openNew, navigate, categoryId, categoryCounts } = useApp();
  const copy = COPY[filter];
  const Icon = copy.icon;

  const base: Credential[] =
    filter === "favorites"
      ? credentials.filter((c) => c.favorite)
      : filter === "recent"
        ? credentials.filter((c) => !!c.lastUsedAt)
        : credentials;

  const items: Credential[] = categoryId !== null ? base.filter((c) => c.category === categoryId) : base;
  const uncategorizedCount = credentials.filter((c) => c.category.trim() === "").length;
  const categoryEmpty = categoryId !== null && items.length === 0 && base.length > 0;

  const emptyTitle = categoryEmpty
    ? `No items in ${categoryLabel(categoryId)}`
    : filter === "favorites"
      ? "No favorites yet"
      : filter === "recent"
        ? "No recent activity"
        : "The vault is empty";

  const emptyDescription = categoryEmpty
    ? "Try another category or clear the filter."
    : filter === "favorites"
      ? "Favorite an item to keep it handy here."
      : filter === "recent"
        ? "Open an item to see it in Recent."
        : "Create your first credential or import a vault.";

  const emptyAction = categoryEmpty ? (
    <Button size="sm" variant="secondary" onClick={() => navigate("items", { category: null })}>
      Clear filter
    </Button>
  ) : (
    <Button size="sm" variant="secondary" leading={<Plus size={14} />} onClick={() => openNew()}>
      Add item
    </Button>
  );

  return (
    <div className="flex min-h-full flex-1 flex-col">
      <PageHeader
        title={copy.title}
        description={copy.description}
        leading={<Icon size={22} className="mt-1 shrink-0 text-muted" />}
        actions={
          <Button size="md" variant="primary" leading={<Plus size={15} />} onClick={() => openNew()}>
            Add item
          </Button>
        }
      />
      <Content className="flex-1">
        <CredentialList
          items={items}
          categoryCounts={categoryCounts}
          uncategorizedCount={uncategorizedCount}
          totalCount={credentials.length}
          emptyIcon={filter === "favorites" ? Star : filter === "recent" ? Clock : LayoutDashboard}
          emptyTitle={emptyTitle}
          emptyDescription={emptyDescription}
          emptyAction={emptyAction}
          showUsedTime={filter === "recent"}
          initialSort={filter === "recent" ? "used" : "name"}
          headLabel={categoryId !== null ? categoryLabel(categoryId) : undefined}
        />
      </Content>
    </div>
  );
}