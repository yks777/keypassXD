import { useEffect, useState, type FormEvent } from "react";
import {
  AlertCircle,
  Dice5,
  Eye,
  EyeOff,
  Globe,
  Lock,
  Mail,
  Plus,
  Save,
  Trash2,
  User,
} from "lucide-react";
import type { CredentialInput, CustomField, Crypto } from "../../types";
import { credentialToInput, cryptoPhraseStatus } from "../../lib/backend";
import { DEFAULT_GENERATOR, generate, strengthOf } from "../../lib/password";
import { useApp } from "../../store/AppContext";
import { isReservedCategory, normalizeCategory, UNCATEGORIZED_LABEL } from "../../data/categories";
import { Button } from "../ui/Button";
import { Checkbox } from "../ui/Checkbox";
import { IconButton } from "../ui/IconButton";
import { Input, Textarea } from "../ui/Input";
import { PasswordInput } from "../ui/PasswordInput";
import { Select } from "../ui/Dropdown";
import { StrengthFooter } from "../ui/StrengthMeter";
import { Content, PageHeader, Panel } from "../layout/PageHeader";

const emptyForm = (): CredentialInput => ({
  name: "",
  category: "",
  username: "",
  email: "",
  password: "",
  url: "",
  notes: "",
  customFields: [],
  entryType: "login",
  crypto: undefined,
});

const emptyCrypto = (): Crypto => ({
  recoveryPhrase: "",
  walletPassphrase: "",
  network: "",
  walletSoftware: "",
  publicAddress: "",
  extendedPublicKey: "",
  derivationPath: "",
});

