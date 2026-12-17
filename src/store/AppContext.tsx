import {
  createContext,
  useCallback,
  useContext,
  useEffect,
  useMemo,
  useRef,
  useState,
  type ReactNode,
} from "react";
import type {
  AuditIssue,
  AuditSummary,
  Credential,
  CredentialInput,
  HistoryChange,
  HistoryEntry,
  HistoryType,
  IssueType,
  Route,
  Settings,
  SettingsTab,
  ToastItem,
  ToastVariant,
} from "../types";
import { DEFAULT_SETTINGS } from "../types";
import { initialCredentials, initialHistory, VAULT_FILES } from "../data/mock";
import { isReservedCategory, normalizeCategory, uniqueCategories } from "../data/categories";
import { useMediaQuery } from "../hooks/useMediaQuery";
import { copyText, nowIso, sleep, uid } from "../lib/utils";
import { strengthOf } from "../lib/password";
import {
  auditFromReports,
  copySecretCommand,
  credentialToInput,
  deleteCredentialCommand,
  getBackendSettings,
  getBackendVaultInfo,
  getReports,
  getVaultFiles,
  isTauri,
  loadCredential,
  loadHistory,
  loadTree,
  lockVault,
  mapSettings,
  saveCredential as saveCredentialReal,
  setFavoriteCommand,
  setCategoryCommand,
  unlockVault,
  updateBackendSettings,
  type VaultFileOption,
} from "../lib/backend";

/* ------------------------------------------------------------------ */
/*  Types                                                              */
/* ------------------------------------------------------------------ */
export interface VaultInfo {
  id: string;
  name: string;
  file: string;
  created: string;
}

interface ToastInput {
  title: string;
  description?: string;
  variant?: ToastVariant;
  action?: ToastItem["action"];
  duration?: number;
}

interface NavigateOptions {
  select?: string | null;
  category?: string | null;
}

interface AppContextValue {
  vault: VaultInfo;
  vaultFiles: VaultFileOption[];
  realMode: boolean;
  selectVaultFile: (id: string) => void;
  locked: boolean;
  unlocking: boolean;
  unlock: (password: string) => Promise<boolean>;
  lock: () => void;
  route: Route;
  navigate: (route: Route, opts?: NavigateOptions) => void;
  backFromDetails: () => void;
  categoryId: string | null;
  categories: string[];
  categoryCounts: Record<string, number>;
  categoryBusy: boolean;
  renameCategory: (from: string, to: string) => Promise<void>;
  deleteCategory: (category: string) => Promise<void>;
  selectedId: string | null;
  select: (id: string | null) => void;
  selected: Credential | undefined;
  editingId: string | null;
  openEdit: (id: string) => Promise<void>;
  openNew: (prefill?: Partial<CredentialInput>) => void;
  newItemPrefill: Partial<CredentialInput> | null;
  clearPrefill: () => void;
  credentials: Credential[];
  history: HistoryEntry[];
  clearHistory: () => void;
  settings: Settings;
  updateSettings: (patch: Partial<Settings>) => void;
  settingsTab: SettingsTab;
  openSettings: (tab: SettingsTab) => void;
  sidebarCollapsed: boolean;
  toggleSidebar: () => void;
  panelOpen: boolean;
  togglePanel: () => void;
  isWide: boolean;
  isXl: boolean;
  toasts: ToastItem[];
  toast: (t: ToastInput) => string;
  dismissToast: (id: string) => void;
  copy: (text: string, label: string) => void;
  toggleFavorite: (id: string) => void;
  saveCredential: (input: CredentialInput, id: string | null) => void;
  deleteCredential: (id: string) => void;
  audit: AuditSummary;
}

const PANEL_ROUTES: Route[] = ["overview", "items", "favorites", "recent"];

/* ------------------------------------------------------------------ */
/*  Audit                                                              */
/* ------------------------------------------------------------------ */
function computeIssues(c: Credential, all: Credential[]): IssueType[] {
  if (!c.password) return [];
  const issues: IssueType[] = [];
  if (strengthOf(c.password).score <= 1) issues.push("weak");
  if (all.some((o) => o.id !== c.id && o.password === c.password)) issues.push("reused");
  if (Date.now() - new Date(c.modifiedAt).getTime() > 365 * 86_400_000) issues.push("old");
  return issues;
}

