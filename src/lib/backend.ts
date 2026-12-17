import type {
  AuditSummary,
  Credential,
  CredentialInput,
  Crypto,
  HistoryEntry,
  Settings,
} from "../types";
import { strengthOf } from "../lib/password";
import { clamp, nowIso } from "../lib/utils";

declare global {
  // eslint-disable-next-line no-var
  var __TAURI__: any;
}

export interface VaultFileOption {
  id: string;
  name: string;
  file: string;
  created: string;
  path: string;
}

interface BackendEntrySummary {
  id: string;
  group_id: string;
  group_path: string;
  title: string;
  username: string;
  url: string;
  tags: string[];
  favorite: boolean;
  entry_type: string;
  category: string;
  network: string;
  icon_builtin: number | null;
  has_totp: boolean;
  expires: boolean;
  expired: boolean;
  last_modification: string | null;
}

interface BackendGroupNode {
  id: string;
  name: string;
  notes: string | null;
  icon_builtin: number | null;
  is_root: boolean;
  entry_count_total: number;
  entries: BackendEntrySummary[];
  children: BackendGroupNode[];
}

interface BackendField {
  name: string;
  value: string;
  protected: boolean;
}

interface BackendTimes {
  creation: string | null;
  last_modification: string | null;
  last_access: string | null;
  expiry: string | null;
  expires: boolean;
}

interface BackendDetail {
  id: string;
  group_id: string;
  group_path: string;
  title: string;
  username: string;
  url: string;
  notes: string;
  tags: string[];
  favorite: boolean;
  entry_type: string;
  icon_builtin: number | null;
  times: BackendTimes;
  fields: BackendField[];
  custom_data: BackendField[];
  attachments: { name: string; size: number }[];
  has_totp: boolean;
  has_recovery_phrase: boolean;
  has_wallet_passphrase: boolean;
  history_count: number;
}

export interface BackendEntryInput {
  groupId: string;
  title: string;
  username: string;
  password: string;
  url: string;
  notes: string;
  tags: string;
  entryType: string;
  favorite: boolean;
  expires: boolean;
  expiry: string | null;
  iconBuiltin: number | null;
  otp: string;
  fields: BackendField[];
  customData: BackendField[];
  crypto?: BackendCryptoInput;
}

export interface BackendCryptoInput {
  recoveryPhrase: string;
  walletPassphrase: string;
  network: string;
  walletSoftware: string;
  publicAddress: string;
  extendedPublicKey: string;
  derivationPath: string;
  allowUnverifiedPhrase?: boolean;
}

interface BackendReportItem {
  entry_id: string;
  title: string;
  username: string;
  group_path: string;
}

interface ReportsDto {
  weak: BackendReportItem[];
  reused: BackendReportItem[];
  old: BackendReportItem[];
  expired: BackendReportItem[];
  no_password: BackendReportItem[];
  no_user: BackendReportItem[];
  no_url: BackendReportItem[];
}

interface BackendVaultFile {
  name: string;
  file_name: string;
  path: string;
  modified: string | null;
  size: number;
}

interface BackendVaultInfo {
  open: boolean;
  locked: boolean;
  name: string;
  path: string;
  entries: number;
  groups: number;
}

export interface BackendSettings {
  auto_lock_minutes: number;
  clipboard_clear_seconds: number;
  lock_on_focus_lost: boolean;
  hide_passwords_default: boolean;
  backup_auto_enabled: boolean;
  theme: string;
  sidebar_collapsed: boolean;
  last_vault_path: string | null;
  vaults_dir: string | null;
  [key: string]: unknown;
}

const CATEGORY_KEY = "KeyPassXD.Category";

const CRYPTO_RECOVERY_PHRASE_KEY = "Recovery Phrase";
const CRYPTO_PASSPHRASE_KEY = "Wallet Passphrase";
const CRYPTO_NETWORK_KEY = "Network";
const CRYPTO_WALLET_SOFTWARE_KEY = "Wallet Software";
const CRYPTO_PUBLIC_ADDRESS_KEY = "Public Address";
const CRYPTO_EXTENDED_PUBLIC_KEY_KEY = "Extended Public Key";
const CRYPTO_DERIVATION_PATH_KEY = "Derivation Path";

function isCryptoField(name: string): boolean {
  return [
    CRYPTO_RECOVERY_PHRASE_KEY,
    CRYPTO_PASSPHRASE_KEY,
    CRYPTO_NETWORK_KEY,
    CRYPTO_WALLET_SOFTWARE_KEY,
    CRYPTO_PUBLIC_ADDRESS_KEY,
    CRYPTO_EXTENDED_PUBLIC_KEY_KEY,
    CRYPTO_DERIVATION_PATH_KEY,
  ].includes(name);
}



