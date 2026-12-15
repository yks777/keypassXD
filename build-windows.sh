#!/usr/bin/env bash
# Build Windows (executar em host Windows com Rust + WebView2).
# A arquitetura é multiplataforma (Tauri 2); nenhum código específico de
# Linux está no núcleo. Em um host Windows, rode:
#   npm install
#   npx tauri build --bundles nsis,msi
# Este script apenas centraliza o comando para não esquecer as flags.
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")"
if [ "$(uname -s)" != "Linux" ] && [ "$(uname -s | cut -c1-4)" != "MINGW" ] && [ "$(uname -s | cut -c1-4)" != "MSYS" ]; then
  echo "AVISO: este host não é Windows. Use um host Windows (com WebView2) para gerar o instalador." >&2
fi
echo "Para gerar o instalador Windows, execute em um host Windows:"
echo "  npm install"
echo "  npx tauri build --bundles nsis,msi"
