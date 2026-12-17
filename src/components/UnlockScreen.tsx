import { useEffect, useMemo, useState } from "react";
import { AlertTriangle, Database, Lock, ShieldCheck } from "lucide-react";
import type { VaultFileOption } from "../lib/backend";
import { VAULT_FILES } from "../data/mock";
import { useApp } from "../store/AppContext";
import { Button } from "./ui/Button";
import { PasswordInput } from "./ui/PasswordInput";

const fallbackFiles = (): VaultFileOption[] =>
  VAULT_FILES.map((v) => ({ id: v.id, name: v.name, file: v.file, created: v.created, path: v.id }));

export function UnlockScreen() {
  const { unlocking, unlock, realMode, vaultFiles, selectVaultFile, vault } = useApp();
  const files = useMemo(
    () => (realMode && vaultFiles.length > 0 ? vaultFiles : fallbackFiles()),
    [realMode, vaultFiles],
  );
  const [selectedId, setSelectedId] = useState(files[0]?.id ?? "");

  useEffect(() => {
    if (files.some((f) => f.id === vault.id)) setSelectedId(vault.id);
  }, [files, vault.id]);
  const [password, setPassword] = useState("");
  const [error, setError] = useState<string | null>(null);

  const selected = files.find((f) => f.id === selectedId) ?? files[0];
  const preview = !realMode;

  const submit = async () => {
    setError(null);
    if (!password.trim()) {
      setError("Enter the master password.");
      return;
    }
    const ok = await unlock(password);
    if (!ok) setError("Incorrect master password. Try again.");
  };

  return (
    <div className="flex min-h-screen w-full items-center justify-center bg-bg px-5 py-10">
      <div className="w-full max-w-[420px]">
        <div className="mb-6 flex flex-col items-center text-center">
          <span className="mb-3.5 grid h-12 w-12 place-items-center rounded-xl border border-border-strong bg-elevated text-primary">
            <Lock size={22} />
          </span>
          <h1 className="text-2xl font-semibold tracking-[-0.02em]">KeyPassXD</h1>
          <p className="mt-1 text-[13px] text-muted">Unlock your vault to continue.</p>
        </div>

        <div className="rounded-xl border border-border bg-surface p-5 shadow-[var(--shadow)]">
          <div className="mb-4 flex items-center gap-2">
            <Database size={15} className="text-muted" />
            <span className="text-[11px] font-semibold uppercase tracking-[0.08em] text-muted">Vault</span>
          </div>

          <div className="flex flex-col gap-1.5">
            {files.map((f) => {
              const active = f.id === selected?.id;
              return (
                <button
                  key={f.id}
                  type="button"
                  onClick={() => {
                    setSelectedId(f.id);
                    setError(null);
                    if (realMode) selectVaultFile(f.id);
                  }}
                  aria-pressed={active}
                  className={`flex items-center gap-3 rounded-lg border px-3 py-2.5 text-left transition-colors duration-150 ${active ? "border-border-strong bg-hover" : "border-border bg-transparent hover:bg-hover/60"}`}
                >
                  <span className={active ? "text-primary" : "text-muted"}>
                    <ShieldCheck size={16} />
                  </span>
                  <span className="min-w-0 flex-1">
                    <span className="block truncate text-[13px] font-medium text-primary">{f.name}</span>
                    <span className="block truncate font-mono text-[11px] text-muted">{f.file}</span>
                  </span>
                  {active && <span className="h-1.5 w-1.5 shrink-0 rounded-full bg-primary" />}
                </button>
              );
            })}
          </div>

          <div className="mt-4">
            <label htmlFor="master-password" className="mb-1.5 block text-xs font-medium text-secondary">
              Master password
            </label>
            <PasswordInput
              id="master-password"
              value={password}
              onValueChange={setPassword}
              autoFocus
              autoComplete="current-password"
              placeholder="Enter master password"
            />
          </div>

          {error && (
            <div className="mt-3 flex items-start gap-2 rounded-lg border border-danger/40 bg-danger-dim px-3 py-2 text-[12px] leading-5 text-danger">
              <AlertTriangle size={14} className="mt-px shrink-0" />
              {error}
            </div>
          )}

          <Button className="mt-4 w-full" size="lg" loading={unlocking} onClick={submit} disabled={!password.trim()}>
            <Lock size={15} />
            {unlocking ? "Unlocking…" : "Unlock vault"}
          </Button>

          {preview && (
            <p className="mt-3 text-center text-[11.5px] leading-5 text-muted">
              Preview mode: any password unlocks the bundled demo vault. The real backend is not available in this build.
            </p>
          )}
          {realMode && (
            <p className="mt-3 text-center text-[11.5px] leading-5 text-muted">
              {files.length > 1 ? "Choose the vault you want to unlock." : "Use the master password for this vault."}
            </p>
          )}
        </div>

        <p className="mt-4 text-center text-[11px] text-disabled">
          {vault.name} · {vault.file}
        </p>
      </div>
    </div>
  );
}