export const isTauri = (): boolean =>
  typeof window !== "undefined" && !!(window as unknown as { __TAURI__?: { core?: { invoke?: unknown } } }).__TAURI__?.core?.invoke;

async function invoke<T>(command: string, args: Record<string, unknown> = {}): Promise<T> {
  if (!isTauri()) throw new Error("Backend unavailable");
  return await window.__TAURI__.core.invoke(command, args);
}

export async function getVaultFiles(): Promise<VaultFileOption[]> {
  const settings = await invoke<BackendSettings>("settings_get");
  const dir = settings.vaults_dir ?? (await invoke<string>("vaults_ensure_dir", { parent: null }));
  const files = await invoke<BackendVaultFile[]>("vault_list", { dir });
  return files.map((f) => ({
    id: f.path,
    name: f.name,
    file: f.file_name,
    created: f.modified ?? "",
    path: f.path,
  }));
}

export async function unlockVault(path: string, password: string): Promise<BackendVaultInfo> {
  const info = await invoke<BackendVaultInfo>("vault_info");
  if (info.open && info.path === path) {
    if (info.locked) return invoke<BackendVaultInfo>("vault_unlock", { password });
    return info;
  }
  return invoke<BackendVaultInfo>("vault_open", { path, password, keyfilePath: null });
}

export async function lockVault(): Promise<void> {
  await invoke<void>("vault_lock");
}

export function flattenCredentials(root: BackendGroupNode): Credential[] {
  const out: Credential[] = [];
  const walk = (node: BackendGroupNode) => {
    for (const entry of node.entries) out.push(summaryToCredential(entry));
    for (const child of node.children) walk(child);
  };
  walk(root);
  return out;
}

function summaryToCredential(entry: BackendEntrySummary): Credential {
  const modified = entry.last_modification ?? nowIso();
  return {
    id: entry.id,
    name: entry.title || "(untitled)",
    category: (entry.category || "").trim(),
    username: entry.username,
    email: "",
    password: "",
    url: entry.url,
    notes: "",
    customFields: [],
    favorite: entry.favorite,
    createdAt: modified,
    modifiedAt: modified,
  };
}

function detailToCredential(detail: BackendDetail, password: string, cryptoSecrets?: { recoveryPhrase: string; walletPassphrase: string }): Credential {
  const all = [...detail.fields, ...detail.custom_data];
  const emailField = all.find((f) => f.name.toLowerCase() === "email");
  const categoryField =
    detail.custom_data.find((f) => f.name === CATEGORY_KEY) ??
    detail.fields.find((f) => f.name === CATEGORY_KEY);
  const category = (categoryField?.value ?? "").trim();

  const cryptoFields = all.filter((f) => isCryptoField(f.name) && f.name !== CRYPTO_RECOVERY_PHRASE_KEY && f.name !== CRYPTO_PASSPHRASE_KEY);
  const crypto: Crypto | undefined = detail.entry_type === "crypto" || cryptoFields.length > 0 ? {
    recoveryPhrase: cryptoSecrets?.recoveryPhrase ?? "",
    walletPassphrase: cryptoSecrets?.walletPassphrase ?? "",
    network: cryptoFields.find((f) => f.name === CRYPTO_NETWORK_KEY)?.value ?? "",
    walletSoftware: cryptoFields.find((f) => f.name === CRYPTO_WALLET_SOFTWARE_KEY)?.value ?? "",
    publicAddress: cryptoFields.find((f) => f.name === CRYPTO_PUBLIC_ADDRESS_KEY)?.value ?? "",
    extendedPublicKey: cryptoFields.find((f) => f.name === CRYPTO_EXTENDED_PUBLIC_KEY_KEY)?.value ?? "",
    derivationPath: cryptoFields.find((f) => f.name === CRYPTO_DERIVATION_PATH_KEY)?.value ?? "",
  } : undefined;

  return {
    id: detail.id,
    name: detail.title || "(untitled)",
    category: category,
    username: detail.username,
    email: emailField?.value ?? "",
    password,
    url: detail.url,
    notes: detail.notes,
    customFields: all
      .filter((f) => f.name !== CATEGORY_KEY && f.name.toLowerCase() !== "email" && !isCryptoField(f.name))
      .map((f, i) => ({
        id: `${detail.id}-f${i}`,
        label: f.name,
        value: f.value,
        masked: f.protected ? true : undefined,
      })),
    favorite: detail.favorite,
    createdAt: detail.times.creation ?? detail.times.last_modification ?? nowIso(),
    modifiedAt: detail.times.last_modification ?? detail.times.creation ?? nowIso(),
    lastUsedAt: detail.times.last_access ?? undefined,
    entryType: detail.entry_type,
    crypto,
  };
}

