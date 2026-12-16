# KeyPassXD — extensão para Chromium

Acesse as senhas dos seus cofres **sem abrir o aplicativo**: a extensão lê a
**mesma pasta `keypassxd/`** onde o KeyPassXD salva os arquivos `.kdbx`,
descriptografa no próprio navegador (JS/WASM) e mostra tudo no
**painel lateral**, que abre com um clique no ícone da extensão.

**Somente leitura e 100% offline:** sem rede, sem autofill, sem editar o
cofre, sem salvar senha mestra em disco. A sessão desbloqueada vive só na
memória e bloqueia por inatividade (1/5/15 min) ou pelo botão **Bloquear**.

## Instalar (Chromium / Chrome / Brave / Edge)

Pré-requisito: Node.js para gerar o pacote (uma vez).

```bash
cd extension
npm install
npm run build
```

Isso gera:

- a **própria pasta `extension/` já carregável** (o build espelha
  `manifest.json`, `panel.html` e os bundles para a raiz);
- `dist/chromium/` — cópia idêntica, se preferir separar do código-fonte;
- `dist/keypassxd-extension-chromium.zip` — o mesmo conteúdo zipado.

No navegador: abra `chrome://extensions`, ative **Modo do desenvolvedor**
e clique em **Carregar sem compactação** escolhendo a pasta **`extension/`**
(pode ser a `extension/dist/chromium/`, tanto faz). Fixe o ícone do
KeyPassXD na barra de ferramentas.

> Se aparecer “O arquivo de manifesto está faltando”, você escolheu uma
> pasta sem build (código-fonte puro) — rode `npm run build` antes, ou
> escolha `extension/dist/chromium/`.

## Como usar

1. Clique no ícone do KeyPassXD (abre o painel lateral).
2. **Escolher pasta…** e selecione a pasta `keypassxd/` do aplicativo
   (a mesma onde ficam todos os `.kdbx`). No Chromium a pasta fica salva e
   é reusada nas próximas aberturas.
3. No **dropdown de cofres**, escolha o `.kdbx` (o mais recente vem primeiro;
   o último usado fica pré-selecionado — igual ao app).
4. Digite a **senha mestra** (e o **arquivo-chave**, se o cofre usar um) e
   clique em **Desbloquear**. Um cofre por vez.
5. Busque entradas, clique para ver o detalhe, copie usuário/senha, revele a
   senha (oculta de novo em 15 s) e copie o código **2FA (TOTP)** ao vivo.
6. O painel lateral fica ao lado da página atual; clique no ícone de novo para fechá-lo.

## Limitações conhecidas da v1

- **Cofres com cifra Twofish não abrem na extensão** (a lib JS `kdbxweb` só
  suporta AES-256 e ChaCha20). A extensão mostra um erro claro indicando
  abrir no aplicativo. AES-256 e ChaCha20 funcionam (validados contra os
  fixtures do app).
- Argon2 versão antiga (0x10) pode falhar a abertura com erro genérico de
  credencial; cofres atuais do KeePassXC/app usam 0x13.
- Entradas de **carteira crypto**: frase de recuperação e passphrase BIP39
  **nunca** são lidas pela extensão — use o aplicativo para esses segredos.
- Sem autofill: preencher formulários automaticamente ficou fora da v1.
- Escopo atual: **Chromium** (MV3 + `sidePanel`). Firefox foi removido do
  pacote v1 por decisão do projeto.

## Segurança

- Nenhuma permissão de acesso a sites (`host_permissions` ausente): a
  extensão só enxerga as próprias páginas.
- Senha mestra, arquivo-chave e conteúdo descriptografado **nunca** são
  persistidos (`storage.local` guarda apenas nome do último cofre, timeout
  de bloqueio e — no Chromium — o handle da pasta escolhida).
- CSP restrita (`'wasm-unsafe-eval'` só para o WASM do Argon2), sem rede,
  sem código remoto. Veja `SECURITY.md` na raiz do projeto.

## Desenvolvimento

```bash
npm test        # testes Node: fixtures KDBX, TOTP (RFC 6238), não-vazamento
npm run build   # gera dist/chromium + zip
```

Estrutura: `src/ui.js` (painel popup/sidepanel), `src/background.js`
(sessão em memória + auto-lock), `src/kdbx-session.js` (abertura KDBX via
kdbxweb), `src/folder.js` (File System Access), `src/totp.js`,
`manifests/chromium.json`, `build.mjs` (esbuild + zip próprio).
Dependências de runtime empacotadas: `kdbxweb` (MIT) e `argon2-browser`
(MIT) — licenças em `LICENSE-*.txt` dentro do pacote.
