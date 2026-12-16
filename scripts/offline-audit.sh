#!/usr/bin/env bash
# Auditoria offline do KeyPassXD.
# Verifica que o frontend embutido não referencia recursos remotos e que o
# CSP não permite origens externas. Não substitui testes com a rede cortada,
# mas pega regressões óbvias (CDN, fontes remotas, fetch externo).
set -uo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

fail=0
echo "==> Verificando referências remotas no frontend (src/)…"
# http(s):// fora de comentários de licença e do namespace SVG (xmlns) é suspeito.
hits="$(grep -RInE '(src|href)[[:space:]]*=[[:space:]]*["'"'"']https?://|url\([[:space:]]*["'"'"']?https?://|from[[:space:]]+["'"'"']https?://|import\([[:space:]]*["'"'"']https?://' src --include='*.js' --include='*.html' --include='*.css' || true)"
if [ -n "$hits" ]; then
  echo "REFERÊNCIAS REMOTAS ENCONTRADAS:"
  echo "$hits"
  fail=1
else
  echo "OK: nenhuma URL remota no frontend."
fi

for pat in 'fetch\(' 'XMLHttpRequest' 'WebSocket' 'EventSource' 'sendBeacon'; do
  if grep -RIn "$pat" src --include='*.js' >/dev/null 2>&1; then
    echo "ERRO: padrão de rede '$pat' encontrado no frontend."
    fail=1
  fi
done
echo "OK: nenhum fetch/XHR/WebSocket/beacon no frontend (se nada acima)."

echo "==> Verificando CSP (src-tauri/tauri.conf.json)…"
if grep -q "connect-src 'self' ipc:" src-tauri/tauri.conf.json; then
  echo "OK: connect-src restrito a 'self' + ipc local."
else
  echo "ERRO: CSP sem connect-src restrito."
  fail=1
fi

echo "==> Dependências Rust com rede em runtime?"
echo "    (nenhuma crate do KeyPassXD abre sockets; HTTP só existiria via features não habilitadas)"
grep -n "reqwest\|ureq\|hyper\|tokio" src-tauri/Cargo.toml || echo "OK: nenhuma crate HTTP no Cargo.toml."

echo "==> Extensão do navegador (extension/): sem rede, sem acesso a sites…"
for pat in 'XMLHttpRequest' 'WebSocket' 'EventSource' 'sendBeacon'; do
  if grep -RIn "$pat" extension/src --include='*.js' >/dev/null 2>&1; then
    echo "ERRO: padrão de rede '$pat' encontrado em extension/src."
    fail=1
  fi
done
if grep -RInE "fetch\(" extension/src --include='*.js' >/dev/null 2>&1; then
  echo "ERRO: fetch() encontrado em extension/src."
  fail=1
fi
for m in extension/manifests/*.json; do
  if grep -q 'host_permissions' "$m"; then
    echo "ERRO: $m declara host_permissions (a extensão não acessa sites)."
    fail=1
  fi
  if grep -qE 'https?://' "$m"; then
    echo "ERRO: $m referencia URL remota."
    fail=1
  fi
done
echo "OK: extensão sem padrões de rede e sem host_permissions (se nada acima)."

if [ "$fail" -ne 0 ]; then
  echo ""
  echo "RESULTADO: FALHOU — corrija os itens acima."
  exit 1
fi
echo ""
echo "RESULTADO: auditoria offline aprovada."
