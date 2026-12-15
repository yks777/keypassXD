#!/usr/bin/env bash
# Build macOS (executar em host macOS com Xcode CLT).
# A arquitetura é multiplataforma (Tauri 2); nenhum código específico de
# Linux está no núcleo. Em um host macOS, rode:
#   npm install
#   npx tauri build --bundles dmg,app
# (ícone .icns deve ser gerado antes com: npx tauri icon src-tauri/icons/icon.png)
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")"
if [ "$(uname -s)" != "Darwin" ]; then
  echo "AVISO: este host não é macOS. Use um host macOS para gerar .dmg/.app." >&2
fi
echo "Para gerar o pacote macOS, execute em um host macOS:"
echo "  npm install && npx tauri icon src-tauri/icons/icon.png"
echo "  npx tauri build --bundles dmg,app"
