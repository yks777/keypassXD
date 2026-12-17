import type { ReactNode } from "react";
import {
  Database,
  Info,
  Lock,
  Palette,
  Settings as SettingsIcon,
  ShieldCheck,
} from "lucide-react";
import type { VaultFileOption } from "../../lib/backend";
import type { SettingsTab } from "../../types";
import { VAULT_FILES } from "../../data/mock";
import { useApp } from "../../store/AppContext";
import { Button } from "../ui/Button";
import { Select } from "../ui/Dropdown";
import { Tabs } from "../ui/Tabs";
import { Toggle } from "../ui/Toggle";
import { Content, PageHeader, Panel } from "../layout/PageHeader";

const FILES = (): VaultFileOption[] =>
  VAULT_FILES.map((v) => ({ id: v.id, name: v.name, file: v.file, created: v.created, path: v.id }));

const TABS: { id: SettingsTab; label: string; icon: typeof SettingsIcon }[] = [
  { id: "general", label: "General", icon: SettingsIcon },
  { id: "appearance", label: "Appearance", icon: Palette },
  { id: "security", label: "Security", icon: ShieldCheck },
  { id: "vault", label: "Vault", icon: Database },
  { id: "about", label: "About", icon: Info },
];

function Row({
  title,
  description,
  children,
}: {
  title: string;
  description?: string;
  children: ReactNode;
}) {
  return (
    <div className="flex items-center justify-between gap-4 border-t border-border py-3 first:border-t-0">
      <div className="min-w-0">
        <div className="text-[var(--text-sm)] font-medium text-primary">{title}</div>
        {description && <div className="mt-0.5 text-[var(--text-xs)] leading-[var(--leading-normal)] text-muted">{description}</div>}
      </div>
      {children}
    </div>
  );
}

