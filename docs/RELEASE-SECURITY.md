# KeyPassXD — RELEASE-SECURITY.md

Assinatura de código e integridade de artefatos de distribuição.

**Data:** 2026-12-16  
**Versão:** 1.0.0  
**Regra fundamental:** nunca armazenar chaves privadas de assinatura no repositório. Nunca afirmar que um artefato está assinado ou notarizado quando não estiver.

---

## 1. PRINCÍPIOS

- Todo artefato de distribuição deve ter um checksum SHA-256 publicado.
- Assinatura de código é opcional (depende de infraestrutura de chaves disponível).
- Chaves privadas nunca entram no git, nem em CI como arquivos comitados.
- Checksums são gerados após o build e antes da assinatura.

---

## 2. CHECKSUMS (todas as plataformas)

Após gerar o artefato (AppImage, MSI, DMG), gere o SHA-256:

```bash
# Linux (AppImage)
sha256sum KeyPassXD.AppImage > SHA256SUMS

# Verificar
sha256sum -c SHA256SUMS
```

O script `scripts/release.sh checksum` automatiza isso:

```bash
./scripts/release.sh checksum KeyPassXD.AppImage --write
```

Verifique os checksums antes de publicar:

```bash
./scripts/release.sh --check        # versões sincronizadas
sha256sum -c SHA256SUMS             # checksums conferem
```

---

## 3. ASSINATURA POR PLATAFORMA

### Linux — minisign (detached)

O projeto usa `minisign` para assinatura desanexada de artefatos Linux:

```bash
# Assinar (requer chave secreta configurada)
./scripts/release.sh sign <chave-secreta> <arquivo>

# Verificar (qualquer pessoa com a chave pública)
minisign -Vm KeyPassXD.AppImage -x KeyPassXD.AppImage.minisig -P <chave-publica>
```

- A chave secreta **não** fica no repositório.
- A assinatura é opcional: se não houver chave configurada, o artefato é distribuído apenas com checksum SHA-256.
- Nunca afirmar que o AppImage está assinado se não houver `.minisig` gerado.

### Windows — Authenticode

No Windows, o instalador (MSI/NSIS) deve ser assinado com Authenticode:

1. Obter um certificado de código de uma CA confiável (ex.: DigiCert, Sectigo).
2. Assinar o instalador com `signtool` (Windows SDK):

```powershell
signtool sign /f <certificado.pfx> /p <senha> /t http://timestamp.digicert.com KeyPassXD-Setup.msi
```

3. Verificar:

```powershell
signtool verify /pa KeyPassXD-Setup.msi
```

- O certificado `.pfx` e a senha **não** ficam no repositório.
- Eles são fornecidos pelo CI/CD ou pelo responsável pelo release via variáveis de ambiente.
- Nunca afirmar que o instalador está assinado se o `signtool` não foi executado com sucesso.

### macOS — Developer ID + Notarização

No macOS, o app deve ser assinado com Developer ID e notarizado pela Apple:

1. Obter certificados Developer ID Application e Developer ID Installer da Apple Developer.
2. Assinar o `.app`:

```bash
codesign --deep --force --sign "Developer ID Application: <equipe>" \
  --entitlements entitlements.plist KeyPassXD.app
```

3. Gerar DMG e notarizar:

```bash
xcrun notarytool submit KeyPassXD.dmg --keychain-profile "<perfil>" --wait
xcrun stapler staple KeyPassXD.dmg
```

4. Verificar Gatekeeper:

```bash
spctl --assess --type execute KeyPassXD.app
```

- Certificados e perfis de keychain **não** ficam no repositório.
- Nunca afirmar que o app está notarizado se `xcrun notarytool` não foi executado com sucesso.

---

## 4. SBOM (Lista de Componentes de Software)

Para cada release, gerar um SBOM dos artefatos:

### Rust (cargo)

```bash
cargo tree --manifest-path src-tauri/Cargo.toml > sbom-rust.txt
```

Ou usar `cargo-sbom` se disponível:

```bash
cargo sbom --manifest-path src-tauri/Cargo.toml --format spdx > sbom-rust.spdx
```

### Frontend

O frontend é vanilla JS/CSS/HTML sem dependências de runtime. O único arquivo de dependência é `package-lock.json` (apenas devDependencies para build).

### Licenças de terceiros

O `deny.toml` controla licenças permitidas no build. Licenças permitidas:
MIT, MIT-0, Apache-2.0, ISC, BSD-2-Clause, BSD-3-Clause, Zlib, MPL-2.0, Unicode-3.0, Unicode-DFS-2016, CC0-1.0, Unlicense, BSL-1.0.

O próprio KeyPassXD é GPL-3.0-or-later.

---

## 5. PROCEDIMENTO DE RELEASE

1. `./scripts/release.sh --check` — versões sincronizadas.
2. `./scripts/check-release.sh` — todos os checks pré-release.
3. `./build.sh` (Linux) — gerar AppImage.
4. `./scripts/release.sh checksum KeyPassXD.AppImage --write` — gerar SHA256SUMS.
5. (opcional) `./scripts/release.sh sign <chave> KeyPassXD.AppImage` — assinar com minisign.
6. Publicar artefato + SHA256SUMS + (opcional) .minisig.
7. Tag Git: `v1.0.0` ou `v1.0.0-rc.1`.

---

## 6. VERIFICAÇÃO POR USUÁRIOS

Usuários podem verificar a integridade de um release:

```bash
# 1. Baixar o artefato, SHA256SUMS e (opcional) .minisig
# 2. Verificar checksum
sha256sum -c SHA256SUMS

# 3. (opcional) Verificar assinatura minisign
minisign -Vm KeyPassXD.AppImage -x KeyPassXD.AppImage.minisig -P <chave-publica>

# 4. (opcional, Windows) Verificar assinatura Authenticode
signtool verify /pa KeyPassXD-Setup.msi

# 5. (opcional, macOS) Verificar Gatekeeper e notarização
spctl --assess --type execute KeyPassXD.app
```

---

## 7. O QUE NÃO FAZER

- Não commitar chaves privadas (`.pem`, `.pfx`, `.key`, `minisign.key`) no git.
- Não commitar senhas de certificado no CI (usar variáveis de ambiente ou secrets do CI).
- Não afirmar que um artefato está assinado se não houver evidência verificável.
- Não distribuir builds de plataformas não testadas (ex.: Windows/macOS sem CI dedicado).
- Não pular a verificação de checksum antes de publicar.
