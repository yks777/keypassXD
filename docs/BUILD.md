# KeyPassXD — Guia de Build

Documenta como compilar o KeyPassXD a partir do código-fonte.

**Versão:** 1.0.0  
**Plataforma de build recomendada:** Linux

---

## 1. PRÉ-REQUISITOS

### Linux

| Pacote | Debian/Ubuntu | Arch/Manjaro |
|--------|---------------|--------------|
| Rust + Cargo | `cargo` (via rustup) | `rust` |
| Node.js + npm | `nodejs npm` | `nodejs npm` |
| WebKitGTK | `libwebkit2gtk-4.1-dev` | `webkit2gtk-4.1` |
| GTK+3 | `libgtk-3-dev` | `gtk3` |
| libsoup3 | `libsoup-3.0-dev` | `libsoup3` |
| pkg-config | `pkg-config` | `pkg-config` |

Exemplo (Debian/Ubuntu):

```bash
sudo apt install cargo nodejs npm libwebkit2gtk-4.1-dev libgtk-3-dev libsoup-3.0-dev pkg-config
```

### Windows

- Rust (stable) com cargo
- Node.js + npm
- MSVC Build Tools (Visual Studio Build Tools)
- WiX Toolset ou NSIS (para instalador)

### macOS

- Rust (stable) com cargo
- Node.js + npm
- Xcode Command Line Tools

---

## 2. COMPILAR (LINUX)

```bash
# Clone o repositório
git clone <repositorio>
cd keypassXD

# Build em modo release (gera AppImage)
./build.sh

# Ou apenas o binário (sem AppImage)
./build.sh --no-appimage

# Modo debug
./build.sh --debug

# Limpar e rebuildar
./build.sh --clean
```

O AppImage fica em `./KeyPassXD.AppImage`. Execute sem instalar:

```bash
./KeyPassXD.AppImage
```

---

## 3. COMPILAR (WINDOWS)

No Windows, com PowerShell:

```powershell
.\scripts\build-windows.ps1          # release com MSI
.\scripts\build-windows.ps1 --debug  # debug
.\scripts\build-windows.ps1 --no-msi # só o binário
```

O instalador MSI fica em `./KeyPassXD-Setup.msi`.

---

## 4. COMPILAR (MACOS)

No macOS:

```bash
./scripts/build-macos.sh             # release com DMG
./scripts/build-macos.sh --debug     # debug
./scripts/build-macos.sh --no-dmg    # só o binário
```

O DMG fica em `./KeyPassXD.dmg`.

---

## 5. DESENVOLVIMENTO (TAURI DEV)

Para desenvolvimento com recarregamento automático:

```bash
# Terminal 1: servidor estático para o frontend
python3 -m http.server 1420 --directory src

# Terminal 2: tauri dev
npx tauri dev
```

O Tauri aponta para `http://localhost:1420` (definido em `tauri.conf.json`).

---

## 6. SCRIPTS DE BUILD

| Script | Plataforma | Descrição |
|--------|-----------|-----------|
| `build.sh` | Linux | Gera AppImage ou binário |
| `build-linux.sh` | Linux | Alias para `build.sh` |
| `scripts/build-windows.ps1` | Windows | Gera instalador MSI ou binário |
| `scripts/build-macos.sh` | macOS | Gera DMG ou binário |
| `scripts/check-release.sh` | Todas | Verificações pré-release |
| `scripts/release.sh` | Todas | Versionamento, checksums, assinatura |

---

## 7. CROSS-COMPILATION

Não é recomendado cross-compilar para Windows ou macOS a partir de Linux sem uma toolchain de cross-compilation completa e os SDKs respectivos. Use máquinas ou runners de CI dedicados para cada plataforma.
