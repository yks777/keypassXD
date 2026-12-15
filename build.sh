#!/usr/bin/env bash
# KeyPassXD — script de build (Linux)
# Uso: ./build.sh [--debug] [--no-appimage] [--clean] [--help]
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
cd "$ROOT"

MODE="release"
BUNDLE="appimage"
CLEAN=0

for arg in "$@"; do
  case "$arg" in
    --debug) MODE="debug" ;;
    --no-appimage) BUNDLE="" ;;
    --clean) CLEAN=1 ;;
    --help|-h)
      echo "Uso: ./build.sh [--debug] [--no-appimage] [--clean]"
      echo "  --debug        compila sem otimizações (cargo/tauri em modo debug)"
      echo "  --no-appimage  apenas gera o binário (sem empacotar AppImage)"
      echo "  --clean        remove artefatos de build anteriores antes de compilar"
      exit 0 ;;
    *) echo "Opção desconhecida: $arg (use --help)" >&2; exit 2 ;;
  esac
done

echo "==> KeyPassXD build ($MODE)"
echo "==> Verificando dependências do sistema…"
missing=0
for tool in cargo rustc node npm; do
  if ! command -v "$tool" >/dev/null 2>&1; then
    echo "ERRO: '$tool' não encontrado no PATH." >&2
    missing=1
  fi
done
for pkg in webkit2gtk-4.1 gtk+-3.0 libsoup-3.0; do
  if ! pkg-config --exists "$pkg" 2>/dev/null; then
    echo "ERRO: pacote '$pkg' não encontrado (pkg-config)." >&2
    echo "      No Arch/Manjaro: sudo pacman -S webkit2gtk-4.1 gtk3 libsoup3" >&2
    echo "      No Debian/Ubuntu: sudo apt install libwebkit2gtk-4.1-dev libgtk-3-dev libsoup-3.0-dev" >&2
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
  rm -f "$ROOT/KeyPassXD.AppImage"
fi

export APPIMAGE_EXTRACT_AND_RUN="${APPIMAGE_EXTRACT_AND_RUN:-1}"

if [ -n "$BUNDLE" ]; then
  echo "==> Compilando e gerando AppImage…"
  if [ "$MODE" = "debug" ]; then
    ./node_modules/.bin/tauri build --debug --bundles appimage
  else
    ./node_modules/.bin/tauri build --bundles appimage
  fi
  APPIMAGE="$(find src-tauri/target/release/bundle/appimage src-tauri/target/debug/bundle/appimage -name '*.AppImage' -type f 2>/dev/null | head -n 1)"
  if [ -z "$APPIMAGE" ]; then
    echo "ERRO: nenhum AppImage do KeyPassXD encontrado em bundle/appimage." >&2
    exit 1
  fi
  if [ -z "$APPIMAGE" ]; then
    echo "ERRO: nenhum AppImage foi gerado." >&2
    exit 1
  fi
  cp "$APPIMAGE" "$ROOT/KeyPassXD.AppImage"
  chmod +x "$ROOT/KeyPassXD.AppImage"
  echo ""
  echo "==> Pronto!"
  echo "AppImage: $ROOT/KeyPassXD.AppImage"
  echo "Execute com: $ROOT/KeyPassXD.AppImage"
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
