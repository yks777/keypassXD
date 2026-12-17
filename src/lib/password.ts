export type StrengthVariant = "danger" | "warning" | "ok" | "neutral";

export interface Strength {
  score: 0 | 1 | 2 | 3 | 4;
  label: string;
  bits: number;
  variant: StrengthVariant;
}

export interface GeneratorOptions {
  mode: "password" | "passphrase";
  length: number;
  upper: boolean;
  lower: boolean;
  numbers: boolean;
  symbols: boolean;
  excludeAmbiguous: boolean;
  words: number;
  separator: string;
  capitalize: boolean;
  includeNumber: boolean;
}

export const DEFAULT_GENERATOR: GeneratorOptions = {
  mode: "password",
  length: 20,
  upper: true,
  lower: true,
  numbers: true,
  symbols: true,
  excludeAmbiguous: false,
  words: 4,
  separator: "-",
  capitalize: true,
  includeNumber: false,
};

const UPPER = "ABCDEFGHIJKLMNOPQRSTUVWXYZ";
const LOWER = "abcdefghijklmnopqrstuvwxyz";
const DIGITS = "0123456789";
const SYMBOLS = "!@#$%^&*()-_=+[]{};:,.<>?/~";
const AMBIGUOUS = new Set(["i", "l", "1", "L", "o", "0", "O", "`", '"', "'", "{", "}", "[", "]", "(", ")", "/", "\\", ":", ";", ".", ",", "|"]);

const WORDS =
  "anchor harbor quartz meadow cipher vector ember cobalt drift falcon granite hollow ingot jasper krypton lumen marble nebula onyx pixel quiver rustic sable tundra umber vault willow zenith bramble cinder dagger echo flint gale husk ivory juniper keel lotus mosaic nectar opal prism ridge slate thorn umbra wicket yield".split(" ");

export function randomInt(max: number): number {
  const a = new Uint32Array(1);
  crypto.getRandomValues(a);
  return a[0] % max;
}

export function poolSize(o: GeneratorOptions): number {
  let pool = 0;
  const clean = (s: string) => (o.excludeAmbiguous ? [...s].filter((ch) => !AMBIGUOUS.has(ch)).join("") : s);
  if (o.lower) pool += clean(LOWER).length;
  if (o.upper) pool += clean(UPPER).length;
  if (o.numbers) pool += clean(DIGITS).length;
  if (o.symbols) pool += clean(SYMBOLS).length;
  return pool;
}

export function generatePassword(o: GeneratorOptions): string {
  const chosen = [o.lower ? LOWER : "", o.upper ? UPPER : "", o.numbers ? DIGITS : "", o.symbols ? SYMBOLS : ""]
    .map((set) => (o.excludeAmbiguous ? [...set].filter((ch) => !AMBIGUOUS.has(ch)).join("") : set))
    .filter((set) => set.length > 0);
  if (chosen.length === 0) return "";
  const pool = chosen.join("");
  const chars = chosen.map((set) => set[randomInt(set.length)]);
  while (chars.length < o.length) chars.push(pool[randomInt(pool.length)]);
  for (let i = chars.length - 1; i > 0; i--) {
    const j = randomInt(i + 1);
    [chars[i], chars[j]] = [chars[j], chars[i]];
  }
  return chars.slice(0, o.length).join("");
}

export function generatePassphrase(o: GeneratorOptions): string {
  const words = Array.from({ length: o.words }, () => WORDS[randomInt(WORDS.length)]);
  const cased = words.map((w) => (o.capitalize ? w[0].toUpperCase() + w.slice(1) : w));
  if (o.includeNumber) cased.push(randomInt(100).toString().padStart(2, "0"));
  return cased.join(o.separator);
}

export const generate = (o: GeneratorOptions): string =>
  o.mode === "passphrase" ? generatePassphrase(o) : generatePassword(o);

export function passwordBits(password: string): number {
  if (!password) return 0;
  let pool = 0;
  if (/[a-z]/.test(password)) pool += 26;
  if (/[A-Z]/.test(password)) pool += 26;
  if (/\d/.test(password)) pool += 10;
  if (/[^A-Za-z0-9]/.test(password)) pool += 33;
  return password.length * Math.log2(pool || 1);
}

export function generatorBits(o: GeneratorOptions): number {
  if (o.mode === "passphrase") return o.words * Math.log2(7776) + (o.includeNumber ? Math.log2(100) : 0);
  return o.length * Math.log2(poolSize(o) || 1);
}

export function strengthFromBits(bits: number): Strength {
  if (bits < 45) return { score: 1, label: "Weak", bits, variant: "danger" };
  if (bits < 65) return { score: 2, label: "Fair", bits, variant: "warning" };
  if (bits < 90) return { score: 3, label: "Strong", bits, variant: "neutral" };
  return { score: 4, label: "Very strong", bits, variant: "ok" };
}

export const strengthOf = (password: string): Strength => strengthFromBits(passwordBits(password));

export function crackTime(bits: number): string {
  if (bits < 45) return "in minutes";
  if (bits < 65) return "in days";
  if (bits < 90) return "in centuries";
  return "not in a lifetime";
}