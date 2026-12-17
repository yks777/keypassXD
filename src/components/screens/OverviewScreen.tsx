import { ArrowRight, Plus, ShieldAlert, Sparkles, Star, Clock, Boxes, Tag } from "lucide-react";
import { useApp } from "../../store/AppContext";
import { cn } from "../../lib/utils";
import { Button } from "../ui/Button";
import { Content, PageHeader, Panel, StatCard } from "../layout/PageHeader";
import { CredentialItem } from "../credentials/CredentialItem";

export function OverviewScreen() {
  const { credentials, audit, navigate, openNew, selectedId, categories, categoryCounts } = useApp();

  const recent = [...credentials].sort(
    (a, b) => new Date(b.lastUsedAt ?? b.modifiedAt).getTime() - new Date(a.lastUsedAt ?? a.modifiedAt).getTime(),
  );
  const uncategorizedCount = credentials.filter((c) => c.category.trim() === "").length;
  const categoryRows = [
    ...categories.map((name) => ({ label: name, value: name, count: categoryCounts[name] ?? 0 })),
    ...(uncategorizedCount > 0 ? [{ label: "Uncategorized", value: "", count: uncategorizedCount }] : []),
  ];
  const topIssues = audit.issues.slice(0, 3);

  return (
    <div className="flex min-h-full flex-1 flex-col">
      <PageHeader
        title="Overview"
        description={`${credentials.length} items in ${audit.total === credentials.length ? "the vault" : "the vault"}.`}
        leading={<Boxes size={22} className="mt-1 shrink-0 text-muted" />}
        actions={
          <>
            <Button variant="secondary" leading={<Sparkles size={15} />} onClick={() => navigate("generator")}>
              Generate
            </Button>
            <Button variant="primary" leading={<Plus size={15} />} onClick={() => openNew()}>
              Add item
            </Button>
          </>
        }
      />
      <Content className="flex-1">
        <div className="mx-auto w-full max-w-[1180px] pb-8">
          <div className="mb-4 grid gap-3 sm:grid-cols-2 xl:grid-cols-4">
            <StatCard label="Items" icon={Boxes} value={credentials.length} foot="In the active vault" />
            <StatCard label="Favorites" icon={Star} value={credentials.filter((c) => c.favorite).length} foot="Pinned for quick access" />
            <StatCard label="Audit score" icon={ShieldAlert} value={audit.score} foot={audit.label} />
            <StatCard label="Issues" icon={ShieldAlert} value={audit.issues.length} foot="Weak, reused, or old" />
          </div>

          <div className="grid gap-4 lg:grid-cols-[1fr_340px] lg:items-start">
            <div className="flex min-w-0 flex-col gap-4">
              <Panel
                title="Recently used"
                action={
                  <button
                    type="button"
                    onClick={() => navigate("recent")}
                    className="inline-flex items-center gap-1 text-[var(--text-xs)] font-medium text-muted transition-colors hover:text-primary"
                  >
                    View all <ArrowRight size={13} />
                  </button>
                }
              >
                {recent.length === 0 ? (
                  <div className="px-[18px] py-8 text-center text-[var(--text-sm)] text-muted">No items yet. Create your first credential to get started.</div>
                ) : (
                  <div className="divide-y divide-border">
                    {recent.slice(0, 6).map((c) => (
                      <div key={c.id} className="flex items-center gap-2 px-[18px] py-2 first:pt-3 last:pb-3">
                        <div className="min-w-0 flex-1">
                          <CredentialItem
                            credential={c}
                            selected={c.id === selectedId}
                            onSelect={() => navigate("details", { select: c.id })}
                            onToggleFavorite={() => {}}
                          />
                        </div>
                      </div>
                    ))}
                  </div>
                )}
              </Panel>

              <Panel title="Categories" action={<span className="text-[var(--text-xs)] text-muted">{credentials.length} total</span>}>
                {categoryRows.length === 0 ? (
                  <div className="px-[18px] py-6 text-center text-[var(--text-sm)] text-muted">
                    No categories yet. Create one when editing an item.
                  </div>
                ) : (
                  <div className="grid gap-x-6 gap-y-1 px-[18px] py-3 sm:grid-cols-2">
                    {categoryRows.map((row) => (
                      <button
                        key={row.value || "uncategorized"}
                        type="button"
                        onClick={() => navigate("items", { category: row.value, select: null })}
                        className="flex items-center gap-2.5 rounded-md px-2 py-2 text-left transition-colors hover:bg-hover"
                      >
                        <Tag size={15} className="shrink-0 text-muted" />
                        <span className="flex-1 truncate text-[var(--text-sm)] text-secondary">{row.label}</span>
                        <span className="font-mono text-[var(--text-xs)] text-muted">{row.count}</span>
                      </button>
                    ))}
                  </div>
                )}
              </Panel>
            </div>

            <div className="flex min-w-0 flex-col gap-4">
              <Panel title="Security snapshot" action={<ShieldAlert size={16} className="text-muted" />}>
                <div className="px-[18px] py-4">
                  <div className="flex items-end justify-between gap-3">
                    <div>
                      <div className="text-[var(--text-xs)] font-medium uppercase tracking-[0.08em] text-muted">Audit score</div>
                      <div className="mt-1 font-mono text-[var(--text-3xl)] font-semibold leading-none">{audit.score}</div>
                    </div>
                    <span className="pb-1 text-[var(--text-sm)] text-muted">/ 100</span>
                  </div>
                  <div className="mt-3 h-1.5 overflow-hidden rounded-full bg-hover">
                    <div
                      className={cn(
                        "h-full rounded-full",
                        audit.variant === "ok" ? "bg-ok" : audit.variant === "warning" ? "bg-warning" : "bg-danger",
                      )}
                      style={{ width: `${audit.score}%` }}
                    />
                  </div>
                  <div className="mt-3 flex items-center justify-between gap-2 text-[var(--text-xs)]">
                    <span className="text-secondary">{audit.label}</span>
                    <span className="text-muted">{audit.weak} weak · {audit.reused} reused · {audit.old} old</span>
                  </div>
                  <div className="mt-3 flex flex-col gap-1">
                    {topIssues.length === 0 && <p className="py-1 text-[var(--text-xs)] text-muted">No issues detected.</p>}
                    {topIssues.map((issue) => (
                      <button
                        key={`${issue.credential.id}-${issue.type}`}
                        type="button"
                        onClick={() => navigate("details", { select: issue.credential.id })}
                        className="flex items-center gap-2 rounded-md px-2 py-1.5 text-left transition-colors hover:bg-hover"
                      >
                        <span className="min-w-0 flex-1 truncate text-[var(--text-sm)] text-secondary">{issue.credential.name}</span>
                        <ArrowRight size={13} className="shrink-0 text-muted" />
                      </button>
                    ))}
                  </div>
                  <Button variant="secondary" size="sm" className="mt-3 w-full" leading={<ShieldAlert size={14} />} onClick={() => navigate("audit")}>
                    Open security audit
                  </Button>
                </div>
              </Panel>

              <Panel title="Quick actions">
                <div className="flex flex-col gap-2 px-[18px] py-3.5">
                  <Button variant="secondary" leading={<Sparkles size={15} />} onClick={() => navigate("generator")}>
                    Password generator
                  </Button>
                  <Button variant="secondary" leading={<ShieldAlert size={15} />} onClick={() => navigate("audit")}>
                    Security audit
                  </Button>
                  <Button variant="secondary" leading={<Clock size={15} />} onClick={() => navigate("history")}>
                    Password history
                  </Button>
                  <Button variant="ghost" size="sm" leading={<Plus size={14} />} onClick={() => openNew()}>
                    New item
                  </Button>
                </div>
              </Panel>

              <div className="rounded-lg border border-border bg-surface px-[18px] py-3.5">
                <div className="text-[var(--text-xs)] font-medium text-primary">Tip</div>
                <p className="mt-1 text-[var(--text-xs)] leading-[var(--leading-normal)] text-muted">
                  Use generated passwords for every account and enable two-factor authentication where available.
                </p>
              </div>
            </div>
          </div>
        </div>
      </Content>
    </div>
  );
}