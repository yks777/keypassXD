# KeyPassXD — Guia de Instalação

**Versão:** 1.0.0  
**Plataforma principal:** Linux (AppImage)

---

## 1. BAIXAR

Acesse a página de releases do KeyPassXD e baixe:

| Arquivo | Descrição |
|---------|-----------|
| `KeyPassXD.AppImage` | Aplicativo pronto para executar no Linux |
| `SHA256SUMS` | Checksums SHA-256 para verificação de integridade |
| `KeyPassXD.AppImage.minisig` | (opcional) Assinatura minisign |

---

## 2. VERIFICAR INTEGRIDADE (RECOMENDADO)

Antes de executar, verifique o checksum:

```bash
sha256sum -c SHA256SUMS
```

Se a assinatura minisig estiver disponível:

```bash
minisign -Vm KeyPassXD.AppImage -x KeyPassXD.AppImage.minisig -P <chave-publica>
```

---

## 3. EXECUTAR (LINUX)

O AppImage não precisa de instalação:

```bash
chmod +x KeyPassXD.AppImage
./KeyPassXD.AppImage
```

Primeira execução: o KeyPassXD pedirá para escolher uma pasta onde os cofres (`.kdbx`) serão armazenados. Ele cria uma subpasta `keypassxd/` dentro dela.

---

## 4. PRIMEIRO USO (ONBOARDING)

1. **Escolher pasta de cofres** — o KeyPassXD cria `keypassxd/` dentro da pasta escolhida.
2. **Criar cofre** — defina nome, senha mestra forte (arquivo-chave opcional mas recomendado), KDF e cifra.
   - **Não existe recuperação de senha.** Se perder a senha mestra, os dados são irrecuperáveis.
3. **Criar primeira entrada** — título, usuário, senha, URL, tags.
4. **Gerar senha** — use o gerador integrado (CSPRNG, sem viés).
5. **Backup** — crie um backup do cofre na página Backup.

---

## 5. DESINSTALAÇÃO

Basta excluir o arquivo `KeyPassXD.AppImage`. Os cofres (`.kdbx`) e as configurações permanecem no sistema:

- Cofres: na pasta `keypassxd/` que você escolheu.
- Configurações: no diretório de configuração do sistema (ex.: `~/.config/keypassxd/`).

**A desinstalação nunca exclui automaticamente os cofres do usuário.**

---

## 6. WINDOWS / macOS

Atualmente não há instaladores oficiais para Windows nem macOS. O ambiente de build e validação é Linux. Para usar nessas plataformas, é necessário compilar a partir do código-fonte em máquina adequada (consultar `docs/BUILD.md`).
