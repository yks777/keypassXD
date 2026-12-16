#!/usr/bin/env bash
# KeyPassXD — release: versão sincronizada nos 3 arquivos canônicos
# (package.json, src-tauri/Cargo.toml, src-tauri/tauri.conf.json) + checksum.
#
# Uso:
#   ./scripts/release.sh --check                     # confere sincronia (CI)
#   ./scripts/release.sh bump 0.2.0 [--dry-run]      # atualiza os 3 arquivos
#   ./scripts/release.sh checksum [arquivo] [--write] # SHA-256 (padrão: KeyPassXD.AppImage)
#   ./scripts/release.sh sign [chave] [arquivo]      # minisign detached .minisig
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

FILES=(package.json src-tauri/Cargo.toml src-tauri/tauri.conf.json)

versions() {
  python3 - "$@" <<'PY'
import re, sys
files = ["package.json", "src-tauri/Cargo.toml", "src-tauri/tauri.conf.json"]
pats = [
    re.compile(r'"version":\s*"([^"]+)"'),          # package.json / tauri.conf.json
    re.compile(r'^version\s*=\s*"([^"]+)"', re.M),  # Cargo.toml [package]
]
for f, pat in zip(files, [pats[0], pats[1], pats[0]]):
    m = pat.search(open(f, encoding="utf-8").read())
    print(m.group(1) if m else "??")
PY
}

cmd_check() {
  mapfile -t vs < <(versions)
  if [ "${vs[0]}" = "${vs[1]}" ] && [ "${vs[1]}" = "${vs[2]}" ] && [ "${vs[0]}" != "??" ]; then
    echo "OK: versões sincronizadas em ${vs[0]}"
  else
    echo "ERRO: versões divergentes: package.json=${vs[0]} Cargo.toml=${vs[1]} tauri.conf.json=${vs[2]}" >&2
    echo "Use: ./scripts/release.sh bump ${vs[0]}" >&2
    exit 1
  fi
}

cmd_bump() {
  local new="$1" dry="${2:-}"
  if ! [[ "$new" =~ ^[0-9]+\.[0-9]+\.[0-9]+(-[0-9A-Za-z.-]+)?$ ]]; then
    echo "ERRO: versão inválida '$new' (esperado X.Y.Z[-prerrelease])." >&2; exit 2
  fi
  python3 - "$new" "$dry" <<'PY'
import difflib, re, sys
new, dry = sys.argv[1], sys.argv[2] == "--dry-run"
targets = [
    ("package.json", re.compile(r'("version":\s*")[^"]+(")')),
    ("src-tauri/Cargo.toml", re.compile(r'^(version\s*=\s*")[^"]+(")', re.M)),
    ("src-tauri/tauri.conf.json", re.compile(r'("version":\s*")[^"]+(")')),
]
for path, pat in targets:
    src = open(path, encoding="utf-8").read()
    out, n = pat.subn(r"\g<1>" + new + r"\g<2>", src, count=1)
    if n != 1:
        sys.exit(f"ERRO: padrão de versão não encontrado em {path}")
    if dry:
        sys.stdout.writelines(difflib.unified_diff(
            src.splitlines(keepends=True), out.splitlines(keepends=True),
            fromfile=path, tofile=f"{path} (bump {new})"))
    else:
        open(path, "w", encoding="utf-8").write(out)
        print(f"{path}: -> {new}")
PY
  if [ -z "$dry" ]; then cmd_check; fi
}

cmd_checksum() {
  local file="${1:-KeyPassXD.AppImage}" write="${2:-}"
  [ -f "$file" ] || { echo "ERRO: arquivo não encontrado: $file" >&2; exit 1; }
  local sum
  sum="$(sha256sum "$file")"
  echo "$sum"
  if [ "$write" = "--write" ]; then
    echo "$sum" > SHA256SUMS
    echo "SHA256SUMS atualizado."
  fi
}

cmd_sign() {
  local key="${1:-$HOME/.config/minisign/minisign.key}" file="${2:-KeyPassXD.AppImage}"
  command -v minisign >/dev/null 2>&1 || {
    echo "ERRO: minisign não encontrado (instale: sudo apt install minisign)." >&2; exit 1; }
  [ -f "$key" ] || { echo "ERRO: chave secreta não encontrada: $key" >&2; exit 1; }
  [ -f "$file" ] || { echo "ERRO: arquivo não encontrado: $file" >&2; exit 1; }
  minisign -S -s "$key" -x "$file.minisig" -m "$file"
  echo "Assinatura: $file.minisig"
  local pub
  pub="$(minisign -p -s "$key" 2>/dev/null || true)"
  [ -n "$pub" ] && echo "Chave pública: $pub"
  echo "Verificar: minisign -Vm $file -x $file.minisig -P <chave-publica>"
}

case "${1:-}" in
  --check)  cmd_check ;;
  bump)     [ $# -ge 2 ] || { echo "Uso: $0 bump X.Y.Z [--dry-run]" >&2; exit 2; }
            cmd_bump "$2" "${3:-}" ;;
  checksum) cmd_checksum "${2:-KeyPassXD.AppImage}" "${3:-}" ;;
  sign)     cmd_sign "${2:-}" "${3:-}" ;;
  --help|-h) sed -n '2,9p' "$0" ;;
  *) echo "Uso: $0 --check | bump X.Y.Z [--dry-run] | checksum [arquivo] [--write] | sign [chave] [arquivo]" >&2; exit 2 ;;
esac