export function SettingsScreen() {
  const {
    settings,
    updateSettings,
    settingsTab,
    openSettings,
    realMode,
    vaultFiles,
    selectVaultFile,
    lock,
    vault,
  } = useApp();
  const files = realMode && vaultFiles.length > 0 ? vaultFiles : FILES();
  const current = files.find((f) => f.path === settings.defaultVault) ?? files[0];

  const select = (id: string) => {
    selectVaultFile(id);
  };

  return (
    <div className="flex min-h-full flex-1 flex-col">
      <PageHeader
        title="Settings"
        description="Manage the vault, appearance, security, and application behavior."
        actions={
          <Button variant="secondary" leading={<Lock size={15} />} onClick={lock}>
            Lock vault
          </Button>
        }
      />
      <Content className="flex-1">
        <div className="mx-auto grid w-full max-w-[1080px] gap-5 pb-8 md:grid-cols-[210px_1fr] md:items-start">
          <Tabs
            orientation="vertical"
            value={settingsTab}
            onChange={(tab) => openSettings(tab)}
            tabs={TABS.map((t) => ({ id: t.id, label: t.label, icon: t.icon }))}
          />

          <div className="min-w-0">
            {settingsTab === "general" && (
              <Panel title="General">
                <div className="px-[18px] py-3.5">
                  <Row title="Language" description="Interface language and date formats.">
                    <Select
                      value={settings.language}
                      onChange={(language) => updateSettings({ language })}
                      options={[
                        { value: "en-US", label: "English (US)" },
                        { value: "pt-BR", label: "Português (BR)" },
                        { value: "es-ES", label: "Español" },
                      ]}
                    />
                  </Row>
                  <Row title="Default vault" description="Selected when the application starts.">
                    <Select
                      value={current?.path ?? ""}
                      onChange={select}
                      options={files.map((f) => ({ value: f.path, label: f.name }))}
                    />
                  </Row>
                  <Row title="Show usernames" description="Display usernames in the item list and details.">
                    <Toggle checked={settings.showUsernames} onChange={(showUsernames) => updateSettings({ showUsernames })} label="Show usernames" />
                  </Row>
                  <Row title="Confirm deletions" description="Ask before removing an item from the vault.">
                    <Toggle checked={settings.confirmDelete} onChange={(confirmDelete) => updateSettings({ confirmDelete })} label="Confirm deletions" />
                  </Row>
                  <Row title="Automatic backups" description="Create backups before saving and on a schedule.">
                    <Toggle checked={settings.autoBackup} onChange={(autoBackup) => updateSettings({ autoBackup })} label="Automatic backups" />
                  </Row>
                </div>
              </Panel>
            )}

            {settingsTab === "appearance" && (
              <Panel title="Appearance">
                <div className="px-[18px] py-3.5">
                  <Row title="Theme" description="Use the system theme or choose light or dark.">
                    <Select
                      value={settings.theme}
                      onChange={(theme) => updateSettings({ theme: theme as typeof settings.theme })}
                      options={[
                        { value: "dark", label: "Dark" },
                        { value: "light", label: "Light" },
                        { value: "system", label: "System" },
                      ]}
                    />
                  </Row>
                  <Row title="Density" description="Tighter spacing for more items on screen.">
                    <Select
                      value={settings.density}
                      onChange={(density) => updateSettings({ density: density as typeof settings.density })}
                      options={[
                        { value: "comfortable", label: "Comfortable" },
                        { value: "compact", label: "Compact" },
                      ]}
                    />
                  </Row>
                  <Row title="Sidebar" description="Collapse the sidebar or adapt it to the window width.">
                    <Select
                      value={settings.sidebar}
                      onChange={(sidebar) => updateSettings({ sidebar: sidebar as typeof settings.sidebar })}
                      options={[
                        { value: "auto", label: "Auto" },
                        { value: "expanded", label: "Expanded" },
                        { value: "collapsed", label: "Collapsed" },
                      ]}
                    />
                  </Row>
                  <Row title="Reduce motion" description="Disable animations and transitions.">
                    <Toggle checked={settings.reduceMotion} onChange={(reduceMotion) => updateSettings({ reduceMotion })} label="Reduce motion" />
                  </Row>
                </div>
              </Panel>
            )}

            {settingsTab === "security" && (
              <Panel title="Security">
                <div className="px-[18px] py-3.5">
                  <Row title="Auto-lock" description="Lock the vault after a period of inactivity.">
                    <Toggle checked={settings.autoLock} onChange={(autoLock) => updateSettings({ autoLock })} label="Auto-lock" />
                  </Row>
                  <Row title="Lock timeout" description="Minutes of inactivity before the vault locks.">
                    <Select
                      value={settings.lockTimeout}
                      onChange={(lockTimeout) => updateSettings({ lockTimeout })}
                      options={["1", "5", "10", "15", "30", "60"].map((v) => ({ value: v, label: `${v} minute${v === "1" ? "" : "s"}` }))}
                      disabled={!settings.autoLock}
                    />
                  </Row>
                  <Row title="Clipboard clear" description="Clear copied secrets after a delay.">
                    <Select
                      value={settings.clipboardTimeout}
                      onChange={(clipboardTimeout) => updateSettings({ clipboardTimeout })}
                      options={["0", "15", "30", "60", "120", "300"].map((v) => ({ value: v, label: v === "0" ? "Never" : `${v} seconds` }))}
                    />
                  </Row>
                  <Row title="Reveal passwords by default" description="Start items with passwords visible.">
                    <Toggle checked={settings.revealByDefault} onChange={(revealByDefault) => updateSettings({ revealByDefault })} label="Reveal passwords by default" />
                  </Row>
                  <Row title="Reveal on focus" description="Show passwords when the window regains focus.">
                    <Toggle checked={settings.revealOnFocus} onChange={(revealOnFocus) => updateSettings({ revealOnFocus })} label="Reveal on focus" />
                  </Row>
                  <Row title="Lock now" description="Lock the active vault and clear it from memory.">
                    <Button variant="secondary" size="sm" leading={<Lock size={14} />} onClick={lock}>
                      Lock vault
                    </Button>
                  </Row>
                </div>
              </Panel>
            )}

            {settingsTab === "vault" && (
              <div className="flex flex-col gap-4">
                <Panel title="Current vault">
                  <div className="flex items-start gap-3 px-[18px] py-4">
                    <span className="grid h-10 w-10 shrink-0 place-items-center rounded-lg border border-border bg-elevated text-primary">
                      <Database size={18} />
                    </span>
                    <div className="min-w-0 flex-1">
                    <div className="flex flex-wrap items-center gap-2">
                      <span className="text-[var(--text-lg)] font-medium text-primary">{vault.name}</span>
                      <span className="text-[var(--text-xs)] text-muted">{realMode ? "Local backend" : "Preview"}</span>
                    </div>
                    <p className="mt-1 truncate font-mono text-[var(--text-xs)] text-muted">{vault.file}</p>
                    {realMode && <p className="mt-1 break-all font-mono text-[var(--text-xs)] text-muted">{vault.id}</p>}
                    </div>
                  </div>
                </Panel>

                <Panel title="Vault files" action={<span className="text-[var(--text-xs)] text-muted">{files.length} found</span>}>
                  <div className="flex flex-col gap-1 p-2">
                    {files.map((f) => {
                      const active = f.path === current?.path;
                      return (
                        <button
                          key={f.path}
                          type="button"
                          onClick={() => select(f.path)}
                          className={`flex items-center gap-3 rounded-lg px-3 py-2.5 text-left transition-colors duration-150 ${active ? "bg-hover text-primary" : "hover:bg-hover/60"}`}
                        >
                          <Database size={15} className={active ? "text-primary" : "text-muted"} />
                          <span className="min-w-0 flex-1">
                            <span className="block truncate text-[var(--text-sm)] font-medium text-primary">{f.name}</span>
                            <span className="block truncate font-mono text-[var(--text-xs)] text-muted">{f.file}</span>
                          </span>
                          {active && <span className="h-1.5 w-1.5 shrink-0 rounded-full bg-primary" />}
                        </button>
                      );
                    })}
                  </div>
                </Panel>

                <div className="rounded-lg border border-border bg-surface px-[18px] py-3.5">
                  <div className="flex items-center gap-2 text-secondary">
                    <ShieldCheck size={14} className="text-muted" />
                    <span className="text-[var(--text-xs)] font-medium">{realMode ? "Backend connected" : "Preview mode"}</span>
                  </div>
                  <p className="mt-1 text-[var(--text-xs)] leading-[var(--leading-normal)] text-muted">
                    {realMode
                      ? "Vaults are listed from the configured directory. Unlock a different file to switch."
                      : "The bundled demo data is shown because no Tauri backend is available in this build."}
                  </p>
                </div>
              </div>
            )}

            {settingsTab === "about" && (
              <Panel title="About KeyPassXD">
                <div className="flex flex-col gap-3 px-[18px] py-4">
                  <div className="flex items-center gap-3">
                    <span className="grid h-11 w-11 place-items-center rounded-xl border border-border-strong bg-elevated text-primary">
                      <Lock size={20} />
                    </span>
                    <div>
                      <div className="text-[var(--text-lg)] font-semibold">KeyPassXD</div>
                      <div className="text-[var(--text-xs)] text-muted">Version 0.1.0 · Local-first password manager</div>
                    </div>
                  </div>
                  <p className="text-[var(--text-sm)] leading-[var(--leading-normal)] text-secondary">
                    KeyPassXD is a local, KDBX-compatible password manager. Vaults are encrypted at rest and
                    secrets are copied only when you ask for them.
                  </p>
                  <div className="flex flex-wrap gap-2">
                    <span className="rounded-md border border-border bg-elevated px-2 py-1 font-mono text-[var(--text-xs)] text-muted">React 19</span>
                    <span className="rounded-md border border-border bg-elevated px-2 py-1 font-mono text-[var(--text-xs)] text-muted">TypeScript</span>
                    <span className="rounded-md border border-border bg-elevated px-2 py-1 font-mono text-[var(--text-xs)] text-muted">Tauri 2</span>
                    <span className="rounded-md border border-border bg-elevated px-2 py-1 font-mono text-[var(--text-xs)] text-muted">Rust</span>
                  </div>
                  <div className="mt-1 border-t border-border pt-3 text-[var(--text-xs)] leading-[var(--leading-normal)] text-muted">
                    <div className="mb-1 font-medium text-secondary">Shortcuts</div>
                    <div>Ctrl/Cmd + L — lock the vault</div>
                  </div>
                </div>
              </Panel>
            )}
          </div>
        </div>
      </Content>
    </div>
  );
}