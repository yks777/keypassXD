import { useState, type ReactNode } from "react";
import {
  Boxes,
  Clock,
  Info,
  LayoutDashboard,
  PanelLeftClose,
  Pencil,
  Settings,
  Settings2,
  ShieldCheck,
  Star,
  Folder,
  Sparkle,
  History,
  LockOpen,
  ChevronRight,
  Database,
  Trash2,
  type LucideIcon,
} from "lucide-react";
import { useApp } from "../../store/AppContext";
import { cn } from "../../lib/utils";
import { LogoMark } from "../Logo";
import { Button } from "../ui/Button";
import { ConfirmDialog, Dialog } from "../ui/Dialog";
import { IconButton } from "../ui/IconButton";
import { Input } from "../ui/Input";
import { Dot } from "../ui/StatusIndicator";
import { Tooltip } from "../ui/Tooltip";
import type { Route } from "../../types";

function NavLabel({ children, collapsed }: { children: string; collapsed: boolean }) {
  if (collapsed) return <div className="mx-2 my-2 h-px rounded bg-border" />;
  return <div className="px-2 pb-[5px] pt-3.5 text-[var(--text-xs)] font-semibold uppercase tracking-[0.09em] text-muted">{children}</div>;
}

function NavItem({
  icon: Icon,
  label,
  count,
  active,
  collapsed,
  indent,
  onClick,
  trailing,
}: {
  icon: LucideIcon;
  label: string;
  count?: number;
  active?: boolean;
  collapsed?: boolean;
  indent?: boolean;
  onClick?: () => void;
  trailing?: ReactNode;
}) {
  const button = (
    <button
      type="button"
      onClick={onClick}
      aria-label={collapsed ? label : undefined}
      aria-current={active ? "page" : undefined}
      className={cn(
        "flex w-full items-center gap-[9px] rounded-md text-[var(--text-sm)] font-medium transition-colors duration-150",
        "hover:bg-hover hover:text-primary focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--focus-ring)]",
        collapsed ? "h-[34px] justify-center" : indent ? "h-7 pl-[33px] pr-2 text-[var(--text-xs)] font-normal" : "h-8 px-2",
        active ? "bg-hover text-primary" : "text-secondary",
      )}
    >
      <Icon size={16} className={cn("shrink-0 transition-colors", active ? "text-primary" : "text-muted")} />
      {!collapsed && <span className="flex-1 truncate text-left">{label}</span>}
      {!collapsed && count !== undefined && (
        <span className="font-mono text-[var(--text-xs)] tabular-nums text-muted">{count}</span>
      )}
      {!collapsed && trailing}
    </button>
  );
  if (!collapsed) return button;
  return (
    <Tooltip content={label} side="right" className="w-full justify-center">
      {button}
    </Tooltip>
  );
}

