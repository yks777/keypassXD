# Changelog

Formato baseado em [Keep a Changelog](https://keepachangelog.com/pt-BR/1.1.0/),
versionamento [SemVer](https://semver.org/lang/pt-BR/).

## [1.0.0] — 2026-12-16

### Adicionado
- Extensão de navegador para Chromium em `extension/` (somente leitura):
  sidepanel aberto pelo clique no ícone, lê a mesma pasta `keypassxd/` do app,
  dropdown de cofres igual ao desktop, desbloqueio com senha mestra e/ou
  arquivo-chave, busca, copiar/revelar senha e copiar TOTP ao vivo —
  descriptografia JS/WASM local (kdbxweb + Argon2), sessão só em memória,
  sem rede e sem permissão de acesso a sites. Cofres Twofish mostram erro
  explícito (abrir no app). Ver `extension/README.md`.
- Roadmap público de melhorias 0.2 → 1.0 em `.kilo/plans/`
  (`1797448500000-roadmap-melhorias-0.2-1.0.md`).
- CI no GitHub Actions (`.github/workflows/ci.yml`): fmt, clippy `-D warnings`,
  testes, auditoria offline e build de AppImage em tags com checksum SHA-256.
- `scripts/release.sh`: `--check` (versão sincronizada em `package.json`,
  `Cargo.toml` e `tauri.conf.json`), `bump X.Y.Z` e `checksum`.
- `SECURITY.md` com modelo de ameaças e canal de divulgação.

### Adicionado (distribuição apenas AppImage)
- Bandeja do sistema (abrir/bloquear/sair), instância única e opção
  "fechar vai para a bandeja".
- PIN rápido opt-in via keyring do SO (Argon2id + XChaCha20-Poly1305,
  máx. 5 erros por sessão bloqueada).
- Tema claro/escuro/sistema, folha de emergência imprimível, diagnóstico
  sem segredos, benchmark e troca de parâmetros de KDF no cofre aberto.
- Busca avançada (`tag:`, `type:`, `fav:`, `has:totp`, `updated:`),
  pré-visualização de anexos (imagem/texto ≤ 2 MiB), QR de rede Wi-Fi e
  auto-ocultação em 15s de senhas/frases reveladas no painel de detalhes.
- `vault_reload` + modal de conflito ao detectar alteração externa do
  arquivo (salvar cópia das alterações e/ou recarregar do disco).
- Core dumps desligados no Linux (`PR_SET_DUMPABLE`) e job `cargo-deny`.

### Segurança
- Proteção contra sobrescrita externa: a sessão guarda o fingerprint
  (SHA-256) do `.kdbx` e `save_session` recusa salvar com
  `EXTERNAL_CHANGE` se o arquivo mudou em disco desde a abertura.
- Clipboard: a limpeza automática compara por hash SHA-256, sem reter o
  texto claro na thread temporizada.
- Remediação da auditoria de segurança (2026-12-16): "Bloquear" da bandeja
  agora bloqueia a UI de verdade (evento + limpeza de estado); `entry_detail`
  não expõe mais senha nem segredo TOTP (só sob demanda via
  `entry_password`/`entry_otp`); restore valida o backup em memória antes de
  gravar; troca de credenciais respeita o fingerprint/`EXTERNAL_CHANGE` e o
  backup pré-save e invalida o PIN rápido antigo; PIN rápido exige ≥8
  caracteres não numéricos e zera a chave derivada; auto-lock padrão de 5 min
  em instalações novas; arquivo-chave em `Zeroizing` com teto de 16 MiB;
  limites de anexo (256 MiB), importação (64 MiB) e profundidade/nós do XML;
  busca não casa mais por substring no campo senha; permissão
  `clipboard-manager:allow-read-text` removida do webview.
- Dependências: `quick-xml` atualizada para ≥0.41 (corrige RUSTSEC-2026-0195
  e afins); CI roda `cargo-deny` (schema atual, advisory de `chrono`
  `unmaintained` ignorado com motivo) e `cargo audit`; `scripts/release.sh`
  ganhou `sign` (minisign) para assinar releases quando a chave estiver
  configurada.

## [Não lançado]

## [0.1.0] — base atual

- Cofres KDBX reais (leitura 3.x/4.x do KeePassXC, escrita 4.x),
  Argon2d/Argon2id/AES-KDF, AES-256/ChaCha20/Twofish, senha mestra e/ou
  arquivo-chave.
- Entradas/grupos hierárquicos, tags, favoritos, lixeira, anexos, histórico
  com restauração, campos personalizados e protegidos, carteiras crypto.
- Gerador CSPRNG, pronunciável e passphrases (EFF), TOTP com QR local.
- Dashboard/relatórios de saúde, backup/restore, import/export KDBX/CSV/XML,
  bloqueio automático e gravação atômica. Distribuição Linux via AppImage.