export async function loadTree(): Promise<{ root: BackendGroupNode; credentials: Credential[] }> {
  const root = await invoke<BackendGroupNode>("entries_tree");
  return { root, credentials: flattenCredentials(root) };
}

export async function loadCredential(id: string): Promise<Credential> {
  const [detail, password] = await Promise.all([
    invoke<BackendDetail>("entry_detail", { entryId: id }),
    invoke<string>("entry_password", { entryId: id }),
  ]);
  let recoveryPhrase = "";
  let walletPassphrase = "";
  if (detail.has_recovery_phrase || detail.has_wallet_passphrase) {
    const [phrase, pass] = await Promise.all([
      detail.has_recovery_phrase ? entryCryptoSecret(id, "phrase") : Promise.resolve(""),
      detail.has_wallet_passphrase ? entryCryptoSecret(id, "passphrase") : Promise.resolve(""),
    ]);
    recoveryPhrase = phrase;
    walletPassphrase = pass;
  }
  return detailToCredential(detail, password, { recoveryPhrase, walletPassphrase });
}

export async function saveCredential(input: CredentialInput, id: string | null, groupId: string, favorite?: boolean): Promise<Credential> {
  const fields: BackendField[] = input.customFields
    .filter((f) => f.label || f.value)
    .map((f) => ({ name: f.label, value: f.value, protected: !!f.masked }));
  if (input.email) fields.push({ name: "Email", value: input.email, protected: false });
  const customData: BackendField[] = input.category.trim()
    ? [{ name: CATEGORY_KEY, value: input.category.trim(), protected: false }]
    : [];

  const payload: BackendEntryInput = {
    groupId,
    title: input.name,
    username: input.username,
    password: input.password,
    url: input.url,
    notes: input.notes,
    tags: "",
    entryType: input.entryType ?? "login",
    favorite: favorite ?? false,
    expires: false,
    expiry: null,
    iconBuiltin: null,
    otp: "",
    fields,
    customData,
    crypto: input.crypto,
  };

  const [detail, password] = id
    ? await Promise.all([
        invoke<BackendDetail>("entry_update", { entryId: id, input: payload }),
        invoke<string>("entry_password", { entryId: id }),
      ])
    : [
        await invoke<BackendDetail>("entry_create", { input: payload }),
        input.password,
      ];
  return detailToCredential(detail, password);
}

export async function deleteCredentialCommand(id: string): Promise<void> {
  await invoke<void>("entry_delete", { entryId: id });
}

export async function setFavoriteCommand(id: string, favorite: boolean): Promise<void> {
  await invoke<void>("entry_set_favorite", { entryId: id, favorite });
}

export async function setCategoryCommand(id: string, category: string): Promise<void> {
  await invoke<void>("entry_set_category", { entryId: id, category });
}

export async function copySecretCommand(text: string, vaultId: string, clearAfterSecs: number): Promise<void> {
  await invoke<void>("copy_secret", {
    vault_id: vaultId,
    text,
    clear_after_secs: clearAfterSecs > 0 ? clearAfterSecs : null,
  });
}

export async function loadHistory(credentials: Credential[]): Promise<HistoryEntry[]> {
  const entries: HistoryEntry[] = [];
  const limited = credentials.slice(0, 80);
  for (const credential of limited) {
    try {
      const versions = await invoke<{ index: number; title: string; username: string; modified: string | null }[]>(
        "entry_history",
        { entryId: credential.id },
      );
      for (const version of versions) {
        entries.push({
          id: `${credential.id}-h${version.index}`,
          credentialId: credential.id,
          credentialName: credential.name,
          category: credential.category,
          type: "modified",
          note: `Version ${version.index + 1} of ${credential.name}.`,
          date: version.modified ?? credential.modifiedAt,
          changes: [],
        });
      }
    } catch {
      // A single entry without history should not block the whole screen.
    }
  }
  return entries.sort((a, b) => new Date(b.date).getTime() - new Date(a.date).getTime()).slice(0, 200);
}

