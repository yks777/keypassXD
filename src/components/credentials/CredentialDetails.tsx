import { useEffect, useState, type ReactNode } from "react";
import { Copy, ExternalLink, Eye, EyeOff, FileText, SquarePen, Star, Tag, Trash2, X, type LucideIcon } from "lucide-react";
import type { Credential } from "../../types";
import { useApp } from "../../store/AppContext";
import { categoryLabel } from "../../data/categories";
import { cn, formatDate, mask, timeAgo } from "../../lib/utils";
import { Monogram } from "../Monogram";
import { IconButton } from "../ui/IconButton";
import { Button } from "../ui/Button";
import { displayUrl } from "./CredentialItem";

function Section({ title, children, last }: { title: string; children: ReactNode; last?: boolean }) {
  return (
    <div className={cn("border-b border-border py-3.5 first:pt-2", last && "border-b-0")}>
      <div className="mb-2.5 text-[var(--text-xs)] font-semibold uppercase tracking-[0.09em] text-muted">{title}</div>
      {children}
    </div>
  );
}

function Field({ label, children }: { label: string; children: ReactNode }) {
  return (
    <div className="flex items-center justify-between gap-2.5 py-1.5">
      <span className="w-[84px] shrink-0 text-[var(--text-xs)] text-muted">{label}</span>
      <span className="flex min-w-0 flex-1 items-center gap-1.5 text-[var(--text-sm)] text-primary">{children}</span>
    </div>
  );
}

function Val({ children, mono, className }: { children: ReactNode; mono?: boolean; className?: string }) {
  return (
    <span data-selectable className={cn("min-w-0 flex-1 truncate", mono && "font-mono text-[var(--text-sm)]", className)}>
      {children || <span className="text-disabled">—</span>}
    </span>
  );
}

