#!/usr/bin/env bash
# KeyPassXD — verificação pré-release (check-release)
# Executa todos os checks necessários antes de gerar um Release Candidate.
# Uso: ./scripts/check-release.sh
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

fail=0

echo "==> KeyPassXD pre-release check"
echo ""

# ---------------------------------------------------------------
# 1. Versões sincronizadas
# ---------------------------------------------------------------
echo "1/8 — Versões sincronizadas (package.json, Cargo.toml, tauri.conf.json)…"
if ! ./scripts/release.sh --check >/dev/null 2>&1; then
  echo "   ERRO: versões divergentes. Rode ./scripts/release.sh bump X.Y.Z"
  ./scripts/release.sh --check || true
  fail=1
else
  echo "   OK: versões sincronizadas"
fi

# ---------------------------------------------------------------
# 2. cargo check (todas as combinações de features)
# ---------------------------------------------------------------
echo "2/8 — cargo check (todas as feature flags)…"
for feat in "" "--features phase-1" "--features phase-2" "--features phase-1,phase-2" "--features phase-3" "--features phase-1,phase-2,phase-3"; do
  if ! cargo check --manifest-path src-tauri/Cargo.toml $feat >/dev/null 2>&1; then
    echo "   ERRO: cargo check falhou com features: $feat"
    cargo check --manifest-path src-tauri/Cargo.toml $feat 2>&1 | tail -5
    fail=1
  else
    echo "   OK: features [$feat]"
  fi
done

# ---------------------------------------------------------------
# 3. cargo test
# ---------------------------------------------------------------
echo "3/8 — cargo test…"
if ! cargo test --manifest-path src-tauri/Cargo.toml >/dev/null 2>&1; then
  echo "   ERRO: testes falharam"
  cargo test --manifest-path src-tauri/Cargo.toml 2>&1 | tail -20
  fail=1
else
  echo "   OK: todos os testes passando"
fi

# ---------------------------------------------------------------
# 4. cargo clippy
# ---------------------------------------------------------------
echo "4/8 — cargo clippy…"
if ! cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets >/dev/null 2>&1; then
  echo "   AVISO: clippy encontrou problemas (verificar manualmente)"
  cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets 2>&1 | grep -E "^warning" | head -10
  # clippy warnings não falham o check-release, apenas avisam
else
  echo "   OK: clippy sem avisos"
fi

# ---------------------------------------------------------------
# 5. Auditoria offline (frontend sem rede)
# ---------------------------------------------------------------
echo "5/8 — Auditoria offline (scripts/offline-audit.sh)…"
if ! ./scripts/offline-audit.sh >/dev/null 2>&1; then
  echo "   ERRO: auditoria offline falhou"
  ./scripts/offline-audit.sh 2>&1 | tail -10
  fail=1
else
  echo "   OK: nenhuma referência remota no frontend"
fi

# ---------------------------------------------------------------
# 6. AppImage build (Linux)
# ---------------------------------------------------------------
echo "6/8 — Build do AppImage Linux…"
if [ -f KeyPassXD.AppImage ] && [ -x KeyPassXD.AppImage ]; then
  echo "   OK: AppImage já existe em $ROOT/KeyPassXD.AppImage"
elif command -v pkg-config >/dev/null 2>&1 && pkg-config --exists webkit2gtk-4.1 2>/dev/null; then
  echo "   AVISO: AppImage não encontrado; rode ./build.sh para gerar"
else
  echo "   AVISO: dependências do sistema para AppImage não presentes; pule este check no CI Linux"
fi

# ---------------------------------------------------------------
# 7. Checksums
# ---------------------------------------------------------------
echo "7/8 — Checksums SHA-256…"
if [ -f SHA256SUMS ]; then
  echo "   OK: SHA256SUMS existe"
  if [ -f KeyPassXD.AppImage ]; then
    if sha256sum -c SHA256SUMS >/dev/null 2>&1; then
      echo "   OK: checksum do AppImage confere"
    else
      echo "   ERRO: checksum do AppImage não confere com SHA256SUMS"
      fail=1
    fi
  fi
else
  echo "   AVISO: SHA256SUMS não encontrado; gere com ./scripts/release.sh checksum --write"
fi

# ---------------------------------------------------------------
# 8. Changelog
# ---------------------------------------------------------------
echo "8/8 — Changelog…"
if [ -f CHANGELOG.md ]; then
  if grep -q "\[Não lançado\]" CHANGELOG.md 2>/dev/null; then
    echo "   OK: seção [Não lançado] presente no CHANGELOG.md"
  else
    echo "   AVISO: seção [Não lançado] não encontrada no CHANGELOG.md"
  fi
else
  echo "   ERRO: CHANGELOG.md não encontrado"
  fail=1
fi

echo ""
if [ "$fail" -ne 0 ]; then
  echo "RESULTADO: FALHOU — corrija os itens acima antes do release."
  exit 1
fi
echo "RESULTADO: todos os checks pré-release passaram."