export function auditFromReports(credentials: Credential[], reports: ReportsDto): AuditSummary {
  const issues: AuditSummary["issues"] = [];
  const byId = new Map(credentials.map((c) => [c.id, c]));
  const add = (items: BackendReportItem[], type: "weak" | "reused" | "old") => {
    for (const item of items) {
      const credential = byId.get(item.entry_id);
      if (!credential) continue;
      const description =
        type === "weak"
          ? "Short or predictable password. Replace it with a generated one."
          : type === "reused"
            ? "Same password as another item. A single breach exposes all of them."
            : "Unchanged for over a year. Consider rotating it.";
      issues.push({ credential, type, description });
    }
  };
  add(reports.weak, "weak");
  add(reports.reused, "reused");
  add(reports.old, "old");

  const weak = reports.weak.length;
  const reused = reports.reused.length;
  const old = reports.old.length;
  const score = Math.round(clamp(100 - weak * 2 - reused * 2.5 - old * 1.5, 0, 100));
  const flagged = new Set(issues.map((i) => i.credential.id));
  const strong = credentials.filter((c) => !flagged.has(c.id)).length;
  const order: Record<string, number> = { weak: 0, reused: 1, old: 2 };
  issues.sort((a, b) => order[a.type] - order[b.type] || a.credential.name.localeCompare(b.credential.name));
  const label = score >= 80 ? "Good" : score >= 60 ? "Needs attention" : "At risk";
  const variant = score >= 80 ? "ok" : score >= 60 ? "warning" : "danger";
  return {
    total: credentials.length,
    strong,
    weak,
    fair: credentials.filter((c) => strengthOf(c.password).score === 2).length,
    reused,
    old,
    score,
    label,
    variant,
    issues,
  };
}

export function mapSettings(settings: BackendSettings, defaultVault: string): Settings {
  const theme = settings.theme === "light" || settings.theme === "system" ? settings.theme : "dark";
  return {
    language: "en-US",
    startup: "open-vault",
    defaultVault,
    showUsernames: true,
    confirmDelete: true,
    theme,
    density: "comfortable",
    sidebar: settings.sidebar_collapsed ? "collapsed" : "auto",
    reduceMotion: false,
    autoLock: (settings.auto_lock_minutes ?? 0) > 0,
    lockTimeout: String(settings.auto_lock_minutes ?? 5),
    clipboardTimeout: String(settings.clipboard_clear_seconds ?? 30),
    revealByDefault: !settings.hide_passwords_default,
    revealOnFocus: !!settings.lock_on_focus_lost,
    autoBackup: !!settings.backup_auto_enabled,
  };
}

export function credentialToInput(credential: Credential): CredentialInput {
  return {
    name: credential.name,
    category: credential.category,
    username: credential.username,
    email: credential.email,
    password: credential.password,
    url: credential.url,
    notes: credential.notes,
    customFields: credential.customFields,
  };
}

export async function getReports(): Promise<ReportsDto> {
  return invoke<ReportsDto>("reports_get");
}

export async function entryCryptoSecret(entryId: string, kind: "phrase" | "passphrase"): Promise<string> {
  return invoke<string>("entry_crypto_secret", { entryId: entryId, kind });
}

export async function cryptoPhraseStatus(phrase: string): Promise<{ wordCount: number; countOk: boolean; checksumOk: boolean; knownWords: boolean }> {
  const raw = await invoke<{ word_count: number; count_ok: boolean; checksum_ok: boolean; known_words: boolean }>("crypto_phrase_status", { phrase });
  return {
    wordCount: raw.word_count,
    countOk: raw.count_ok,
    checksumOk: raw.checksum_ok,
    knownWords: raw.known_words,
  };
}

export async function getBackendSettings(): Promise<BackendSettings> {
  return invoke<BackendSettings>("settings_get");
}

export async function getBackendVaultInfo(): Promise<BackendVaultInfo> {
  return invoke<BackendVaultInfo>("vault_info");
}

export async function updateBackendSettings(patch: Partial<Settings>): Promise<void> {
  const current = await getBackendSettings();
  const next: BackendSettings = {
    ...current,
    auto_lock_minutes:
      patch.autoLock === undefined
        ? current.auto_lock_minutes
        : patch.autoLock
          ? Number(patch.lockTimeout ?? 5)
          : 0,
    clipboard_clear_seconds:
      patch.clipboardTimeout === undefined
        ? current.clipboard_clear_seconds
        : Number(patch.clipboardTimeout ?? 0),
    hide_passwords_default:
      patch.revealByDefault === undefined
        ? current.hide_passwords_default
        : !patch.revealByDefault,
    lock_on_focus_lost:
      patch.revealOnFocus === undefined
        ? current.lock_on_focus_lost
        : patch.revealOnFocus,
    backup_auto_enabled:
      patch.autoBackup === undefined
        ? current.backup_auto_enabled
        : patch.autoBackup,
    sidebar_collapsed:
      patch.sidebar === undefined
        ? current.sidebar_collapsed
        : patch.sidebar === "collapsed",
    theme: patch.theme === undefined ? current.theme : patch.theme,
  };
  await invoke("settings_update", { settings: next });
}