export function EditItemScreen() {
  const { editingId, selected, newItemPrefill, clearPrefill, saveCredential, navigate, settings, updateSettings, categories } = useApp();
  const [form, setForm] = useState<CredentialInput>(() =>
    editingId && selected ? credentialToInput(selected) : { ...emptyForm(), ...(newItemPrefill ?? {}), customFields: newItemPrefill?.customFields ?? [] },
  );
  const [entryType, setEntryType] = useState<"login" | "crypto">("login");
  const [crypto, setCrypto] = useState<Crypto>(() => emptyCrypto());
  const [phraseRevealed, setPhraseRevealed] = useState(false);
  const [passphraseRevealed, setPassphraseRevealed] = useState(false);
  const [phraseStatus, setPhraseStatus] = useState<{ wordCount: number; countOk: boolean; checksumOk: boolean; knownWords: boolean } | null>(null);
  const [initializedFor, setInitializedFor] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [newCategoryOpen, setNewCategoryOpen] = useState(false);
  const [newCategoryValue, setNewCategoryValue] = useState("");
  const [newCategoryPrevious, setNewCategoryPrevious] = useState("");

  useEffect(() => {
    if (!editingId) {
      if (initializedFor === "new") return;
      setForm({ ...emptyForm(), ...(newItemPrefill ?? {}), customFields: newItemPrefill?.customFields ?? [] });
      setEntryType("login");
      setCrypto(emptyCrypto());
      setPhraseStatus(null);
      setInitializedFor("new");
      setError(null);
      return;
    }
    if (initializedFor === editingId) return;
    if (!selected) return;
    setForm(credentialToInput(selected));
    setEntryType((selected.entryType as "login" | "crypto") ?? "login");
    setCrypto(selected.crypto ?? emptyCrypto());
    setPhraseStatus(null);
    setInitializedFor(editingId);
    setError(null);
  }, [editingId, selected, newItemPrefill]);

  const patch = (next: Partial<CredentialInput>) => {
    setForm((prev) => ({ ...prev, ...next }));
  };

  const updateCustom = (id: string, next: Partial<CustomField>) => {
    patch({
      customFields: form.customFields.map((f) => (f.id === id ? { ...f, ...next } : f)),
    });
  };

  const addCustom = () => {
    patch({
      customFields: [
        ...form.customFields,
        { id: `custom-${Date.now()}`, label: "", value: "", masked: false },
      ],
    });
  };

  const removeCustom = (id: string) => {
    patch({ customFields: form.customFields.filter((f) => f.id !== id) });
  };

  const openNewCategory = () => {
    setNewCategoryPrevious(form.category);
    setNewCategoryValue("");
    setNewCategoryOpen(true);
  };

  const cancelNewCategory = () => {
    setNewCategoryOpen(false);
    setNewCategoryValue("");
    patch({ category: newCategoryPrevious });
  };

  const confirmNewCategory = () => {
    const next = normalizeCategory(newCategoryValue);
    if (!next) {
      setError("Enter a category name.");
      return;
    }
    if (isReservedCategory(next)) {
      setError(`${UNCATEGORIZED_LABEL} is reserved.`);
      return;
    }
    patch({ category: next });
    setNewCategoryOpen(false);
    setNewCategoryValue("");
  };

  const setCryptoField = (key: keyof Crypto, value: string) => {
    setCrypto((prev) => ({ ...prev, [key]: value }));
  };

  useEffect(() => {
    let timer: ReturnType<typeof setTimeout>;
    const run = async () => {
      const phrase = crypto.recoveryPhrase.trim();
      if (!phrase) {
        setPhraseStatus(null);
        return;
      }
      try {
        setPhraseStatus(await cryptoPhraseStatus(phrase));
      } catch {
        setPhraseStatus(null);
      }
    };
    if (!crypto.recoveryPhrase.trim()) {
      setPhraseStatus(null);
      return;
    }
    timer = setTimeout(run, 300);
    return () => clearTimeout(timer);
  }, [crypto.recoveryPhrase]);

  const generatePassword = () => {
    patch({ password: generate(DEFAULT_GENERATOR) });
  };

  const submit = (e: FormEvent) => {
    e.preventDefault();
    if (!form.name.trim()) {
      setError("Give this item a name.");
      return;
    }
    const category = newCategoryOpen ? normalizeCategory(newCategoryValue) : form.category;
    if (newCategoryOpen && !category) {
      setError("Enter a category name.");
      return;
    }
    if (newCategoryOpen && isReservedCategory(category)) {
      setError(`${UNCATEGORIZED_LABEL} is reserved.`);
      return;
    }
    if (entryType === "crypto" && !crypto.recoveryPhrase.trim() && !crypto.walletPassphrase.trim()) {
      setError("Informe a frase de recuperação ou a passphrase da carteira.");
      return;
    }
    if (phraseStatus && !phraseStatus.countOk) {
      setError("A frase de recuperação deve ter 12, 15, 18, 21 ou 24 palavras.");
      return;
    }
    let allowUnverified = false;
    if (phraseStatus && !phraseStatus.checksumOk && !window.confirm("A frase não confere com o padrão BIP39. Pode ser outro idioma ou formato. Salvar mesmo assim?")) {
      setError("Salvamento cancelado.");
      return;
    }
    if (phraseStatus && !phraseStatus.checksumOk) allowUnverified = true;
    setError(null);
    if (newCategoryOpen) {
      patch({ category });
      setNewCategoryOpen(false);
      setNewCategoryValue("");
    }
    saveCredential(
      {
        ...form,
        category,
        entryType,
        name: form.name.trim(),
        customFields: form.customFields.filter((f) => f.label.trim() || f.value.trim()),
        crypto: entryType === "crypto" ? { ...crypto, allowUnverifiedPhrase: allowUnverified } : undefined,
      },
      editingId,
    );
    clearPrefill();
  };

  const cancel = () => {
    clearPrefill();
    setNewCategoryOpen(false);
    setNewCategoryValue("");
    navigate(editingId ? "details" : "items", { select: editingId ?? selected?.id ?? null });
  };

  const passwordStrength = strengthOf(form.password);

  const selectCategory = newCategoryOpen ? "__new__" : form.category;
  const showOrphanCategory = !newCategoryOpen && form.category !== "" && !categories.includes(form.category);
  const categoryOptions = [
    ...categories.map((category) => ({ value: category, label: category })),
    { value: "", label: UNCATEGORIZED_LABEL },
    ...(showOrphanCategory ? [{ value: form.category, label: form.category }] : []),
    { value: "__new__", label: "New category…" },
  ];

  return (
    <form onSubmit={submit} className="flex min-h-full flex-1 flex-col">
      <PageHeader
        title={editingId ? "Edit item" : "New item"}
        description={editingId ? "Update the credentials and notes for this entry." : "Create a new credential in the active vault."}
        actions={
          <>
            <Button variant="ghost" onClick={cancel}>
              Cancel
            </Button>
            <Button type="submit" variant="primary" leading={<Save size={15} />}>
              Save item
            </Button>
          </>
        }
      />
      <Content className="flex-1">
        <div className="mx-auto w-full max-w-[980px] pb-8">
          {error && (
            <div className="mb-3 flex items-center gap-2 rounded-lg border border-danger/40 bg-danger-dim px-3 py-2 text-[var(--text-sm)] text-danger">
              <AlertCircle size={14} className="shrink-0" />
              {error}
            </div>
          )}

          <div className="grid gap-4 md:grid-cols-[1fr_310px]">
            <div className="flex min-w-0 flex-col gap-4">
              <Panel title="Details">
                <div className="grid gap-3.5 px-[18px] py-4 @md:grid-cols-2">
                  <div className="md:col-span-2">
                  <Input
                    label="Name"
                    value={form.name}
                    onChange={(e) => patch({ name: e.target.value })}
                    placeholder="e.g. Carteira Bitcoin"
                    autoFocus
                    required
                  />
                  <div className="md:col-span-2">
                    <label className="mb-1.5 block text-xs font-medium text-secondary">Tipo de entrada</label>
                    <Select
                      value={entryType}
                      onChange={(value) => {
                        setEntryType(value);
                        if (value === "login") setCrypto(emptyCrypto());
                      }}
                      options={[
                        { value: "login", label: "Login / senha comum" },
                        { value: "crypto", label: "Carteira crypto" },
                      ]}
                    />
                    <p className="mt-1 text-[var(--text-xs)] leading-[var(--leading-normal)] text-muted">
                      Escolha "Carteira crypto" para armazenar frase de recuperação, passphrase BIP39 e dados públicos da carteira.
                    </p>
                  </div>
                  </div>
                  <Input
                    label="Username"
                    leading={<User size={14} />}
                    value={form.username}
                    onChange={(e) => patch({ username: e.target.value })}
                    placeholder="user@example.com"
                  />
                  <Input
                    label="Email"
                    leading={<Mail size={14} />}
                    value={form.email}
                    onChange={(e) => patch({ email: e.target.value })}
                    placeholder="you@example.com"
                  />
                  <div className="md:col-span-2">
                    <label className="mb-1.5 block text-xs font-medium text-secondary">Password</label>
                    <div className="flex gap-2">
                      <PasswordInput
                        className="flex-1"
                        value={form.password}
                        onValueChange={(v) => patch({ password: v })}
                        placeholder="Enter a password"
                        showStrength={false}
                      />
                      <Button type="button" variant="secondary" size="md" onClick={generatePassword} aria-label="Generate a strong password" leading={<Dice5 size={15} />}>
                        Generate
                      </Button>
                    </div>
                    <div className="mt-2">
                      <StrengthFooter strength={passwordStrength} />
                    </div>
                  </div>
                  <div className="md:col-span-2">
                    <Input
                      label="Website"
                      leading={<Globe size={14} />}
                      value={form.url}
                      onChange={(e) => patch({ url: e.target.value })}
                      placeholder="https://example.com"
                      inputMode="url"
                      spellCheck={false}
                    />
                  </div>
                  <div className="md:col-span-2">
                    <Textarea
                      label="Notes"
                      value={form.notes}
                      onChange={(e) => patch({ notes: e.target.value })}
                      placeholder="Anything else worth remembering…"
                      className="min-h-[92px]"
                    />
                  </div>
                </div>
              </Panel>

              {entryType === "crypto" && (
                <Panel title="Carteira crypto">
                  <div className="flex flex-col gap-2 px-[18px] py-3.5">
                    <div className="grid gap-3.5 @md:grid-cols-2">
                      <div className="md:col-span-2">
                        <label className="mb-1.5 block text-[var(--text-xs)] font-medium text-secondary">Frase de recuperação (BIP39)</label>
                        <div className="relative">
                          <Textarea
                            id="ed-crypto-phrase"
                            value={crypto.recoveryPhrase}
                            onChange={(e) => setCryptoField("recoveryPhrase", e.target.value)}
                            placeholder="abandon abandon abandon … about"
                            className={`min-h-[92px] font-mono text-[var(--text-sm)] ${phraseRevealed ? "" : "crypto-phrase-blurred"}`}
                            spellCheck={false}
                          />
                          <IconButton
                            size="sm"
                            className="absolute right-2 top-2"
                            label={phraseRevealed ? "Ocultar frase" : "Mostrar frase"}
                            icon={phraseRevealed ? EyeOff : Eye}
                            onClick={() => setPhraseRevealed((v) => !v)}
                          />
                        </div>
                        {phraseStatus && (
                          <p className="mt-1 text-[var(--text-xs)] leading-[var(--leading-normal)]">
                            {phraseStatus.countOk && phraseStatus.knownWords && phraseStatus.checksumOk
                              ? "Frase válida (BIP39)."
                              : phraseStatus.countOk
                                ? "Palavras ou checksum não conferem com o BIP39 em inglês."
                                : `Frase com ${phraseStatus.wordCount} palavra(s); são necessárias 12, 15, 18, 21 ou 24.`}.{" "}
                            <span className={phraseStatus.countOk && phraseStatus.knownWords && phraseStatus.checksumOk ? "text-muted" : "text-warning"}>
                              {phraseStatus.countOk && phraseStatus.knownWords && phraseStatus.checksumOk ? "✓" : "⚠"}
                            </span>
                          </p>
                        )}
                      </div>
                      <Input
                        label="Passphrase BIP39 (opcional)"
                        leading={<Lock size={14} />}
                        type={passphraseRevealed ? "text" : "password"}
                        value={crypto.walletPassphrase}
                        onChange={(e) => setCryptoField("walletPassphrase", e.target.value)}
                        placeholder="Passphrase da carteira"
                        trailing={
                          <IconButton
                            size="sm"
                            label={passphraseRevealed ? "Ocultar" : "Mostrar"}
                            icon={passphraseRevealed ? EyeOff : Eye}
                            onClick={() => setPassphraseRevealed((v) => !v)}
                          />
                        }
                      />
                      <Input
                        label="Rede"
                        value={crypto.network}
                        onChange={(e) => setCryptoField("network", e.target.value)}
                        placeholder="Ex.: Bitcoin, Ethereum, Solana"
                      />
                      <Input
                        label="Software da carteira"
                        value={crypto.walletSoftware}
                        onChange={(e) => setCryptoField("walletSoftware", e.target.value)}
                        placeholder="Ex.: MetaMask, Electrum, Ledger"
                      />
                      <Input
                        label="Endereço público principal"
                        leading={<Globe size={14} />}
                        value={crypto.publicAddress}
                        onChange={(e) => setCryptoField("publicAddress", e.target.value)}
                        placeholder="bc1… / 0x…"
                        inputMode="url"
                        spellCheck={false}
                      />
                      <Input
                        label="XPUB / chave pública estendida"
                        value={crypto.extendedPublicKey}
                        onChange={(e) => setCryptoField("extendedPublicKey", e.target.value)}
                        placeholder="xpub… / ypub… / zpub…"
                        className="font-mono text-[var(--text-sm)]"
                        spellCheck={false}
                      />
                      <Input
                        label="Caminho de derivação"
                        value={crypto.derivationPath}
                        onChange={(e) => setCryptoField("derivationPath", e.target.value)}
                        placeholder="m/44'/0'/0'"
                        className="font-mono text-[var(--text-sm)]"
                        spellCheck={false}
                      />
                    </div>
                    <p className="pt-2 text-[var(--text-xs)] leading-[var(--leading-normal)] text-muted">
                      A frase de recuperação e a passphrase são segredos protegidos: nunca aparecem em listas, busca ou relatórios — só sob demanda, igual à senha. Perder a frase de uma carteira de software significa perder os fundos.
                    </p>
                  </div>
                </Panel>
              )}

              <Panel
                title="Custom fields"
                action={
                  <Button size="sm" variant="secondary" leading={<Plus size={14} />} onClick={addCustom}>
                    Add field
                  </Button>
                }
              >
                <div className="flex flex-col gap-2 px-[18px] py-3.5">
                  {form.customFields.length === 0 && (
                    <p className="py-2 text-[var(--text-sm)] text-muted">No custom fields yet. Add one for API keys, recovery codes, or account IDs.</p>
                  )}
                  {form.customFields.map((field) => (
                    <div key={field.id} className="grid grid-cols-[1fr_1fr_auto_auto] items-center gap-2">
                      <Input
                        value={field.label}
                        onChange={(e) => updateCustom(field.id, { label: e.target.value })}
                        placeholder="Field name"
                        aria-label="Custom field name"
                      />
                      <Input
                        type={field.masked ? "password" : "text"}
                        value={field.value}
                        onChange={(e) => updateCustom(field.id, { value: e.target.value })}
                        placeholder="Value"
                        aria-label="Custom field value"
                      />
                      <IconButton
                        size="sm"
                        label={field.masked ? "Unmask field" : "Mask field"}
                        icon={field.masked ? EyeOff : Eye}
                        onClick={() => updateCustom(field.id, { masked: !field.masked })}
                      />
                      <IconButton
                        size="sm"
                        label="Remove custom field"
                        icon={Trash2}
                        danger
                        onClick={() => removeCustom(field.id)}
                      />
                    </div>
                  ))}
                </div>
              </Panel>
            </div>

            <div className="flex flex-col gap-4">
              <Panel title="Category">
                <div className="px-[18px] py-3.5">
                  <Select
                    value={selectCategory}
                    onChange={(value) => {
                      if (value === "__new__") {
                        openNewCategory();
                        return;
                      }
                      setNewCategoryOpen(false);
                      setNewCategoryValue("");
                      patch({ category: value });
                    }}
                    options={categoryOptions}
                  />
                  {newCategoryOpen && (
                    <div className="mt-2 flex flex-col gap-2">
                      <Input
                        label="Category name"
                        value={newCategoryValue}
                        onChange={(e) => setNewCategoryValue(e.target.value)}
                        placeholder="e.g. Finance"
                        autoFocus
                      />
                      <div className="flex gap-2">
                        <Button type="button" size="sm" onClick={confirmNewCategory}>
                          Use category
                        </Button>
                        <Button type="button" size="sm" variant="ghost" onClick={cancelNewCategory}>
                          Cancel
                        </Button>
                      </div>
                    </div>
                  )}
                  <p className="mt-2 text-[var(--text-xs)] leading-[var(--leading-normal)] text-muted">
                    Categories help you group related entries and filter the vault. Create your own; there are no defaults.
                  </p>
                </div>
              </Panel>

              <Panel title="Visibility">
                <div className="flex flex-col gap-1 px-[18px] py-3.5">
                  <Checkbox
                    checked={settings.revealByDefault}
                    onChange={(checked) => updateSettings({ revealByDefault: checked })}
                    label="Reveal password by default"
                    description="New items start with the password visible."
                  />
                  <p className="mt-1 text-[var(--text-xs)] leading-[var(--leading-normal)] text-muted">
                    This setting applies to the vault and to newly opened items.
                  </p>
                </div>
              </Panel>

              <div className="rounded-lg border border-border bg-surface px-[18px] py-3.5">
                <div className="flex items-center gap-2 text-secondary">
                  <Lock size={14} className="text-muted" />
                  <span className="text-[var(--text-sm)] font-medium">Stored locally</span>
                </div>
                <p className="mt-1 text-[var(--text-xs)] leading-[var(--leading-normal)] text-muted">
                  Credentials are encrypted in the vault file. The password is never sent to a server.
                </p>
              </div>
            </div>
          </div>
        </div>
      </Content>
    </form>
  );
}