function buildAudit(credentials: Credential[]): AuditSummary {
  const issues: AuditIssue[] = [];
  let fair = 0;
  let strong = 0;
  for (const c of credentials) {
    const list = computeIssues(c, credentials);
    const s = strengthOf(c.password);
    if (s.score === 2) fair += 1;
    if (list.length === 0) strong += 1;
    const siblings = credentials.filter((o) => o.id !== c.id && o.password === c.password).map((o) => o.name);
    const months = Math.floor((Date.now() - new Date(c.modifiedAt).getTime()) / (30 * 86_400_000));
    for (const type of list) {
      const description =
        type === "weak"
          ? "Short or predictable password. Replace it with a generated one."
          : type === "reused"
            ? `Same password as ${siblings.join(", ")}. A single breach exposes all of them.`
            : `Unchanged for ${months} months. Consider rotating it.`;
      issues.push({ credential: c, type, description });
    }
  }
  const weak = issues.filter((i) => i.type === "weak").length;
  const reused = issues.filter((i) => i.type === "reused").length;
  const old = issues.filter((i) => i.type === "old").length;
  const score = Math.round(Math.max(0, Math.min(100, 100 - weak * 2 - reused * 2.5 - old * 1.5)));
  const label = score >= 80 ? "Good" : score >= 60 ? "Needs attention" : "At risk";
  const variant = score >= 80 ? "ok" : score >= 60 ? "warning" : "danger";
  const order: IssueType[] = ["weak", "reused", "old"];
  issues.sort((a, b) => order.indexOf(a.type) - order.indexOf(b.type) || a.credential.name.localeCompare(b.credential.name));
  return { total: credentials.length, strong, weak, fair, reused, old, score, label, variant, issues };
}

const HISTORY_LABELS: Record<HistoryType, { label: string; badge: "" | "warning" | "ok" | "danger" }> = {
  created: { label: "Created", badge: "ok" },
  modified: { label: "Details updated", badge: "" },
  "password-changed": { label: "Password changed", badge: "warning" },
  deleted: { label: "Deleted", badge: "danger" },
};

export const historyTypeInfo = (type: HistoryType) => HISTORY_LABELS[type];

/* ------------------------------------------------------------------ */
/*  Provider                                                           */
/* ------------------------------------------------------------------ */
const AppContext = createContext<AppContextValue | null>(null);

