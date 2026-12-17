export function cn(...parts: unknown[]): string {
  return parts.filter(Boolean).join(" ");
}

export const uid = (): string =>
  Math.random().toString(36).slice(2, 8) + Date.now().toString(36).slice(-4);

export const nowIso = (): string => new Date().toISOString();

export const hoursAgo = (h: number): string => new Date(Date.now() - h * 3_600_000).toISOString();

export const daysAgo = (d: number): string => hoursAgo(d * 24);

/** Compact relative time used in lists: "18m ago", "3d ago", "yesterday". */
export function timeAgo(iso: string): string {
  const minutes = Math.max(0, Math.floor((Date.now() - new Date(iso).getTime()) / 60_000));
  if (minutes < 1) return "just now";
  if (minutes < 60) return `${minutes}m ago`;
  const hours = Math.floor(minutes / 60);
  if (hours < 24) return `${hours}h ago`;
  const days = Math.floor(hours / 24);
  if (days === 1) return "yesterday";
  if (days < 30) return `${days}d ago`;
  const months = Math.floor(days / 30);
  if (months < 12) return `${months}mo ago`;
  return `${Math.floor(months / 12)}y ago`;
}

export function formatDate(iso: string, withTime = false): string {
  const d = new Date(iso);
  return d.toLocaleString(
    "en-US",
    withTime
      ? { month: "short", day: "numeric", year: "numeric", hour: "2-digit", minute: "2-digit", hour12: false }
      : { month: "short", day: "numeric", year: "numeric" },
  );
}

export function formatDayLabel(iso: string): string {
  const d = new Date(iso);
  const today = new Date();
  const yesterday = new Date(Date.now() - 86_400_000);
  const sameDay = (a: Date) => a.toDateString() === d.toDateString();
  if (sameDay(today)) return "Today";
  if (sameDay(yesterday)) return "Yesterday";
  return d.toLocaleDateString("en-US", { weekday: "long", month: "long", day: "numeric", year: "numeric" });
}

export function mask(value: string): string {
  return "•".repeat(Math.min(Math.max(value.length, 6), 24));
}

export async function copyText(text: string): Promise<boolean> {
  try {
    await navigator.clipboard.writeText(text);
    return true;
  } catch {
    try {
      const ta = document.createElement("textarea");
      ta.value = text;
      ta.style.position = "fixed";
      ta.style.opacity = "0";
      document.body.appendChild(ta);
      ta.select();
      const ok = document.execCommand("copy");
      ta.remove();
      return ok;
    } catch {
      return false;
    }
  }
}

export const sleep = (ms: number): Promise<void> => new Promise((r) => setTimeout(r, ms));

export const clamp = (n: number, min: number, max: number): number => Math.min(max, Math.max(min, n));

export const plural = (n: number, word: string, suffix = "s"): string => (n === 1 ? word : word + suffix);

export function monogramFor(name: string): string {
  const words = name.split(/[^A-Za-z0-9]+/).filter(Boolean);
  if (words.length >= 2) return (words[0][0] + words[1][0]).toUpperCase();
  const w = words[0] ?? "KP";
  return w.slice(0, 2).toUpperCase();
}