# KeyPassXD — RELEASE-PROCESS.md

Processo de lançamento de releases do KeyPassXD.

**Versão:** 1.0.0

---

## 1. VERSIONAMENTO

Usamos [Semantic Versioning](https://semver.org/):

- `MAJOR.MINOR.PATCH` (ex.: `1.0.0`, `1.1.0`, `1.1.1`)
- Pré-release: `1.0.0-rc.1`, `1.0.0-rc.2`

Versão sincronizada em três arquivos:
- `package.json`
- `src-tauri/Cargo.toml`
- `src-tauri/tauri.conf.json`

---

## 2. CHECKLIST PRÉ-RELEASE

Antes de qualquer release, execute:

```bash
./scripts/check-release.sh
```

Isso verifica:
1. Versões sincronizadas
2. `cargo check` em todas as combinações de feature flags
3. `cargo test` passando
4. `cargo clippy` sem novos avisos
5. Auditoria offline (sem referências remotas no frontend)
6. AppImage presente (Linux)
7. Checksums SHA-256
8. Changelog com seção `[Não lançado]`

---

## 3. CRIAR UM RELEASE

### 3.1. Bump de versão

```bash
./scripts/release.sh bump 1.0.0          # release estável
./scripts/release.sh bump 1.0.0-rc.1     # release candidate
```

Isso atualiza os três arquivos canônicos e verifica a sincronia.

### 3.2. Atualizar CHANGELOG.md

Mova itens de `[Não lançado]` para a nova versão, com data.

### 3.3. Build dos artefatos

Linux (AppImage):

```bash
./build.sh
```

Windows (MSI) — em máquina Windows:

```powershell
.\scripts\build-windows.ps1
```

macOS (DMG) — em máquina macOS:

```bash
./scripts/build-macos.sh
```

### 3.4. Checksums

```bash
./scripts/release.sh checksum KeyPassXD.AppImage --write
```

Repita para cada artefato (MSI, DMG).

### 3.5. Assinatura (opcional)

Linux (minisign):

```bash
./scripts/release.sh sign <chave-secreta> KeyPassXD.AppImage
```

Windows (Authenticode) — usar `signtool` com certificado.

macOS (Developer ID + notarização) — usar `codesign` e `xcrun notarytool`.

---

## 4. PUBLICAR

1. Crie a tag Git: `git tag v1.0.0`
2. Suba a tag: `git push origin v1.0.0`
3. Crie o release no GitHub (ou outra plataforma) com:
   - Artefatos (AppImage, MSI, DMG)
   - SHA256SUMS
   - Assinaturas (.minisig, Authenticode, notarização)
   - Release notes baseadas no CHANGELOG

---

## 5. PÓS-RELEASE

- Adicione itens pendentes à seção `[Não lançado]` do CHANGELOG.
- Monitore issues relatadas por usuários.
- Planeje o próximo release (patch, minor ou major).

---

## 6. O QUE NÃO FAZER

- Não commitar chaves privadas de assinatura.
- Não publicar artefatos sem verificar checksums.
- Não afirmar que um artefato está assinado se não houver assinatura verificável.
- Não criar release sem passar pelo `check-release.sh`.
