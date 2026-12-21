# KeyPassXD

Gerenciador de senhas **100% local e offline**, para Linux, compatível com bancos **KDBX** do KeePassXC — desenvolvido em Rust com Tauri 2, sem contas, sem servidor, sem telemetria e sem nenhuma dependência de rede em tempo de execução.

## Funcionalidades

- **Cofres KDBX reais** — criar, abrir, bloquear, fechar e alterar credenciais; leitura de KDBX 3.x/4.x e escrita em KDBX 4.x (o KeePassXC abre os arquivos gerados).
- **Criptografia** — Argon2id, Argon2d e AES-KDF; cifras AES-256, ChaCha20 e Twofish; campos protegidos internos (ChaCha20/Salsa20); senha mestra e/ou arquivo-chave.
- **Entradas e grupos hierárquicos** — criar, editar, duplicar, mover, excluir (com lixeira), favoritar, tags, tipos de credencial (login, cartão, e-mail, servidor, Wi-Fi, licença, documento, SSH, carteira crypto, outros), campos personalizados e protegidos, anexos e histórico de versões com restauração.
- **Gerador de senhas** — aleatórias (CSPRNG do sistema operacional, sem viés), pronunciáveis e passphrases (EFF Large Wordlist local), com avaliação de força/entropia.
- **TOTP (2FA)** — segredo em campo protegido `otp` (formato otpauth:// do KeePassXC), código ao vivo com temporizador e QR Code local.
- **Dashboard e relatórios** — estatísticas reais do cofre; senhas fracas, repetidas/semelhantes, antigas, expiradas e entradas incompletas, calculados localmente.
- **Backup e restauração** — cópias KDBX criptografadas, backup automático configurável, exportação KDBX/CSV/XML (CSV/XML com confirmação explícita, pois são texto puro) e importação de KDBX/CSV/XML.
- **Segurança de sessão** — bloqueio manual e automático (inatividade, minimizar, perder o foco), limpeza automática da área de transferência (comparação por hash), gravação atômica (nunca corrompe o arquivo em caso de interrupção) e recusa de salvamento se o `.kdbx` mudou em disco.
- **Desktop Linux** — ícone na bandeja (tray) com bloquear/sair, instância única, opção de fechar para a bandeja, tema único escuro monocromático (fundo preto + campo ASCII), **PIN rápido opt-in** via cofre de chaves do sistema (Secret Service; desligado por padrão, 5 erros exigem a senha mestra).
- **Banco de dados** — configurações atuais de KDF/cifra à mostra, benchmark de Argon2id (~1s) com ajuste em um clique, troca dos parâmetros de KDF salvando o cofre, diagnóstico sem segredos para suporte e folha de emergência imprimível.
- **Extensão Chromium (somente leitura)** — sidepanel que acessa os cofres da mesma pasta `keypassxd/` sem abrir o app: dropdown de `.kdbx`, senha mestra/arquivo-chave, busca, copiar/revelar senha e TOTP 2FA. 100% local, sem rede (`extension/`).
- **Busca avançada** — operadores `tag:`, `type:`, `fav:true`, `has:totp` e `updated:>AAAA-MM-DD` combinados com texto livre; pré-visualização local de anexos de imagem/texto e QR Code de rede Wi-Fi para entradas do tipo Wi-Fi.

## Tecnologias

| Componente | Tecnologia |
|---|---|
| Linguagem / backend | Rust |
| Framework desktop | Tauri 2 |
| Formato de banco | KDBX 3.x/4.x via crate `keepass` (keepass-rs, MIT) |
| Frontend | HTML/CSS/JS vanilla (WebView local, sem bundler nem CDN) |
| Ícones | Lucide (arquivos SVG locais, ISC) |
| Fontes | Space Grotesk + JetBrains Mono (arquivos locais, OFL) |
| Distribuição (Linux) | AppImage |

## Requisitos de build

- Rust (stable) com Cargo
- Node.js + npm (apenas para o Tauri CLI de build)
- Linux: `webkit2gtk-4.1`, `gtk3`, `libsoup3` (cabeçalhos de desenvolvimento)

```bash
# Arch / Manjaro
sudo pacman -S rust nodejs npm webkit2gtk-4.1 gtk3 libsoup3

# Debian / Ubuntu
sudo apt install cargo nodejs npm libwebkit2gtk-4.1-dev libgtk-3-dev libsoup-3.0-dev
```

## Como compilar e executar

```bash
./build.sh            # gera ./KeyPassXD.AppImage na raiz do projeto
./KeyPassXD.AppImage  # executa (sem instalar nada além do AppImage)
```

Outras opções: `./build.sh --debug`, `./build.sh --no-appimage` (só o binário), `./build.sh --clean`.

Para desenvolvimento: `npx tauri dev` (requer servidor de frontend em `http://localhost:1420` servindo `src/`; qualquer servidor estático serve, ex.: `python3 -m http.server 1420 --directory src` em outro terminal).

## Como usar

1. **Criar cofre** — tela inicial › *Criar novo cofre*: escolha nome e local do arquivo `.kdbx`, defina senha mestra forte (arquivo-chave opcional, recomendado), KDF e cifra. *Não existe recuperação de senha.*
2. **Abrir cofre do KeePassXC** — *Abrir cofre*, selecione o `.kdbx`, informe senha e/ou arquivo-chave. Bancos KDBX 3.x são convertidos para 4.x ao salvar.
3. **Backups** — página *Backup*: crie cópias `.kdbx` criptografadas com resto; restaure a partir do histórico (uma cópia preventiva do banco atual é guardada automaticamente).

## Testes

```bash
cargo test --manifest-path src-tauri/Cargo.toml   # integração KDBX, gerador, força, TOTP
./scripts/offline-audit.sh                        # auditoria estática de rede
```

## Licença

GPL-3.0-or-later (veja [LICENSE](LICENSE)). Componentes de terceiros mantêm suas licenças (a crate `keepass` é MIT; ícones Lucide ISC; fontes OFL).

O KeyPassXD é um projeto independente: não é afiliado ao KeePassXC nem ao KeePass, e nenhum código-fonte deles foi copiado — a interoperabilidade usa o formato público KDBX.
