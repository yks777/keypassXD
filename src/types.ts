export interface CustomField {
  id: string;
  label: string;
  value: string;
  masked?: boolean;
}

export interface Credential {
  id: string;
  name: string;
  category: string;
  username: string;
  email: string;
  password: string;
  url: string;
  notes: string;
  customFields: CustomField[];
  favorite: boolean;
  createdAt: string;
  modifiedAt: string;
  lastUsedAt?: string;
  entryType?: string;
  crypto?: Crypto;
}

export interface Crypto {
  recoveryPhrase: string;
  walletPassphrase: string;
  network: string;
  walletSoftware: string;
  publicAddress: string;
  extendedPublicKey: string;
  derivationPath: string;
  allowUnverifiedPhrase?: boolean;
}

export type IssueType = "weak" | "reused" | "old";

export interface CredentialInput {
  name: string;
  category: string;
  username: string;
  email: string;
  password: string;
  url: string;
  notes: string;
  customFields: CustomField[];
  entryType?: string;
  crypto?: Crypto;
  allowUnverifiedPhrase?: boolean;
}

export interface AuditIssue {
  credential: Credential;
  type: IssueType;
  description: string;
}

export interface AuditSummary {
  total: number;
  strong: number;
  weak: number;
  fair: number;
  reused: number;
  old: number;
  score: number;
  label: string;
  variant: "ok" | "warning" | "danger";
  issues: AuditIssue[];
}

export type HistoryType = "created" | "modified" | "password-changed" | "deleted";

export interface HistoryChange {
  field: string;
  from?: string;
  to?: string;
  secret?: boolean;
}

export interface HistoryEntry {
  id: string;
  credentialId: string;
  credentialName: string;
  category: string;
  type: HistoryType;
  note: string;
  date: string;
  changes?: HistoryChange[];
}

export type ThemeId = "dark" | "light" | "system";
export type Density = "comfortable" | "compact";
export type SidebarMode = "expanded" | "collapsed" | "auto";

export interface Settings {
  language: string;
  startup: string;
  defaultVault: string;
  showUsernames: boolean;
  confirmDelete: boolean;
  theme: ThemeId;
  density: Density;
  sidebar: SidebarMode;
  reduceMotion: boolean;
  autoLock: boolean;
  lockTimeout: string;
  clipboardTimeout: string;
  revealByDefault: boolean;
  revealOnFocus: boolean;
  autoBackup: boolean;
}

export const DEFAULT_SETTINGS: Settings = {
  language: "en-US",
  startup: "open-vault",
  defaultVault: "personal",
  showUsernames: true,
  confirmDelete: true,
  theme: "dark",
  density: "comfortable",
  sidebar: "auto",
  reduceMotion: false,
  autoLock: true,
  lockTimeout: "5",
  clipboardTimeout: "30",
  revealByDefault: false,
  revealOnFocus: false,
  autoBackup: true,
};

export type Route =
  | "overview"
  | "items"
  | "favorites"
  | "recent"
  | "generator"
  | "audit"
  | "history"
  | "settings"
  | "details"
  | "edit"
  | "new";

export type SettingsTab = "general" | "appearance" | "security" | "vault" | "about";

export type ToastVariant = "default" | "success" | "error" | "info";

export interface ToastItem {
  id: string;
  title: string;
  description?: string;
  variant: ToastVariant;
  action?: { label: string; onClick: () => void };
}