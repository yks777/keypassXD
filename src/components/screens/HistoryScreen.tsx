import { useMemo, useState } from "react";
import { Clock, History, RotateCcw, Trash2 } from "lucide-react";
import { useApp, historyTypeInfo } from "../../store/AppContext";
import { formatDate, formatDayLabel } from "../../lib/utils";
import { Button } from "../ui/Button";
import { ConfirmDialog } from "../ui/Dialog";
import { EmptyState } from "../ui/EmptyState";
import { Content, PageHeader, Panel } from "../layout/PageHeader";

export function HistoryScreen() {
  const { history, clearHistory } = useApp();
  const [confirm, setConfirm] = useState(false);

  const groups = useMemo(() => {
    const map = new Map<string, typeof history>();
    for (const entry of history) {
      const key = new Date(entry.date).toDateString();
      const list = map.get(key) ?? [];
      list.push(entry);
      map.set(key, list);
    }
    return Array.from(map.entries());
  }, [history]);

  return (
    <div className="flex min-h-full flex-1 flex-col">
      <PageHeader
        title="Password History"
        description="Changes and versions recorded for credentials in the vault."
        leading={<History size={22} className="mt-1 shrink-0 text-muted" />}
        actions={
          <Button variant="ghost" leading={<Trash2 size={14} />} onClick={() => setConfirm(true)} disabled={history.length === 0}>
            Clear history
          </Button>
        }
      />
      <Content className="flex-1">
        <div className="mx-auto w-full max-w-[900px] pb-8">
          {history.length === 0 ? (
            <Panel>
              <EmptyState
                icon={Clock}
                title="No history yet"
                description="Password changes and created entries will appear here."
              />
            </Panel>
          ) : (
            <div className="flex flex-col gap-4">
              {groups.map(([day, entries]) => (
                <div key={day} className="overflow-hidden rounded-xl border border-border bg-surface">
                    <div className="border-b border-border bg-sidebar px-4 py-2.5">
                      <div className="text-[var(--text-xs)] font-semibold uppercase tracking-[0.08em] text-muted">{formatDayLabel(entries[0].date)}</div>
                    </div>
                  <div className="divide-y divide-border">
                    {entries.map((entry) => {
                      const info = historyTypeInfo(entry.type);
                      return (
                        <div key={entry.id} className="px-4 py-3.5">
                            <div className="flex flex-wrap items-center gap-2">
                              <span className="text-[var(--text-lg)] font-medium text-primary">{entry.credentialName}</span>
                              <span className={`text-[var(--text-xs)] font-medium ${info.badge === "danger" ? "text-danger" : info.badge === "warning" ? "text-warning" : info.badge === "ok" ? "text-ok" : "text-muted"}`}>
                                {info.label}
                              </span>
                              <span className="ml-auto font-mono text-[var(--text-xs)] text-muted">{formatDate(entry.date, true)}</span>
                            </div>
                            <p className="mt-1 text-[var(--text-sm)] leading-[var(--leading-normal)] text-secondary">{entry.note}</p>
                          {entry.changes && entry.changes.length > 0 && (
                            <div className="mt-2 flex flex-col gap-1 rounded-lg border border-border bg-elevated px-3 py-2">
                                {entry.changes.map((change, i) => (
                                  <div key={i} className="flex flex-wrap items-center gap-1.5 font-mono text-[var(--text-xs)] text-muted">
                                  <span className="text-secondary">{change.field}</span>
                                  {change.from !== undefined && <span className="text-disabled">{change.secret ? "•".repeat(8) : change.from}</span>}
                                  {change.from !== undefined && change.to !== undefined && <span className="text-disabled">→</span>}
                                  {change.to !== undefined && <span className={change.secret ? "text-danger" : "text-primary"}>{change.secret ? "•".repeat(8) : change.to}</span>}
                                </div>
                              ))}
                            </div>
                          )}
                        </div>
                      );
                    })}
                  </div>
                </div>
              ))}
            </div>
          )}

          <div className="mt-4 flex items-center gap-2 text-[var(--text-xs)] text-muted">
            <RotateCcw size={13} />
            History is kept in the vault session and cleared when the vault is locked.
          </div>
        </div>
      </Content>

      <ConfirmDialog
        open={confirm}
        onClose={() => setConfirm(false)}
        onConfirm={() => {
          clearHistory();
          setConfirm(false);
        }}
        title="Clear password history?"
        description="This removes every history entry from the current session. This cannot be undone."
        confirmLabel="Clear history"
      />
    </div>
  );
}