export function CredentialDetails({
  credential,
  onExpand,
  onDelete,
  onClose,
  hideExpand = false,
}: {
  credential: Credential;
  onExpand: () => void;
  onDelete: () => void;
  onClose: () => void;
  hideExpand?: boolean;
}) {
  const { copy, toggleFavorite, openEdit, toast, settings } = useApp();
  const [revealed, setRevealed] = useState(settings.revealByDefault);
  const [fieldReveal, setFieldReveal] = useState<Record<string, boolean>>({});
  const [cryptoRevealed, setCryptoRevealed] = useState<{ phrase: boolean; passphrase: boolean }>({ phrase: false, passphrase: false });
  const crypto = credential.crypto;

  useEffect(() => {
    setRevealed(settings.revealByDefault);
    setFieldReveal({});
  }, [credential.id, settings.revealByDefault]);

  const category = categoryLabel(credential.category);
  const fav = credential.favorite;
  const url = displayUrl(credential.url);
  const CatIcon = Tag;

  const action = (label: string, icon: LucideIcon, onClick: () => void, active?: boolean) => (
    <IconButton size="sm" label={label} icon={icon} onClick={onClick} active={active} tooltipSide="bottom" />
  );

  return (
    <div className="flex h-full flex-col">
      <header className="flex items-center gap-3 border-b border-border p-4">
        <Monogram name={credential.name} favorite={fav} lg />
        <div className="min-w-0 flex-1">
          <div className="truncate text-[var(--text-lg)] font-semibold leading-[var(--leading-snug)]">{credential.name}</div>
          <div className="mt-0.5 truncate font-mono text-[var(--text-xs)] text-muted">{url || category.toLowerCase()}</div>
        </div>
        <div className="-mr-1 flex items-center gap-0.5">
          <IconButton
            size="sm"
            label={fav ? "Remove favorite" : "Add favorite"}
            icon={Star}
            filled={fav}
            active={fav}
            onClick={() => toggleFavorite(credential.id)}
            className={fav ? "text-warning hover:text-warning" : ""}
          />
          <IconButton size="sm" label="Edit item" icon={SquarePen} onClick={() => openEdit(credential.id)} />
          <IconButton size="sm" label="Hide details panel" icon={X} onClick={onClose} />
        </div>
      </header>

      <div className="flex-1 overflow-y-auto px-4 pb-4">
        <Section title="Login">
          <Field label="Username">
            <Val mono>{credential.username}</Val>
            {credential.username && action("Copy username", Copy, () => copy(credential.username, "Username"))}
          </Field>
          <Field label="Password">
            <Val mono>{revealed ? credential.password : mask(credential.password)}</Val>
            {action(revealed ? "Hide password" : "Reveal password", revealed ? EyeOff : Eye, () => setRevealed((v) => !v), revealed)}
            {action("Copy password", Copy, () => copy(credential.password, "Password"))}
          </Field>
          {credential.email && (
            <Field label="Email">
              <Val mono>{credential.email}</Val>
              {action("Copy email", Copy, () => copy(credential.email, "Email"))}
            </Field>
          )}
        </Section>

        <Section title="Website">
          <Field label="URL">
            <Val mono>{credential.url}</Val>
            {credential.url && (
              <>
                {action("Open website", ExternalLink, () => toast({ title: `Opening ${url} in browser…`, variant: "info" }))}
                {action("Copy URL", Copy, () => copy(credential.url, "URL"))}
              </>
            )}
          </Field>
          <Field label="Category">
            <Val>
              <span className="inline-flex items-center gap-1.5">
                <CatIcon size={14} className="text-muted" />
                {category}
              </span>
            </Val>
          </Field>
          {credential.customFields.map((f) => (
            <Field key={f.id} label={f.label}>
              <Val mono>{f.masked && !fieldReveal[f.id] ? mask(f.value) : f.value}</Val>
              {f.masked &&
                action(fieldReveal[f.id] ? "Hide" : "Reveal", fieldReveal[f.id] ? EyeOff : Eye, () =>
                  setFieldReveal((s) => ({ ...s, [f.id]: !s[f.id] })),
                !!fieldReveal[f.id])}
              {!f.masked && action(`Copy ${f.label.toLowerCase()}`, Copy, () => copy(f.value, f.label))}
            </Field>
          ))}
        </Section>

        {crypto ? (
          <Section title="Carteira crypto">
            <Field label="Rede">
              <Val mono>{crypto.network || "—"}</Val>
            </Field>
            <Field label="Software da carteira">
              <Val mono>{crypto.walletSoftware || "—"}</Val>
            </Field>
            <Field label="Endereço público">
              <Val mono>{crypto.publicAddress || "—"}</Val>
              {crypto.publicAddress && action("Copy address", Copy, () => copy(crypto.publicAddress, "Address"))}
            </Field>
            <Field label="XPUB / chave pública estendida">
              <Val mono>{crypto.extendedPublicKey || "—"}</Val>
              {crypto.extendedPublicKey && action("Copy XPUB", Copy, () => copy(crypto.extendedPublicKey, "XPUB"))}
            </Field>
            <Field label="Caminho de derivação">
              <Val mono>{crypto.derivationPath || "—"}</Val>
            </Field>
            <Field label="Frase de recuperação">
              <Val mono>{cryptoRevealed.phrase ? crypto.recoveryPhrase : mask(crypto.recoveryPhrase ?? "")}</Val>
              {crypto.recoveryPhrase && action(cryptoRevealed.phrase ? "Hide" : "Reveal", cryptoRevealed.phrase ? EyeOff : Eye, () => setCryptoRevealed((s) => ({ ...s, phrase: !s.phrase })), cryptoRevealed.phrase)}
              {crypto.recoveryPhrase && action("Copy phrase", Copy, () => copy(crypto.recoveryPhrase, "Recovery phrase"))}
            </Field>
            <Field label="Passphrase BIP39">
              <Val mono>{cryptoRevealed.passphrase ? crypto.walletPassphrase : mask(crypto.walletPassphrase ?? "")}</Val>
              {crypto.walletPassphrase && action(cryptoRevealed.passphrase ? "Hide" : "Reveal", cryptoRevealed.passphrase ? EyeOff : Eye, () => setCryptoRevealed((s) => ({ ...s, passphrase: !s.passphrase })), cryptoRevealed.passphrase)}
              {crypto.walletPassphrase && action("Copy passphrase", Copy, () => copy(crypto.walletPassphrase, "Wallet passphrase"))}
            </Field>
          </Section>
        ) : null}

        <Section title="Notes">
          {credential.notes ? (
            <div data-selectable className="whitespace-pre-wrap rounded-lg border border-border bg-surface px-3 py-2.5 text-[var(--text-sm)] leading-[var(--leading-relaxed)] text-secondary">
              {credential.notes}
            </div>
          ) : (
            <span className="text-[var(--text-xs)] text-muted">No notes for this item.</span>
          )}
        </Section>

        <Section title="Metadata" last>
          <Field label="Created">
            <Val mono>{formatDate(credential.createdAt)}</Val>
          </Field>
          <Field label="Modified">
            <Val mono>{formatDate(credential.modifiedAt)}</Val>
          </Field>
          <Field label="Last used">
            <Val mono>{credential.lastUsedAt ? timeAgo(credential.lastUsedAt) : "never"}</Val>
          </Field>
        </Section>
      </div>

      <footer className="flex gap-2 border-t border-border p-4">
        <Button size="sm" variant="secondary" className="flex-1" leading={<SquarePen size={14} />} onClick={() => openEdit(credential.id)}>
          Edit
        </Button>
        {!hideExpand && (
          <Button size="sm" variant="ghost" className="flex-1" leading={<FileText size={14} />} onClick={onExpand}>
            Full details
          </Button>
        )}
        <IconButton size="sm" bordered danger label="Delete item" icon={Trash2} onClick={onDelete} />
      </footer>
    </div>
  );
}