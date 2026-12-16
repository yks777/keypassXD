# Política de segurança — KeyPassXD

## Modelo de ameaças (resumo)

O KeyPassXD é um gerenciador de senhas **100% local e offline**: sem contas,
sem servidor, sem telemetria, sem dependência de rede em tempo de execução
(verificado por `scripts/offline-audit.sh` e pelo CI).

Protegemos contra:

- **Roubo do arquivo `.kdbx`** — o conteúdo só é legível com a senha mestra
  e/ou arquivo-chave, via KDF forte (Argon2d/Argon2id/AES-KDF) e cifras
  revisadas (AES-256, ChaCha20, Twofish), através da crate `keepass`.
- **Leitura indesejada em memória** — a senha mestra e o arquivo-chave ficam
  em `Zeroizing`, nunca trafegam para o frontend (senha/TOTP só sob demanda)
  nem são persistidos; bloquear o cofre descarta o banco e limpa o estado da
  UI, e core dumps são desligados no Linux. Limitação conhecida: os
  `String`/`Vec` internos da crate `keepass` não são zerados ao liberar a
  memória — quem já tem leitura da RAM da sessão do usuário (malware local)
  está fora do modelo de ameaças.
- **Sobrescrita/corrupção** — gravação atômica (temporário + fsync + rename),
  cópia `.bak` opcional e recusa de salvamento quando o arquivo mudou em
  disco desde a abertura (`EXTERNAL_CHANGE`, ver roadmap 0.2).
- **Vazamento pela área de transferência** — limpeza automática configurável;
  a comparação do conteúdo atual é feita por hash SHA-256, sem reter o
  texto claro em thread.

Não protegemos contra: sistema operacional comprometido (keylogger, malware
com acesso à sessão do usuário), leitura da tela por terceiro presente,
engenharia social, nem o usuário exportar CSV/XML em texto puro (o app exige
confirmação explícita e recomenda apagar o arquivo).

## Extensão de navegador (Chromium, somente leitura)

A extensão em `extension/` lê **somente** a pasta de cofres que o próprio
usuário escolhe e descriptografa o `.kdbx` **dentro do navegador**
(JS/WASM: `kdbxweb` + `argon2-browser`, sem código remoto e sem rede):

- Sem `host_permissions`: ela não enxerga nem toca páginas; não há autofill.
- A senha mestra, o arquivo-chave e o banco descriptografado vivem **só na
  memória** do background (service worker). Nada disso é persistido;
  `storage.local` guarda apenas não-segredos (nome do último cofre, timeout
  de bloqueio) e o handle da pasta fica no IndexedDB do Chromium.
- A sessão bloqueia por inatividade (1/5/15 min) ou ao fechar o worker.
  Se o navegador encerra o worker, a sessão se perde (falha segura).
- Listas/buscas são projeções públicas (sem senha, sem segredo OTP);
  senha e TOTP são calculados sob demanda no background e só o código
  exibível trafega para a UI. Campos crypto secretos (frase de recuperação
  e passphrase BIP39) **nunca** são lidos pela extensão.
- CSP restrita com `'wasm-unsafe-eval'` apenas para o WASM do Argon2.
  Cofres com cifra **Twofish** não são abertos pela extensão (erro
  explícito); os demais formatos são validados contra os fixtures do app.

A senha mestra é digitada na página da extensão: quem controla o perfil do
navegador (ou outras extensões maliciosas já instaladas) já está dentro do
modelo de confiança do SO comprometido, fora do escopo acima.

## Verificar um download

1. Confira o SHA-256 contra o `SHA256SUMS` publicado junto da release:
   `sha256sum -c SHA256SUMS`.
2. Releases assinadas incluem `KeyPassXD.AppImage.minisig`; verifique com a
   chave pública do mantenedor publicada em canal confiável (site/repo):
   `minisign -Vm KeyPassXD.AppImage -P <chave-publica>`.
   O checksum sozinho só prova integridade se o `SHA256SUMS` veio de um
   canal íntegro — a assinatura é a garantia contra adulteração do artefato.

Manutenção da chave: gerar offline uma vez (`minisign -G`), guardar a chave
secreta fora do repositório (o CI a recebe pelo secret
`MINISIGN_SECRET_KEY`, sem senha) e publicar apenas a chave pública com a
release.

## Reportar uma vulnerabilidade

Envie e-mail para a equipe no endereço indicado no repositório, com:

1. Descrição do problema e impacto estimado;
2. Passos para reproduzir (versão, SO, arquivo de teste **sem** dados reais);
3. Se aplicável, um `.kdbx` sintético com senha conhecida que demonstre o caso.

Por favor, **não** abra issue pública antes da correção e não inclua senhas
reais em nenhum artefato.respondemos em até 7 dias; correções de severidade
alta têm prioridade para a próxima release (com entrada no `CHANGELOG.md`).

## Escopo

- Em escopo: `src-tauri/src/**`, `src/**`, scripts de build/release e o
  parser KDBX via `keepass-rs` (bugs na dependência devem ser reportados
  também ao projeto upstream).
- Fora de escopo: ataques que exigem controle do SO/dispositivo já
  desbloqueado, força bruta contra senha mestra fraca, e comportamento de
  sistemas operacionais (Wayland/X11) fora do controle do app.
