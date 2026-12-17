import { useMemo, useState } from "react";
import {
  CalendarClock,
  Repeat2,
  ShieldAlert,
  ShieldCheck,
  TriangleAlert,
  Eye,
  ArrowUpRight,
} from "lucide-react";
import type { IssueType } from "../../types";
import { useApp } from "../../store/AppContext";
import { categoryLabel } from "../../data/categories";
import { cn } from "../../lib/utils";
import { Button } from "../ui/Button";
import { EmptyState } from "../ui/EmptyState";
import { Tabs } from "../ui/Tabs";
import { Badge } from "../ui/StatusIndicator";
import { Content, PageHeader, Panel, StatCard } from "../layout/PageHeader";

type Filter = IssueType | "all";

const COPY: Record<Filter, { label: string; description: string }> = {
  all: { label: "All issues", description: "Every weak, reused, or stale credential." },
  weak: { label: "Weak", description: "Passwords that are short or easy to guess." },
  reused: { label: "Reused", description: "Credentials sharing a password with another entry." },
  old: { label: "Old", description: "Credentials that have not changed in over a year." },
};

const META: Record<IssueType, { label: string; icon: typeof ShieldAlert; kind: "warning" | "danger" }> = {
  weak: { label: "Weak", icon: TriangleAlert, kind: "warning" },
  reused: { label: "Reused", icon: Repeat2, kind: "danger" },
  old: { label: "Old", icon: CalendarClock, kind: "warning" },
};

export function AuditScreen() {
  const { audit, navigate, credentials } = useApp();
  const [filter, setFilter] = useState<Filter>("all");
  const issues = useMemo(() => audit.issues.filter((i) => filter === "all" || i.type === filter), [audit.issues, filter]);
  const copy = COPY[filter];
  const FilterIcon = filter === "weak" || filter === "old" ? TriangleAlert : filter === "reused" ? Repeat2 : ShieldCheck;

  return (
    <div className="flex min-h-full flex-1 flex-col">
      <PageHeader
        title="Security Audit"
        description={`Scanned ${credentials.length} items for weak, reused, and stale passwords.`}
        leading={<ShieldAlert size={22} className="mt-1 shrink-0 text-muted" />}
      />
      <Content className="flex-1">
        <div className="mx-auto w-full max-w-[1180px] pb-8">
          <div className="mb-4 grid gap-3 sm:grid-cols-2 xl:grid-cols-5">
            <div className="col-span-2 rounded-[10px] border border-border bg-surface px-[18px] py-4">
              <div className="flex items-center justify-between gap-3">
                <span className="text-xs font-medium text-muted">Audit score</span>
                <Badge kind={audit.variant === "ok" ? "ok" : audit.variant === "warning" ? "warning" : "danger"}>{audit.label}</Badge>
              </div>
              <div className="mt-2 flex items-end gap-2">
                <span className="font-mono text-4xl font-semibold leading-none tracking-[-0.03em]">{audit.score}</span>
                <span className="pb-1 text-[12px] text-muted">/ 100</span>
              </div>
              <div className="mt-3 h-1.5 overflow-hidden rounded-full bg-hover">
                <div
                  className={cn(
                    "h-full rounded-full transition-[width] duration-300",
                    audit.variant === "ok" ? "bg-ok" : audit.variant === "warning" ? "bg-warning" : "bg-danger",
                  )}
                  style={{ width: `${audit.score}%` }}
                />
              </div>
              <p className="mt-2 text-[var(--text-xs)] leading-[var(--leading-normal)] text-muted">
                {audit.issues.length === 0
                  ? "No issues found. Keep your passwords unique and rotate them regularly."
                  : `${issues.length} of ${audit.total} items need attention.`}
              </p>
            </div>

            <StatCard label="Weak" icon={TriangleAlert} value={audit.weak} foot="Short or predictable" />
            <StatCard label="Reused" icon={Repeat2} value={audit.reused} foot="Shared with another entry" />
            <StatCard label="Old" icon={CalendarClock} value={audit.old} foot="Unchanged for over a year" />
          </div>

          <div className="mb-3 grid gap-3 sm:grid-cols-3">
            <StatCard label="Fair" icon={ShieldCheck} value={audit.fair} foot="Adequate but not strong" />
            <StatCard label="Strong" icon={ShieldCheck} value={audit.strong} foot="No audit flags" />
            <StatCard label="Total" icon={ShieldAlert} value={audit.total} foot="Credentials in vault" />
          </div>

            <Panel
              title={copy.label}
              action={<span className="text-[var(--text-xs)] text-muted">{copy.description}</span>}
            >
              <div className="border-b border-border px-[18px] py-3">
                <Tabs
                  value={filter}
                  onChange={(value) => setFilter(value)}
                  tabs={(Object.keys(COPY) as Filter[]).map((id) => ({ id, label: COPY[id].label, count: id === "all" ? audit.issues.length : audit.issues.filter((i) => i.type === id).length }))}
                />
              </div>

              {issues.length === 0 ? (
                <EmptyState
                  icon={FilterIcon}
                  title={filter === "all" ? "No issues found" : `No ${copy.label.toLowerCase()} issues`}
                  description={
                    filter === "all"
                      ? "Every credential in the vault passed the current audit rules."
                      : "Try another filter, or update the affected credential to clear this issue."
                  }
                />
              ) : (
                <div className="divide-y divide-border">
                  {issues.map((issue) => {
                    const meta = META[issue.type];
                    const Icon = meta.icon;
                    const category = categoryLabel(issue.credential.category);
                    return (
                      <div key={`${issue.credential.id}-${issue.type}`} className="flex items-start gap-3 px-[18px] py-3.5 transition-colors hover:bg-hover/40">
                        <span className="mt-0.5 grid h-8 w-8 shrink-0 place-items-center rounded-md border border-border bg-elevated text-muted">
                          <Icon size={15} />
                        </span>
                        <div className="min-w-0 flex-1">
                          <div className="flex flex-wrap items-center gap-2">
                            <button
                              type="button"
                              onClick={() => navigate("details", { select: issue.credential.id })}
                              className="truncate text-[var(--text-lg)] font-medium text-primary hover:underline"
                            >
                              {issue.credential.name}
                            </button>
                            <Badge kind={meta.kind}>{meta.label}</Badge>
                            <span className="text-[var(--text-xs)] text-muted">{category}</span>
                          </div>
                          <p className="mt-1 text-[var(--text-sm)] leading-[var(--leading-normal)] text-secondary">{issue.description}</p>
                          <p className="mt-1 truncate font-mono text-[var(--text-xs)] text-muted">
                            {issue.credential.username || "no username"} · {issue.credential.url || "no URL"}
                          </p>
                        </div>
                        <Button variant="ghost" size="sm" leading={<Eye size={14} />} trailing={<ArrowUpRight size={13} />} onClick={() => navigate("details", { select: issue.credential.id })}>
                          View
                        </Button>
                      </div>
                    );
                  })}
                </div>
              )}
            </Panel>
        </div>
      </Content>
    </div>
  );
}