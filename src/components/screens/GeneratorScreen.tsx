import { useEffect, useState } from "react";
import { Check, Copy, RefreshCw, ShieldCheck, Type } from "lucide-react";
import { DEFAULT_GENERATOR, generate, generatorBits, strengthFromBits, type GeneratorOptions } from "../../lib/password";
import { useApp } from "../../store/AppContext";
import { Button } from "../ui/Button";
import { Checkbox } from "../ui/Checkbox";
import { Input } from "../ui/Input";
import { Select } from "../ui/Dropdown";
import { Slider } from "../ui/Slider";
import { Tabs } from "../ui/Tabs";
import { StrengthFooter, CrackTime } from "../ui/StrengthMeter";
import { Content, PageHeader, Panel } from "../layout/PageHeader";

const SEPARATORS = [
  { value: "-", label: "Hyphen (-)" },
  { value: "_", label: "Underscore (_)" },
  { value: ".", label: "Dot (.)" },
  { value: " ", label: "Space" },
  { value: "", label: "No separator" },
];

export function GeneratorScreen() {
  const { copy } = useApp();
  const [options, setOptions] = useState<GeneratorOptions>(DEFAULT_GENERATOR);
  const [out, setOut] = useState(() => generate(DEFAULT_GENERATOR));
  const [copied, setCopied] = useState(false);

  useEffect(() => {
    setOut(generate(options));
  }, [options]);

  useEffect(() => {
    if (!copied) return;
    const t = setTimeout(() => setCopied(false), 1800);
    return () => clearTimeout(t);
  }, [copied, out]);

  const patch = (next: Partial<GeneratorOptions>) => setOptions((prev) => ({ ...prev, ...next }));
  const regenerate = () => setOut(generate(options));
  const bits = generatorBits(options);
  const strength = strengthFromBits(bits);
  const passphrase = options.mode === "passphrase";

  return (
    <div className="flex min-h-full flex-1 flex-col">
      <PageHeader
        title="Password Generator"
        description="Cryptographically secure generation happens locally. Nothing is sent to a server."
        leading={<ShieldCheck size={22} className="mt-1 shrink-0 text-muted" />}
        actions={
          <>
            <Button variant="secondary" leading={copied ? <Check size={15} /> : <Copy size={15} />} onClick={() => copy(out, "Password")}>
              {copied ? "Copied" : "Copy"}
            </Button>
            <Button variant="primary" leading={<RefreshCw size={15} />} onClick={regenerate}>
              Regenerate
            </Button>
          </>
        }
      />
      <Content className="flex-1">
        <div className="mx-auto grid w-full max-w-[1000px] gap-4 pb-8 md:grid-cols-[360px_1fr] md:items-start">
          <Panel title="Options">
            <div className="flex flex-col gap-4 px-[18px] py-4">
              <Tabs
                value={options.mode}
                onChange={(mode) => patch({ mode })}
                orientation="horizontal"
                tabs={[
                  { id: "password", label: "Password" },
                  { id: "passphrase", label: "Passphrase" },
                ]}
              />

              {passphrase ? (
                <>
                  <div>
                <div className="mb-2 flex items-center justify-between">
                  <label className="text-[var(--text-xs)] font-medium text-secondary">Words</label>
                  <span className="font-mono text-[var(--text-xs)] text-muted">{options.words}</span>
                </div>
                <Slider value={options.words} min={3} max={12} onChange={(words) => patch({ words })} />
              </div>
              <div>
                <label className="mb-1.5 block text-[var(--text-xs)] font-medium text-secondary">Separator</label>
                    <Select
                      value={options.separator}
                      onChange={(separator) => patch({ separator })}
                      options={SEPARATORS}
                    />
                  </div>
                  <Checkbox
                    checked={options.capitalize}
                    onChange={(capitalize) => patch({ capitalize })}
                    label="Capitalize each word"
                    description="Capitalizes the first letter of every word."
                  />
                  <Checkbox
                    checked={options.includeNumber}
                    onChange={(includeNumber) => patch({ includeNumber })}
                    label="Add a two-digit number"
                    description="Appends a random 00–99 to the passphrase."
                  />
                </>
              ) : (
                <>
                  <div>
                <div className="mb-2 flex items-center justify-between">
                  <label className="text-[var(--text-xs)] font-medium text-secondary">Length</label>
                  <span className="font-mono text-[var(--text-xs)] text-muted">{options.length} characters</span>
                </div>
                    <Slider value={options.length} min={8} max={64} onChange={(length) => patch({ length })} />
                  </div>
                  <Checkbox
                    checked={options.lower}
                    onChange={(lower) => patch({ lower })}
                    label="Lowercase letters"
                    description="a–z"
                  />
                  <Checkbox
                    checked={options.upper}
                    onChange={(upper) => patch({ upper })}
                    label="Uppercase letters"
                    description="A–Z"
                  />
                  <Checkbox
                    checked={options.numbers}
                    onChange={(numbers) => patch({ numbers })}
                    label="Numbers"
                    description="0–9"
                  />
                  <Checkbox
                    checked={options.symbols}
                    onChange={(symbols) => patch({ symbols })}
                    label="Symbols"
                    description="!@#$%^&*() etc."
                  />
                  <Checkbox
                    checked={options.excludeAmbiguous}
                    onChange={(excludeAmbiguous) => patch({ excludeAmbiguous })}
                    label="Avoid ambiguous characters"
                    description="Skips i, l, 1, o, 0 and similar glyphs."
                  />
                </>
              )}
            </div>
          </Panel>

          <div className="flex min-w-0 flex-col gap-4">
            <Panel title="Output">
              <div className="flex flex-col gap-3 px-[18px] py-4">
                <div className="flex items-center gap-2">
                  <Input
                    value={out}
                    readOnly
                    mono
                    aria-label="Generated secret"
                    className="flex-1"
                    trailing={<Type size={14} className="text-muted" />}
                  />
                  <Button
                    variant="secondary"
                    size="md"
                    onClick={() => {
                      setCopied(true);
                      copy(out, "Password");
                    }}
                    leading={copied ? <Check size={15} /> : <Copy size={15} />}
                  >
                    {copied ? "Copied" : "Copy"}
                  </Button>
                </div>
                <StrengthFooter strength={strength} extra={<CrackTime bits={bits} />} />
                <p className="text-[var(--text-xs)] leading-[var(--leading-normal)] text-muted">
                  {passphrase
                    ? `${options.words} words from a 7,776-word list, plus entropy from the separator and optional number.`
                    : `${options.length} characters from a pool of ${options.lower ? 26 : 0}${options.upper ? 26 : 0}${options.numbers ? 10 : 0}${options.symbols ? 33 : 0} possible characters.`}
                </p>
              </div>
            </Panel>

            <div className="rounded-lg border border-border bg-surface px-[18px] py-3.5">
              <div className="flex items-center gap-2 text-secondary">
                <ShieldCheck size={14} className="text-muted" />
                <span className="text-[var(--text-xs)] font-medium">Generated locally</span>
              </div>
              <p className="mt-1 text-[var(--text-xs)] leading-[var(--leading-normal)] text-muted">
                Values come from the browser’s CSPRNG. The generator does not store or transmit the result.
              </p>
            </div>
          </div>
        </div>
      </Content>
    </div>
  );
}