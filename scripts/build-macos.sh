#!/usr/bin/env bash
# KeyPassXD — script de build (macOS)
# Uso: ./scripts/build-macos.sh [--debug] [--no-dmg] [--clean]
#
# Requisitos no macOS:
#   - Rust (stable) com cargo
#   - Node.js + npm (Tauri CLI)
#   - Xcode Command Line Tools (clang, sdk)
#   - certificado Developer ID para assinatura (opcional)
#   - conta Apple Developer para notarização (opcional)
#
# Nota: não tente cross-compilar macOS a partir de Linux sem uma
# toolchain de cross-compilation e os SDKs da Apple.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

MODE="release"
BUNDLE="dmg"
CLEAN=0

for arg in "$@"; do
  case "$arg" in
    --debug) MODE="debug" ;;
    --no-dmg) BUNDLE="" ;;
    --clean) CLEAN=1 ;;
    --help|-h)
      echo "Uso: ./scripts/build-macos.sh [--debug] [--no-dmg] [--clean]"
      echo "  --debug    compila sem otimizações (cargo/tauri em modo debug)"
      echo "  --no-dmg   apenas gera o binário (sem empacotar DMG)"
      echo "  --clean    remove artefatos de build anteriores antes de compilar"
      exit 0 ;;
    *) echo "Opção desconhecida: $arg (use --help)" >&2; exit 2 ;;
  esac
done

echo "==> KeyPassXD build macOS ($MODE)"
echo "==> Verificando dependências do sistema…"
missing=0
for tool in cargo rustc node npm; do
  if ! command -v "$tool" >/dev/null 2>&1; then
    echo "ERRO: '$tool' não encontrado no PATH." >&2
    missing=1
  fi
done
if [ "$missing" -ne 0 ]; then
  exit 1
fi

if [ ! -x "$ROOT/node_modules/.bin/tauri" ]; then
  echo "==> Instalando Tauri CLI (devDependency)…"
  npm install --no-audit --no-fund
fi

if [ "$CLEAN" -eq 1 ]; then
  echo "==> Limpando artefatos…"
  cargo clean --manifest-path src-tauri/Cargo.toml || true
  rm -f "$ROOT/KeyPassXD.dmg"
fi

if [ -n "$BUNDLE" ]; then
  echo "==> Compilando e gerando DMG macOS…"
  if [ "$MODE" = "debug" ]; then
    ./node_modules/.bin/tauri build --debug --bundles dmg
  else
    ./node_modules/.bin/tauri build --bundles dmg
  fi
  DMG="$(find src-tauri/target/release/bundle/dmg src-tauri/target/debug/bundle/dmg -name 'KeyPassXD_*.dmg' -type f 2>/dev/null | head -n 1 || true)"
  if [ -z "$DMG" ]; then
    echo "ERRO: nenhum DMG do KeyPassXD encontrado em bundle/dmg." >&2
    exit 1
  fi
  cp "$DMG" "$ROOT/KeyPassXD.dmg"
  chmod +x "$ROOT/KeyPassXD.dmg"
  echo ""
  echo "==> Pronto!"
  echo "Pacote: $ROOT/KeyPassXD.dmg"
  echo "Execute com: open $ROOT/KeyPassXD.dmg"
else
  echo "==> Compilando apenas o binário…"
  if [ "$MODE" = "debug" ]; then
    cargo build --manifest-path src-tauri/Cargo.toml
    echo "Binário: $ROOT/src-tauri/target/debug/keypassxd"
  else
    cargo build --release --manifest-path src-tauri/Cargo.toml
    echo "Binário: $ROOT/src-tauri/target/release/keypassxd"
  fi
fi