export function AppProvider({ children }: { children: ReactNode }) {
  const [vaultId, setVaultId] = useState("personal");
  const [vaultFiles, setVaultFiles] = useState<VaultFileOption[]>([]);
  const [realMode, setRealMode] = useState(false);
  const [realVaultPath, setRealVaultPath] = useState<string | null>(null);
  const [realAudit, setRealAudit] = useState<AuditSummary | null>(null);
  const [locked, setLocked] = useState(true);
  const [unlocking, setUnlocking] = useState(false);
  const [route, setRoute] = useState<Route>("overview");
  const [categoryId, setCategoryId] = useState<string | null>(null);
  const [categoryBusy, setCategoryBusy] = useState(false);
  const [selectedId, setSelectedId] = useState<string | null>(null);
  const [editingId, setEditingId] = useState<string | null>(null);
  const [prefill, setPrefill] = useState<Partial<CredentialInput> | null>(null);
  const [panelOpen, setPanelOpen] = useState(false);
  const [settingsTab, setSettingsTab] = useState<SettingsTab>("general");
  const [credentials, setCredentials] = useState<Credential[]>(() => initialCredentials());
  const [history, setHistory] = useState<HistoryEntry[]>(initialHistory);
  const [settings, setSettings] = useState<Settings>(DEFAULT_SETTINGS);
  const [toasts, setToasts] = useState<ToastItem[]>([]);
  const isWide = useMediaQuery("(min-width: 1024px)");
  const isXl = useMediaQuery("(min-width: 1360px)");
  const detailsReturn = useRef<Route>("items");
  const lastDeleted = useRef<{ credential: Credential; input: CredentialInput; historyId: string } | null>(null);
  const attemptedDetails = useRef(new Set<string>());
  const rootGroupIdRef = useRef("personal");

  const vault = useMemo<VaultInfo>(() => {
    if (realMode && realVaultPath) {
      const file = vaultFiles.find((v) => v.path === realVaultPath);
      if (file) return { id: file.path, name: file.name, file: file.file, created: file.created };
    }
    return VAULT_FILES.find((v) => v.id === vaultId) ?? VAULT_FILES[0];
  }, [realMode, realVaultPath, vaultFiles, vaultId]);

  /* ----------------------------- toasts ----------------------------- */
  const dismissToast = useCallback((id: string) => {
    setToasts((prev) => prev.filter((t) => t.id !== id));
  }, []);

  const toast = useCallback(
    (t: ToastInput): string => {
      const id = uid();
      setToasts((prev) => [...prev.slice(-2), { ...t, id, variant: t.variant ?? "default" }]);
      window.setTimeout(() => dismissToast(id), t.duration ?? 2800);
      return id;
    },
    [dismissToast],
  );

  /* ------------------------- backend bootstrap ---------------------- */
  const enterReal = useCallback(async (path: string) => {
    const { root, credentials: creds } = await loadTree();
    rootGroupIdRef.current = root.id;
    attemptedDetails.current.clear();
    setCredentials(creds);
    setRealMode(true);
    setRealVaultPath(path);
    setLocked(false);
    const [history, reports] = await Promise.all([loadHistory(creds), getReports()]);
    setHistory(history);
    setRealAudit(auditFromReports(creds, reports));
    try {
      const settings = await getBackendSettings();
      setSettings(mapSettings(settings, path));
    } catch {
      // Keep the preview defaults if settings are unavailable.
    }
    setSelectedId(creds[0]?.id ?? null);
    setEditingId(null);
    setPrefill(null);
    setRoute("overview");
  }, []);

  useEffect(() => {
    let alive = true;
    (async () => {
      if (!isTauri()) {
        if (alive) setRealMode(false);
        return;
      }
      try {
        const files = await getVaultFiles();
        if (!alive) return;
        if (files.length === 0) return;
        setVaultFiles(files);
        setRealMode(true);
        setRealVaultPath(files[0].path);
        try {
          const info = await getBackendVaultInfo();
          if (info.open && !info.locked && info.path === files[0].path) {
            await enterReal(files[0].path);
          }
        } catch {
          // The unlock screen will ask for the master password.
        }
      } catch {
        // No backend or no vaults: stay on the bundled preview.
      }
    })();
    return () => {
      alive = false;
    };
  }, [enterReal]);

  /* ----------------------------- vault ------------------------------ */
  const unlock = useCallback(
    async (password: string): Promise<boolean> => {
      if (!password) return false;
      if (realMode && realVaultPath) {
        setUnlocking(true);
        try {
          await unlockVault(realVaultPath, password);
          await enterReal(realVaultPath);
          return true;
        } catch {
          return false;
        } finally {
          setUnlocking(false);
        }
      }
      setUnlocking(true);
      await sleep(900);
      setUnlocking(false);
      setLocked(false);
      setRoute("overview");
      setSelectedId(credentials[0]?.id ?? null);
      toast({ title: "Vault unlocked", variant: "success" });
      return true;
    },
    [realMode, realVaultPath, credentials, toast, enterReal],
  );

  const lock = useCallback(() => {
    if (realMode) {
      void lockVault();
      setCredentials([]);
      setHistory([]);
      setRealAudit(null);
      attemptedDetails.current.clear();
    }
    setLocked(true);
    setSelectedId(null);
    setEditingId(null);
    setPrefill(null);
    setRoute("overview");
  }, [realMode]);

  const selectVaultFile = useCallback(
    (id: string) => {
      if (realMode) {
        if (!locked) lock();
        setRealVaultPath(id);
        const file = vaultFiles.find((v) => v.path === id);
        if (file) setSettings((prev) => ({ ...prev, defaultVault: file.path }));
      } else {
        setVaultId(id);
        setSettings((prev) => ({ ...prev, defaultVault: id }));
      }
    },
    [realMode, locked, vaultFiles, lock],
  );

  /* -------------------------- navigation ---------------------------- */
  const navigate = useCallback(
    (next: Route, opts?: NavigateOptions) => {
      if (opts?.select !== undefined) setSelectedId(opts.select);
      if (opts?.category !== undefined) setCategoryId(opts.category);
      if (next === "details" && route !== "details") detailsReturn.current = route;
      setRoute(next);
    },
    [route],
  );

  const backFromDetails = useCallback(() => setRoute(detailsReturn.current), []);

  const select = useCallback(
    (id: string | null) => {
      setSelectedId(id);
      if (id && !isWide && PANEL_ROUTES.includes(route)) {
        detailsReturn.current = route;
        setRoute("details");
      }
    },
    [isWide, route],
  );

  const openEdit = useCallback(
    async (id: string) => {
      setEditingId(id);
      if (realMode) {
        try {
          const full = await loadCredential(id);
          setCredentials((prev) => prev.map((c) => (c.id === id ? full : c)));
        } catch {
          // Keep the summary if the detail cannot be loaded.
        }
      }
      setRoute("edit");
    },
    [realMode],
  );

  const openNew = useCallback((p?: Partial<CredentialInput>) => {
    setEditingId(null);
    setPrefill(p ?? null);
    setRoute("new");
  }, []);

  const clearPrefill = useCallback(() => setPrefill(null), []);

  const openSettings = useCallback((tab: SettingsTab) => {
    setSettingsTab(tab);
    setRoute("settings");
  }, []);

  /* ---------------------------- settings ---------------------------- */
  const updateSettings = useCallback(
    (patch: Partial<Settings>) => {
      setSettings((prev) => ({ ...prev, ...patch }));
      if (realMode && realVaultPath) {
        void updateBackendSettings(patch).catch((err) =>
          toast({ title: "Could not save settings", description: String(err), variant: "error" }),
        );
      }
    },
    [realMode, realVaultPath, toast],
  );

  useEffect(() => {
    const root = document.documentElement;
    const mql = window.matchMedia("(prefers-color-scheme: light)");
    const apply = () => {
      root.dataset.theme = settings.theme === "system" ? (mql.matches ? "light" : "dark") : settings.theme;
    };
    apply();
    if (settings.theme === "system") {
      mql.addEventListener("change", apply);
      return () => mql.removeEventListener("change", apply);
    }
  }, [settings.theme]);

  useEffect(() => {
    document.documentElement.dataset.density = settings.density;
  }, [settings.density]);

  useEffect(() => {
    if (settings.reduceMotion) document.documentElement.setAttribute("data-no-motion", "");
    else document.documentElement.removeAttribute("data-no-motion");
  }, [settings.reduceMotion]);

  const sidebarCollapsed = settings.sidebar === "collapsed" || (settings.sidebar === "auto" && !isWide);

  const toggleSidebar = useCallback(() => {
    setSettings((prev) => ({ ...prev, sidebar: sidebarCollapsed ? "expanded" : "collapsed" }));
  }, [sidebarCollapsed]);

  const togglePanel = useCallback(() => setPanelOpen((v) => !v), []);

  /* --------------------------- clipboard ---------------------------- */
  const copy = useCallback(
    (text: string, label: string) => {
      if (realMode && realVaultPath) {
        void copySecretCommand(text, realVaultPath, Number(settings.clipboardTimeout))
          .then(() => {
            const seconds = Number(settings.clipboardTimeout);
            toast({
              title:
                seconds > 0 ? `${label} copied · clears in ${seconds}s` : `${label} copied to clipboard`,
              variant: "success",
            });
          })
          .catch(() => toast({ title: `Could not copy ${label.toLowerCase()}`, variant: "error" }));
        return;
      }
      void copyText(text).then((ok) => {
        if (!ok) {
          toast({ title: `Could not copy ${label.toLowerCase()}`, variant: "error" });
          return;
        }
        const seconds = Number(settings.clipboardTimeout);
        toast({
          title:
            seconds > 0 ? `${label} copied · clears in ${seconds}s` : `${label} copied to clipboard`,
          variant: "success",
        });
      });
    },
    [realMode, realVaultPath, settings.clipboardTimeout, toast],
  );

  /* ---------------------------- mutations --------------------------- */
  const pushHistory = useCallback((entry: Omit<HistoryEntry, "id">) => {
    setHistory((prev) => [{ ...entry, id: uid() }, ...prev].slice(0, 200));
  }, []);

  const refreshReal = useCallback(
    async (
      targetId: string | null,
      input: CredentialInput,
      type: HistoryType,
      note: string,
      changes?: HistoryChange[],
    ) => {
      const { credentials: creds } = await loadTree();
      setCredentials(creds);
      setRealAudit(auditFromReports(creds, await getReports()));
      pushHistory({
        credentialId: targetId ?? "",
        credentialName: input.name,
        category: input.category,
        type,
        note,
        date: nowIso(),
        changes,
      });
      if (targetId) setSelectedId(targetId);
    },
    [pushHistory],
  );

  const toggleFavorite = useCallback(
    (id: string) => {
      if (realMode && realVaultPath) {
        const target = credentials.find((c) => c.id === id);
        if (!target) return;
        const next = !target.favorite;
        void setFavoriteCommand(id, next)
          .then(() => {
            setCredentials((prev) => prev.map((c) => (c.id === id ? { ...c, favorite: next } : c)));
          })
          .catch((err) => toast({ title: "Could not update favorite", description: String(err), variant: "error" }));
        return;
      }
      setCredentials((prev) => prev.map((c) => (c.id === id ? { ...c, favorite: !c.favorite } : c)));
    },
    [realMode, realVaultPath, credentials, toast],
  );

  const saveCredential = useCallback(
    (input: CredentialInput, id: string | null) => {
      if (realMode && realVaultPath) {
        const existing = id ? credentials.find((c) => c.id === id) : undefined;
        void (async () => {
          try {
            const saved = await saveCredentialReal(input, id, rootGroupIdRef.current, existing?.favorite);
            const cryptoChanges: HistoryChange[] = input.crypto
              ? [
                  { field: "Network", to: input.crypto.network },
                  { field: "Wallet Software", to: input.crypto.walletSoftware },
                  { field: "Public Address", to: input.crypto.publicAddress },
                  input.crypto.recoveryPhrase && { field: "Recovery Phrase", to: input.crypto.recoveryPhrase, secret: true },
                  input.crypto.walletPassphrase && { field: "Wallet Passphrase", to: input.crypto.walletPassphrase, secret: true },
                ].filter(Boolean) as HistoryChange[]
              : [];
            const type: HistoryType = id
              ? existing?.password !== input.password || cryptoChanges.some((c) => c.secret)
                ? "password-changed"
                : "modified"
              : "created";
            const changes: HistoryChange[] = id ? cryptoChanges : [
              { field: "Password", to: input.password, secret: true },
              ...cryptoChanges,
            ];
            await refreshReal(
              saved.id,
              input,
              type,
              type === "password-changed" ? "Password rotated." : type === "created" ? "Initial entry." : "Details edited.",
              changes.length > 0 ? changes : undefined,
            );
            navigate("items", { select: saved.id, category: null });
          } catch (err) {
            toast({ title: "Could not save item", description: String(err), variant: "error" });
          }
        })();
        return;
      }

      const stamp = nowIso();
      let targetId = id;
      if (id) {
        const existing = credentials.find((c) => c.id === id);
        if (!existing) return;
        const changes: HistoryChange[] = [];
        if (existing.password !== input.password) changes.push({ field: "Password", from: existing.password, to: input.password, secret: true });
        if (existing.username !== input.username) changes.push({ field: "Username", from: existing.username, to: input.username });
        if (existing.url !== input.url) changes.push({ field: "Website", from: existing.url, to: input.url });
        if (existing.crypto?.network !== input.crypto?.network) changes.push({ field: "Network", from: existing.crypto?.network, to: input.crypto?.network });
        if (existing.crypto?.walletSoftware !== input.crypto?.walletSoftware) changes.push({ field: "Wallet Software", from: existing.crypto?.walletSoftware, to: input.crypto?.walletSoftware });
        if (existing.crypto?.recoveryPhrase !== input.crypto?.recoveryPhrase) changes.push({ field: "Recovery Phrase", from: existing.crypto?.recoveryPhrase, to: input.crypto?.recoveryPhrase, secret: true });
        if (existing.crypto?.walletPassphrase !== input.crypto?.walletPassphrase) changes.push({ field: "Wallet Passphrase", from: existing.crypto?.walletPassphrase, to: input.crypto?.walletPassphrase, secret: true });
        const type: HistoryType = changes.some((c) => c.secret) ? "password-changed" : "modified";
        if (changes.length > 0) {
          pushHistory({
            credentialId: id,
            credentialName: input.name,
            category: input.category,
            type,
            note: type === "password-changed" ? "Password rotated." : "Details edited.",
            date: stamp,
            changes,
          });
        }
        setCredentials((prev) => prev.map((c) => (c.id === id ? { ...c, ...input, modifiedAt: stamp } : c)));
        toast({ title: "Changes saved", variant: "success" });
      } else {
        const newId = uid();
        targetId = newId;
        setCredentials((prev) => [
          { ...input, id: newId, favorite: false, createdAt: stamp, modifiedAt: stamp },
          ...prev,
        ]);
        const changes: HistoryChange[] = [{ field: "Password", to: input.password, secret: true }];
        if (input.crypto) {
          if (input.crypto.network) changes.push({ field: "Network", to: input.crypto.network });
          if (input.crypto.walletSoftware) changes.push({ field: "Wallet Software", to: input.crypto.walletSoftware });
          if (input.crypto.publicAddress) changes.push({ field: "Public Address", to: input.crypto.publicAddress });
          if (input.crypto.recoveryPhrase) changes.push({ field: "Recovery Phrase", to: input.crypto.recoveryPhrase, secret: true });
          if (input.crypto.walletPassphrase) changes.push({ field: "Wallet Passphrase", to: input.crypto.walletPassphrase, secret: true });
        }
        pushHistory({
          credentialId: targetId,
          credentialName: input.name,
          category: input.category,
          type: "created",
          note: "Initial entry.",
          date: stamp,
          changes,
        });
        toast({ title: "Item created", variant: "success" });
      }
      setEditingId(null);
      setPrefill(null);
      navigate("items", { select: targetId, category: null });
    },
    [realMode, realVaultPath, credentials, navigate, refreshReal, toast, pushHistory],
  );

  const restoreDeleted = useCallback(
    async (entry: { credential: Credential; input: CredentialInput; historyId: string } | null) => {
      if (!entry) return;
      if (realMode && realVaultPath) {
        try {
          const saved = await saveCredentialReal(entry.input, null, rootGroupIdRef.current, false);
          const { credentials: creds } = await loadTree();
          setCredentials(creds);
          setRealAudit(auditFromReports(creds, await getReports()));
          setHistory((prev) => prev.filter((h) => h.id !== entry.historyId));
          lastDeleted.current = null;
          toast({ title: "Restored", variant: "success" });
          void saved;
        } catch (err) {
          toast({ title: "Could not restore item", description: String(err), variant: "error" });
        }
        return;
      }
      setCredentials((prev) => [entry.credential, ...prev]);
      setHistory((prev) => prev.filter((h) => h.id !== entry.historyId));
      lastDeleted.current = null;
      toast({ title: "Restored", variant: "success" });
    },
    [realMode, realVaultPath, toast],
  );

  const deleteCredential = useCallback(
    (id: string) => {
      const existing = credentials.find((c) => c.id === id);
      if (!existing) return;

      const perform = async (credential: Credential) => {
        if (realMode && realVaultPath) {
          const input = credentialToInput(credential);
          try {
            await deleteCredentialCommand(id);
            const { credentials: creds } = await loadTree();
            setCredentials(creds);
            setRealAudit(auditFromReports(creds, await getReports()));
            const historyId = uid();
            const entry: HistoryEntry = {
              id: historyId,
              credentialId: id,
              credentialName: credential.name,
              category: credential.category,
              type: "deleted",
              note: "Deleted from the vault.",
              date: nowIso(),
            };
            setHistory((prev) => [entry, ...prev].slice(0, 200));
            lastDeleted.current = { credential, input, historyId };
            if (selectedId === id) setSelectedId(creds.find((c) => c.id !== id)?.id ?? null);
            toast({
              title: `Deleted “${credential.name}”`,
              duration: 6000,
              action: {
                label: "Undo",
                onClick: () => {
                  void restoreDeleted(lastDeleted.current);
                },
              },
            });
          } catch (err) {
            toast({ title: "Could not delete item", description: String(err), variant: "error" });
          }
          return;
        }

        const historyId = uid();
        setCredentials((prev) => prev.filter((c) => c.id !== id));
        const entry: HistoryEntry = {
          id: historyId,
          credentialId: id,
          credentialName: credential.name,
          category: credential.category,
          type: "deleted",
          note: "Deleted from the vault.",
          date: nowIso(),
        };
        setHistory((prev) => [entry, ...prev].slice(0, 200));
        lastDeleted.current = { credential, input: credentialToInput(credential), historyId };
        if (selectedId === id) setSelectedId(credentials.find((c) => c.id !== id)?.id ?? null);
        toast({
          title: `Deleted “${credential.name}”`,
          variant: "default",
          duration: 6000,
          action: {
            label: "Undo",
            onClick: () => {
              void restoreDeleted(lastDeleted.current);
            },
          },
        });
      };

      if (realMode && realVaultPath && !existing.password) {
        void (async () => {
          try {
            const full = await loadCredential(id);
            setCredentials((prev) => prev.map((c) => (c.id === id ? full : c)));
            await perform(full);
          } catch (err) {
            toast({ title: "Could not load item", description: String(err), variant: "error" });
          }
        })();
        return;
      }

      void perform(existing);
    },
    [realMode, realVaultPath, credentials, selectedId, toast, restoreDeleted],
  );

  const reloadReal = useCallback(async () => {
    const { credentials: creds } = await loadTree();
    setCredentials(creds);
    setRealAudit(auditFromReports(creds, await getReports()));
  }, []);

  const applyCategoryChange = useCallback(
    async (targets: Credential[], category: string, successTitle: string): Promise<boolean> => {
      if (targets.length === 0) return false;
      setCategoryBusy(true);
      try {
        if (realMode && realVaultPath) {
          for (const target of targets) {
            await setCategoryCommand(target.id, category);
            setCredentials((prev) => prev.map((c) => (c.id === target.id ? { ...c, category } : c)));
          }
        } else {
          const targetIds = new Set(targets.map((c) => c.id));
          setCredentials((prev) => prev.map((c) => (targetIds.has(c.id) ? { ...c, category } : c)));
        }
        toast({
          title: successTitle,
          description: `${targets.length} item${targets.length === 1 ? "" : "s"} updated.`,
        });
        return true;
      } catch (err) {
        if (realMode && realVaultPath) {
          try {
            await reloadReal();
          } catch {
            // The local error below is more useful than a second failure.
          }
        }
        toast({ title: "Could not update categories", description: String(err), variant: "error" });
        return false;
      } finally {
        setCategoryBusy(false);
      }
    },
    [realMode, realVaultPath, reloadReal, toast],
  );

  const renameCategory = useCallback(
    async (from: string, to: string) => {
      if (categoryBusy) return;
      const next = normalizeCategory(to);
      if (!next) {
        toast({ title: "Category name required", variant: "error" });
        return;
      }
      if (isReservedCategory(next)) {
        toast({ title: "Choose another category name", description: "Uncategorized is reserved.", variant: "error" });
        return;
      }
      if (next === from) return;
      const targets = credentials.filter((c) => c.category === from);
      if (targets.length === 0) return;
      const ok = await applyCategoryChange(targets, next, "Category renamed");
      if (ok && categoryId === from) {
        if (route === "items") navigate("items", { category: next });
        else setCategoryId(next);
      }
    },
    [applyCategoryChange, categoryBusy, categoryId, credentials, navigate, route, toast],
  );

  const deleteCategory = useCallback(
    async (category: string) => {
      if (categoryBusy) return;
      const targets = credentials.filter((c) => c.category === category);
      if (targets.length === 0) return;
      const ok = await applyCategoryChange(targets, "", "Category deleted");
      if (ok && categoryId === category) {
        if (route === "items") navigate("items", { category: null });
        else setCategoryId(null);
      }
    },
    [applyCategoryChange, categoryBusy, categoryId, credentials, navigate, route],
  );

  const clearHistory = useCallback(() => {
    setHistory([]);
    toast({ title: "Password history cleared", variant: "default" });
  }, [toast]);

  /* ------------------------------ audit ----------------------------- */
  const audit = useMemo<AuditSummary>(() => {
    if (realMode && realAudit) return realAudit;
    return buildAudit(credentials);
  }, [realMode, realAudit, credentials]);

  const selected = useMemo(() => credentials.find((c) => c.id === selectedId), [credentials, selectedId]);

  const categories = useMemo(() => uniqueCategories(credentials.map((c) => c.category)), [credentials]);

  const categoryCounts = useMemo(() => {
    const counts: Record<string, number> = {};
    for (const credential of credentials) counts[credential.category] = (counts[credential.category] ?? 0) + 1;
    return counts;
  }, [credentials]);

  /* --------------------------- selected detail ---------------------- */
  useEffect(() => {
    if (!realMode || !selectedId) return;
    const id = selectedId;
    if (attemptedDetails.current.has(id)) return;
    const credential = credentials.find((c) => c.id === id);
    if (!credential || credential.password) return;
    attemptedDetails.current.add(id);
    let alive = true;
    loadCredential(id)
      .then((full) => {
        if (!alive) return;
        setCredentials((prev) => prev.map((c) => (c.id === id ? full : c)));
      })
      .catch(() => {
        attemptedDetails.current.delete(id);
      });
    return () => {
      alive = false;
    };
  }, [realMode, selectedId, credentials]);

  /* --------------------------- shortcuts ---------------------------- */
  useEffect(() => {
    const handler = (e: KeyboardEvent) => {
      if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === "l" && !locked) {
        e.preventDefault();
        lock();
      }
    };
    window.addEventListener("keydown", handler);
    return () => window.removeEventListener("keydown", handler);
  }, [locked, lock]);

  useEffect(() => {
    document.title = `KeyPassXD — ${locked ? "Locked" : vault.name}`;
  }, [locked, vault.name]);

  const value: AppContextValue = {
    vault,
    vaultFiles,
    realMode,
    selectVaultFile,
    locked,
    unlocking,
    unlock,
    lock,
    route,
    navigate,
    backFromDetails,
    categoryId,
    categories,
    categoryCounts,
    categoryBusy,
    renameCategory,
    deleteCategory,
    selectedId,
    select,
    selected,
    editingId,
    openEdit,
    openNew,
    newItemPrefill: prefill,
    clearPrefill,
    credentials,
    history,
    clearHistory,
    settings,
    updateSettings,
    settingsTab,
    openSettings,
    sidebarCollapsed,
    toggleSidebar,
    panelOpen,
    togglePanel,
    isWide,
    isXl,
    toasts,
    toast,
    dismissToast,
    copy,
    toggleFavorite,
    saveCredential,
    deleteCredential,
    audit,
  };

  return <AppContext.Provider value={value}>{children}</AppContext.Provider>;
}

export function useApp(): AppContextValue {
  const ctx = useContext(AppContext);
  if (!ctx) throw new Error("useApp must be used inside AppProvider");
  return ctx;
}