export function Sidebar() {
  const {
    route,
    navigate,
    categoryId,
    categories,
    categoryCounts,
    categoryBusy,
    renameCategory,
    deleteCategory,
    credentials,
    sidebarCollapsed,
    toggleSidebar,
    lock,
    vault,
    audit,
    openSettings,
    settingsTab,
  } = useApp();
  const [catsOpen, setCatsOpen] = useState(false);
  const [manageOpen, setManageOpen] = useState(false);
  const [renaming, setRenaming] = useState<string | null>(null);
  const [renameValue, setRenameValue] = useState("");
  const [pendingDelete, setPendingDelete] = useState<string | null>(null);
  const collapsed = sidebarCollapsed;

  const go = (r: Route) => () => navigate(r, { category: null, select: null });
  const favorites = credentials.filter((c) => c.favorite).length;
  const categoryActive = route === "items" && categoryId !== null;

  return (
    <aside
      className={cn(
        "flex h-full shrink-0 flex-col border-r border-border bg-sidebar transition-[width] duration-200 ease-out",
        collapsed ? "w-14" : "w-[230px]",
      )}
    >
      <div className={cn("flex items-center gap-2.5 pb-3 pt-4", collapsed ? "justify-center px-2" : "px-3.5")}>
        {collapsed ? (
          <Tooltip content="Expand sidebar" side="right">
            <button
              type="button"
              aria-label="Expand sidebar"
              onClick={toggleSidebar}
              className="grid h-[34px] w-[34px] place-items-center rounded-md text-primary transition-colors hover:bg-hover focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--focus-ring)]"
            >
              <LogoMark size={20} />
            </button>
          </Tooltip>
        ) : (
          <>
            <div className="flex min-w-0 flex-1 items-center gap-[9px]">
              <LogoMark size={20} className="shrink-0 text-primary" />
              <span className="truncate text-sm font-semibold tracking-[-0.01em]">
                KeyPass<span className="font-medium text-muted">XD</span>
              </span>
            </div>
            <Tooltip content="Collapse sidebar" side="bottom">
              <button
                type="button"
                aria-label="Collapse sidebar"
                onClick={toggleSidebar}
                className="inline-flex h-[var(--h-icon-sm)] w-[var(--h-icon-sm)] shrink-0 items-center justify-center rounded-md text-muted transition-colors hover:bg-hover hover:text-primary focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--focus-ring)]"
              >
                <PanelLeftClose size={15} />
              </button>
            </Tooltip>
          </>
        )}
      </div>

      <div className={cn("flex items-center gap-1.5 text-[11px] text-muted", collapsed ? "h-[34px] justify-center" : "px-3.5 pb-2.5")}>
        <Dot state="ok" pulse />
        {!collapsed && <span>Vault unlocked</span>}
      </div>

      <nav aria-label="Main" className={cn("flex-1 px-2.5 pb-3", collapsed ? "overflow-visible" : "overflow-y-auto overflow-x-hidden")}>
        <NavLabel collapsed={collapsed}>Vault</NavLabel>
        <NavItem icon={LayoutDashboard} label="Overview" active={route === "overview"} collapsed={collapsed} onClick={go("overview")} />
        <NavItem icon={Boxes} label="All Items" count={credentials.length} active={route === "items" && !categoryId} collapsed={collapsed} onClick={go("items")} />
        <NavItem icon={Star} label="Favorites" count={favorites} active={route === "favorites"} collapsed={collapsed} onClick={go("favorites")} />
        <NavItem icon={Clock} label="Recent" active={route === "recent"} collapsed={collapsed} onClick={go("recent")} />

        <div className="flex items-center gap-1">
          <Tooltip content="Categories" side="right" className={collapsed ? "w-full justify-center" : ""}>
            <button
              type="button"
              aria-label={collapsed ? "Categories" : undefined}
              onClick={() => {
                if (collapsed) {
                  toggleSidebar();
                  setCatsOpen(true);
                } else setCatsOpen((o) => !o);
              }}
              className={cn(
                "flex w-full items-center gap-[9px] rounded-md text-[13px] font-medium transition-colors duration-150",
                "hover:bg-hover hover:text-primary focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--focus-ring)]",
                collapsed ? "h-[34px] justify-center" : "h-8 px-2",
                categoryActive ? "bg-hover text-primary" : "text-secondary",
              )}
            >
              <Folder size={16} className={categoryActive ? "text-primary" : "text-muted"} />
              {!collapsed && <span className="flex-1 truncate text-left">Categories</span>}
              {!collapsed && (
                <ChevronRight size={13} className={cn("text-muted transition-transform duration-150", catsOpen && "rotate-90")} />
              )}
            </button>
          </Tooltip>
          {!collapsed && (
            <IconButton
              size="sm"
              label="Manage categories"
              icon={Settings2}
              onClick={() => setManageOpen(true)}
              className="-mr-1"
            />
          )}
        </div>
        {!collapsed && catsOpen && (
          <div className="animate-fade-in">
            {categories.length === 0 ? (
              <div className="px-3 py-2 text-[11.5px] text-muted">No categories yet</div>
            ) : (
              categories.map((category) => (
                <div key={category} className="group flex items-center">
                  <NavItem
                    indent
                    icon={Folder}
                    label={category}
                    count={categoryCounts[category] ?? 0}
                    active={route === "items" && categoryId === category}
                    onClick={() => navigate("items", { category, select: null })}
                  />
                  <div className="mr-1 hidden items-center gap-0.5 group-hover:flex">
                    <IconButton
                      size="sm"
                      label={`Rename ${category}`}
                      icon={Pencil}
                      onClick={() => {
                        setRenaming(category);
                        setRenameValue(category);
                      }}
                    />
                    <IconButton
                      size="sm"
                      label={`Delete ${category}`}
                      icon={Trash2}
                      onClick={() => setPendingDelete(category)}
                    />
                  </div>
                </div>
              ))
            )}
          </div>
        )}

        <NavLabel collapsed={collapsed}>Tools</NavLabel>
        <NavItem icon={Sparkle} label="Password Generator" active={route === "generator"} collapsed={collapsed} onClick={go("generator")} />
        <NavItem
          icon={ShieldCheck}
          label="Security Audit"
          count={audit.issues.length}
          active={route === "audit"}
          collapsed={collapsed}
          onClick={go("audit")}
        />
        <NavItem icon={History} label="Password History" active={route === "history"} collapsed={collapsed} onClick={go("history")} />

        <NavLabel collapsed={collapsed}>Application</NavLabel>
        <NavItem icon={Settings} label="Settings" active={route === "settings" && settingsTab !== "about"} collapsed={collapsed} onClick={() => openSettings("general")} />
        <NavItem icon={Info} label="About" active={route === "settings" && settingsTab === "about"} collapsed={collapsed} onClick={() => openSettings("about")} />
      </nav>

      <div className="shrink-0 border-t border-border p-3">
        <Tooltip content={collapsed ? `${vault.name} · ${vault.file}` : vault.file} side={collapsed ? "right" : "top"} className={cn("w-full", collapsed && "justify-center")}>
          <div className={cn("flex items-center gap-[9px] pb-2.5", collapsed ? "h-[34px] justify-center" : "px-1.5")}>
            <span className={cn("grid shrink-0 place-items-center rounded-md text-secondary", collapsed ? "h-[34px] w-[34px] border border-transparent" : "h-[30px] w-[30px] border border-border bg-surface")}>
              <Database size={16} />
            </span>
            {!collapsed && (
              <div className="min-w-0">
                <div className="truncate text-[12.5px] font-medium text-primary">{vault.name}</div>
                <div className="truncate font-mono text-[10.5px] text-muted">{vault.file}</div>
              </div>
            )}
          </div>
        </Tooltip>
        <Tooltip content="Lock vault (Ctrl/Cmd+L)" side={collapsed ? "right" : "top"} className="w-full">
          {collapsed ? (
            <button
              type="button"
              aria-label="Lock Vault"
              onClick={lock}
              className="flex h-[34px] w-full items-center justify-center rounded-md text-muted transition-colors hover:bg-hover hover:text-primary"
            >
              <LockOpen size={16} />
            </button>
          ) : (
            <button
              type="button"
              onClick={lock}
              className="flex h-[var(--h-btn-sm)] w-full items-center justify-center gap-[5px] rounded-md text-[12.5px] font-medium text-secondary transition-colors hover:bg-hover hover:text-primary focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--focus-ring)]"
            >
              <LockOpen size={14} />
              Lock Vault
            </button>
          )}
        </Tooltip>
      </div>

      <Dialog
        open={manageOpen}
        onClose={() => {
          setManageOpen(false);
          setRenaming(null);
          setPendingDelete(null);
        }}
        title="Categories"
        description="Categories are derived from your items. Rename or delete here; deleting moves items to Uncategorized."
        footer={<Button variant="ghost" onClick={() => setManageOpen(false)}>Done</Button>}
      >
        {categories.length === 0 ? (
          <p className="text-[13px] leading-5 text-muted">
            No categories yet. Create one by opening an item and choosing “New category…”.
          </p>
        ) : (
          <div className="flex flex-col gap-1">
            {categories.map((category) => (
              <div key={category} className="flex items-center gap-2 rounded-md px-2 py-1.5 hover:bg-hover">
                {renaming === category ? (
                  <>
                    <Input
                      autoFocus
                      value={renameValue}
                      onChange={(e) => setRenameValue(e.target.value)}
                      className="h-8 flex-1"
                      aria-label={`Rename ${category}`}
                    />
                    <Button
                      size="sm"
                      onClick={() => {
                        void renameCategory(category, renameValue);
                        setRenaming(null);
                      }}
                    >
                      Save
                    </Button>
                    <Button size="sm" variant="ghost" onClick={() => setRenaming(null)}>
                      Cancel
                    </Button>
                  </>
                ) : (
                  <>
                    <span className="min-w-0 flex-1 truncate text-[13px]">{category}</span>
                    <span className="font-mono text-[11px] text-muted">{categoryCounts[category] ?? 0}</span>
                    <IconButton
                      size="sm"
                      label={`Rename ${category}`}
                      icon={Pencil}
                      onClick={() => {
                        setRenaming(category);
                        setRenameValue(category);
                      }}
                    />
                    <IconButton
                      size="sm"
                      label={`Delete ${category}`}
                      icon={Trash2}
                      onClick={() => setPendingDelete(category)}
                    />
                  </>
                )}
              </div>
            ))}
          </div>
        )}
        {categoryBusy && <p className="text-[12px] text-muted">Updating categories…</p>}
      </Dialog>

      <ConfirmDialog
        open={pendingDelete !== null}
        onClose={() => setPendingDelete(null)}
        onConfirm={() => {
          const category = pendingDelete;
          setPendingDelete(null);
          if (category) void deleteCategory(category);
        }}
        title="Delete category?"
        description={
          pendingDelete
            ? `${categoryCounts[pendingDelete] ?? 0} item(s) will move to Uncategorized. This cannot be undone.`
            : undefined
        }
        confirmLabel="Delete category"
      />
    </aside>
  );
}