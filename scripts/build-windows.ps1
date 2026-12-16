#!/usr/bin/env pwsh
# KeyPassXD — script de build (Windows)
# Uso: ./scripts/build-windows.ps1 [--debug] [--no-msi] [--clean]
#
# Requisitos no Windows:
#   - Rust (stable) com cargo
#   - Node.js + npm (Tauri CLI)
#   - MSVC build tools (Visual Studio Build Tools)
#   - WiX Toolset ou NSIS (para instalador MSI/NSIS)
#   - makensis (NSIS) se gerar instalador NSIS
#
# Nota: não tente cross-compilar Windows a partir de Linux sem uma
# toolchain de cross-compilation apropriada (mxscc, mingw-w64, etc.).
$ErrorActionPreference = "Stop"

$ROOT = Split-Path -Parent $MyInvocation.MyCommand.Definition
$ROOT = Resolve-Path "$ROOT/.."

$MODE = "release"
$BUNDLE = "msi"
$CLEAN = $false

foreach ($arg in $args) {
  switch ($arg) {
    "--debug" { $MODE = "debug" }
    "--no-msi" { $BUNDLE = $null }
    "--clean" { $CLEAN = $true }
    "--help" -or "-h" {
      Write-Host "Uso: ./scripts/build-windows.ps1 [--debug] [--no-msi] [--clean]"
      Write-Host "  --debug    compila sem otimizações (cargo/tauri em modo debug)"
      Write-Host "  --no-msi   apenas gera o binário (sem empacotar instalador)"
      Write-Host "  --clean    remove artefatos de build anteriores antes de compilar"
      exit 0
    }
    default { Write-Error "Opção desconhecida: $arg (use --help)"; exit 2 }
  }
}

Write-Host "==> KeyPassXD build do Windows ($MODE)"
Write-Host "==> Verificando dependências do sistema…"

$missing = $false
foreach ($tool in @("cargo", "rustc", "node", "npm")) {
  if (-not (Get-Command $tool -ErrorAction SilentlyContinue)) {
    Write-Error "ERRO: '$tool' não encontrado no PATH."
    $missing = $true
  }
}
if ($missing) { exit 1 }

if (Test-Path "$ROOT/node_modules/.bin/tauri") {
  Write-Host "==> Tauri CLI já instalado."
} else {
  Write-Host "==> Instalando Tauri CLI (devDependency)…"
  npm install --no-audit --no-fund
}

if ($CLEAN) {
  Write-Host "==> Limpando artefatos…"
  & cargo clean --manifest-path "$ROOT/src-tauri/Cargo.toml" || true
  if (Test-Path "$ROOT/KeyPassXD-Setup.msi") { Remove-Item "$ROOT/KeyPassXD-Setup.msi" -Force }
}

if ($BUNDLE) {
  Write-Host "==> Compilando e gerando instalador Windows…"
  if ($MODE -eq "debug") {
    & ./node_modules/.bin/tauri build --debug --bundles msi
  } else {
    & ./node_modules/.bin/tauri build --bundles msi
  }
  $MSI = Get-ChildItem -Path "$ROOT/src-tauri/target/release/bundle/msi", "$ROOT/src-tauri/target/debug/bundle/msi" -Filter "KeyPassXD_*.msi" -Recurse -ErrorAction SilentlyContinue | Select-Object -First 1
  if (-not $MSI) {
    Write-Error "ERRO: nenhum instalador MSI encontrado em bundle/msi."
    exit 1
  }
  Copy-Item $MSI.FullName "$ROOT/KeyPassXD-Setup.msi"
  Write-Host ""
  Write-Host "==> Pronto!"
  Write-Host "Instalador: $ROOT/KeyPassXD-Setup.msi"
} else {
  Write-Host "==> Compilando apenas o binário…"
  if ($MODE -eq "debug") {
    & cargo build --manifest-path "$ROOT/src-tauri/Cargo.toml"
    Write-Host "Binário: $ROOT/src-tauri/target/debug/keypassxd.exe"
  } else {
    & cargo build --release --manifest-path "$ROOT/src-tauri/Cargo.toml"
    Write-Host "Binário: $ROOT/src-tauri/target/release/keypassxd.exe"
  }
}
