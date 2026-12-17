import { useEffect, useRef, type ReactNode } from "react";
import { cn } from "../../lib/utils";
import { useApp } from "../../store/AppContext";
import { Sidebar } from "./Sidebar";
import { CredentialDetails } from "../credentials/CredentialDetails";
import { useDeleteCredential } from "../../hooks/useDeleteCredential";

const PANEL_ROUTES = ["overview", "items", "favorites", "recent"];

export function AppShell({ children }: { children: ReactNode }) {
  const { route, selected, isWide, isXl, panelOpen, navigate, togglePanel } = useApp();
  const mainRef = useRef<HTMLElement>(null);
  const { requestDelete, dialog } = useDeleteCredential();

  useEffect(() => {
    mainRef.current?.scrollTo({ top: 0 });
  }, [route]);

  const showPanel = panelOpen && isWide && !!selected && PANEL_ROUTES.includes(route);

  return (
    <div className="flex h-full w-full overflow-hidden">
      <Sidebar />
      <main className="flex min-w-0 flex-1 bg-bg">
        <section ref={mainRef} className="flex min-h-0 min-w-0 flex-1 flex-col overflow-y-auto">
          <div key={route} className="flex animate-fade-up flex-1 flex-col">
            {children}
          </div>
        </section>
        {showPanel && selected && (
          <aside className={cn("flex shrink-0 animate-slide-in flex-col border-l border-border bg-sidebar", isXl ? "w-[360px]" : "w-[320px]")}>
            <CredentialDetails
              credential={selected}
              onExpand={() => navigate("details", { select: selected.id })}
              onDelete={() => requestDelete(selected.id)}
              onClose={togglePanel}
            />
          </aside>
        )}
      </main>
      {dialog}
    </div>
  );
}