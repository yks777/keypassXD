#!/usr/bin/env bash
# Atalho Linux: delega para build.sh (AppImage).
set -euo pipefail
exec "$(dirname "${BASH_SOURCE[0]}")/build.sh" "$@"
