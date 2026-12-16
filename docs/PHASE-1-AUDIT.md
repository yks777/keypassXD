# KeyPassXD — Fase 1: Auditoria de Arquitetura (PHASE-1-AUDIT.md)

Este documento registra a auditoria obrigatória da Etapa 1 antes de qualquer
código da Fase 1 ser escrito. Ele descreve a arquitetura atual, componentes a
reutilizar, arquivos a modificar, novos módulos, dependências, limitações e
conflitos potenciais.

> Status: auditoria completa (pré-implementação).

---

## 1. Arquitetura atual

KeyPassXD é um gerenciador de senhas **local e offline**, construído em:

- **Backend:** Rust + Tauri 2 (cdylib/rlib/staticlib).
- **Frontend:** Vanilla JS (ES modules), HTML único (`src/index.html`), CSS
  com design tokens, estética terminal/preto-e-branco, ícones Lucide inline.
- **Banco de dados principal:** KDBX (KeePassXC), leitura KDBX3/KDBX4, escrita
  KDBX4 via crate `keepass` (v0.18).
- **Empacotamento:** AppImage (Linux), janela única, ícone de bandeja (tray),
  instância única.

### Fluxo de dados alto nível

```
Frontend (JS)  <-->  Tauri IPC (invoke)  <-->  Rust comandos  <-->  keepass crate (KDBX)
                                          <-->  OS keyring (keyring crate, Secret Service)
                                          <-->  Argon2id / XChaCha20-Poly1305 (quick unlock)
```

Nenhum segredo cru (senha, arquivo-chave, senhas de entradas, OTP, frases
cripto) trafega para resumos de lista (`EntrySummary` / `EntryDetail`). Segredos
são buscados sob demanda (`entry_password`, `entry_otp`, `entry_crypto_secret`)
apenas quando o usuário solicita.

---

## 2. Como o KDBX é aberto, desbloqueado, salvo e bloqueado

Arquivo: `src-tauri/src/vault.rs`

| Operação | Comando | Descrição |
|----------|---------|-----------|
| Criar | `vault_create` | Gera `DatabaseConfig` (KDF Argon2id, cifra externa AES256/ChaCha20/Twofish, compressão GZip), cria `Database` vazio e grava atômico (`atomic_write`). |
| Abrir | `vault_open` | Lê keyfile se fornecido, monta `KeyMaterial` (senha + keyfile), `Database::open()` via `keepass`. |
| Desbloquear | `vault_unlock` | Verifica senha contra `session.key` (comparação aproximada de tempo constante), reabre o `Database` com o `KeyMaterial` armazenado. |
| Salvar | `save_session` | Verifica impressão digital do arquivo (detecção de alteração externa), opcional `.bak`, serializa `db` com `session.key`, grava atômico (tmp + fsync + rename). |
| Bloquear | `vault_lock` | `session.db = None` (descarta `Database` descriptografado), mantém `KeyMaterial` para reabrir. |
| Fechar | `vault_close` | Descarta sessão inteira (`session = None`), incluindo `KeyMaterial`. |

`KeyMaterial` (`state.rs`): `password: Zeroizing<String>` + `keyfile:
Option<Zeroizing<Vec<u8>>>`. Nunca enviado ao frontend.

---

## 3. Derivação de chaves criptográficas

- **KDBX master key:** delegada ao `keepass` crate (`DatabaseConfig.kdf_config`):
  - `KdfConfig::Argon2id { iterations, memory, parallelism, version }`
  - `KdfConfig::Argon2 { ... }` (Argon2d)
  - `KdfConfig::Aes { rounds }`
  - Cifra externa: `OuterCipherConfig::AES256 | ChaCha20 | Twofish`.
  - Compressão: `GZip | None`.
- **Quick Unlock PIN** (`quick_unlock.rs`): Argon2id (m=19MiB, t=2, p=1) +
  XChaCha20-Poly1305. Criptografa `KeyPlain { password, keyfile_b64 }` e armazena
  blob v1 no OS keyring (`keyring` crate). 5 falhas → somente senha mestra.
- **Memória:** `Zeroizing` em senha, arquivo-chave, chaves derivadas; `prctl(
  PR_SET_DUMPABLE, 0)` no Linux; DTOs excluem segredos.

---

## 4. Sistema de configurações

Arquivo: `src-tauri/src/state.rs`

- Struct `Settings` serializada em `<app_config_dir>/settings.json` (escrita
  atômica via tmp + rename).
- Comandos: `settings_get`, `settings_update` (sanitiza antes de persistir).
- Campos não sensíveis (aparência, auto-lock, backup, tema, `quick_unlock_enabled`).
- Nenhum segredo é persistido em `settings.json`.

---

## 5. Como o frontend conversa com o backend Rust

Arquivo: `src/js/api.js` + `src-tauri/src/lib.rs`

- `invoke(cmd, args)` → `window.__TAURI__.core.invoke`.
- Erros tipados chegam como `"CODIGO: mensagem"`; o frontend extrai `err.code`
  (ex.: `EXTERNAL_CHANGE`).
- Comandos registrados em `lib.rs` via `tauri::generate_handler![...]`.
- Eventos globais: `kpx:unlocked`, `kpx:locked`, `kpx:closed`, `kpx:vault-changed`,
  `kpx:external-change`, `kpx:settings-changed`.

---

## 6. Sistema de comandos Tauri

Arquivo: `src-tauri/src/lib.rs` (linhas 144-223).

- Capability `default.json` com `core:default`.
- `tauri.conf.json`: CSP restrito, janela única `main`, bundle AppImage.
- Cada módulo expõe `#[tauri::command]` funções; todas listadas no `invoke_handler`.

---

## 7. Sistema atual de entradas, grupos e campos personalizados

Arquivos: `src-tauri/src/entries.rs`, `src-tauri/src/dto.rs`.

- **Entrada:** título, usuário, URL, notas (não protegidos); senha, OTP,
  campos custom (protegidos ou não); campos crypto reservados (frase BIP39,
  passphrase da carteira, etc.).
- **Grupo:** árvore hierárquica a partir do grupo raiz; nome, notas, ícone,
  subgrupos.
- **Custom data:** `KeyPassXD.Favorite`, `KeyPassXD.Type`, dados do usuário.
- **Tipos de entrada:** `login`, `crypto`, e (já presente em `api.js`) `ssh`
  — mas sem campos dedicados de chave privada/pública nem integração com agente.
- **DTOs:** `EntrySummary` (sem segredos), `EntryDetail` (sem senha/OTP/crypto).

---

## 8. Implementação existente de PIN rápido, arquivo-chave e senha mestra

Arquivos: `src-tauri/src/quick_unlock.rs`, `src-tauri/src/state.rs`,
`src-tauri/src/vault.rs`.

- **Senha mestra:** mecanismo primário, nunca persistida, `Zeroizing<String>`.
- **Arquivo-chave:** fator opcional, lido em `Zeroizing<Vec<u8>>` (máx. 16 MiB),
  combinado com senha via `DatabaseKey`.
- **PIN rápido:** opt-in, Argon2id + XChaCha20-Poly1305, blob v1 no keyring do
  SO, 5 tentativas máximas.

---

## 9. Mecanismos existentes de proteção de memória

| Mecanismo | Local | Propósito |
|-----------|-------|-----------|
| `Zeroizing<String>` | `state.rs` KeyMaterial.password | Auto-zero no drop |
| `Zeroizing<Vec<u8>>` | `state.rs` KeyMaterial.keyfile | Auto-zero do arquivo-chave |
| `Zeroizing<[u8;32]>` | `quick_unlock.rs` | Auto-zero da chave derivada |
| `fill(0)` explícito | `quick_unlock.rs`, `vault.rs` | Zero após uso |
| `prctl(PR_SET_DUMPABLE, 0)` | `lib.rs` (Linux) | Desabilita core dumps |
| Sem segredos em DTOs | `dto.rs` | `EntrySummary`/`EntryDetail` excluem senhas, OTP, crypto |
| Busca sob demanda | vários comandos | Segredos só saem do backend quando o usuário age |

---

## 10. Empacotamento e distribuição por SO

- `tauri.conf.json`: bundle `appimage` (Linux), categoria Utility, ícones.
- `.github/workflows/ci.yml`: CI.
- `scripts/release.sh`, `scripts/offline-audit.sh`: automação de release/auditoria.
- `deny.toml`: supply-chain (cargo-deny).

---

## 11. Componentes que serão reutilizados (Fase 1)

| Componente | Uso na Fase 1 |
|------------|---------------|
| `keyring` crate | Quick unlock já usa; estender para armazenar segredos Secret Service e blobs de PIN/chaves SSH cifradas. |
| `Argon2` / `chacha20poly1305` | Criptografar material de chave SSH e derivar fatores de hardware key. |
| `zeroize` | Limpeza de buffers sensíveis em todos os módulos novos. |
| `getrandom` | Geração de chaves SSH e nonces. |
| `keepass` (totp feature) | Entradas do tipo `ssh` armazenadas no KDBX (campos custom protegidos). |
| `EntryType` = `ssh` | Já mapeado em `api.js`; reaproveitar para entradas de chave SSH. |
| Tauri command pattern | Novos comandos `ssh_*`, `secret_service_*`, `hardware_key_*`. |
| Settings pattern | Novas seções em `settings.json` para cada integração. |
| Eventos globais (`kpx:locked` etc.) | Acionar descarregamento/bloqueio das integrações. |

---

## 12. Arquivos que precisam ser modificados

| Arquivo | Alteração |
|---------|-----------|
| `src-tauri/Cargo.toml` | Adicionar crates (zbus, ssh-agent, hidapi, etc.). |
| `src-tauri/src/lib.rs` | Registrar módulos `integrations` e novos comandos. |
| `src-tauri/src/state.rs` | Adicionar campos de integração a `Settings` (SSH, Secret Service, hardware keys). |
| `src-tauri/src/vault.rs` | (Opcional) hooks de bloqueio/desbloqueio para limpar integrações. |
| `src/js/api.js` | Nenhuma alteração obrigatória (mesmo `invoke`). |
| `src/js/settings.js` | Adicionar seção `Settings → Integrations`. |
| `src/styles.css` | Nenhuma alteração obrigatória (reutilizar classes existentes). |

---

## 13. Novos módulos necessários

Conforme sugerido na especificação, adaptado ao projeto:

```
src-tauri/src/integrations/
├── mod.rs
├── ssh/
│   ├── mod.rs        (inicialização, ciclo de vida, comandos)
│   ├── agent.rs      (protocolo do agente SSH, socket por SO)
│   ├── keys.rs       (armazenamento/importação/geração de chaves SSH no KDBX)
│   ├── import.rs     (import OpenSSH/PEM/PKCS#8)
│   ├── export.rs     (exportação de chave pública)
│   ├── authorization.rs (política de uso/confirmação)
│   └── errors.rs
├── secret_service/
│   ├── mod.rs
│   ├── service.rs    (registro D-Bus, nome do serviço)
│   ├── collection.rs (coleção mapeada ao cofre desbloqueado)
│   ├── item.rs       (itens Secret Service)
│   ├── session.rs    (sessões D-Bus)
│   ├── prompt.rs     (prompts de autorização)
│   ├── permissions.rs (permissões por aplicação)
│   └── errors.rs
└── hardware_keys/
    ├── mod.rs
    ├── device.rs     (abstração de dispositivo físico)
    ├── yubikey.rs    (Challenge-Response YubiKey)
    ├── onlykey.rs    (mecanismos oficialmente suportados OnlyKey)
    ├── challenge.rs  (challenge/resposta)
    ├── recovery.rs   (procedimento de recuperação)
    └── errors.rs
```

Possivelmente `src-tauri/src/security/secret_memory.rs` e
`src-tauri/src/security/authorization.rs` se não existirem equivalentes.

---

## 14. Dependências que precisam ser adicionadas

| Crate | Finalidade | Plataformas | Licença |
|-------|-----------|-------------|---------|
| `zbus` | D-Bus Secret Service (Linux) | Linux | LGPL/MPL |
| `zzone` (via zbus) | D-Bus conexão | Linux | — |
| `ssh2` ou `ssh-agent-rs` | Protocolo agente SSH (UNIX socket) | Linux/macOS/Windows | variada |
| `hidapi` | Acesso HID USB a YubiKey/OnlyKey | Linux/Win/macOS | varied |
| `openssl` / `rsa` / `ed25519` | Geração/parse de chaves SSH | todas | variada |

> Antes de adicionar cada crate: verificar se já existe equivalente no
> `Cargo.lock`, avaliar manutenção, compatibilidade multiplataforma, licença
> e vulnerabilidades (ver `deny.toml` / `scripts/offline-audit.sh`).

---

## 15. Limitações encontradas

1. **SSH Agent:** O protocolo de agente SSH varia por SO. Linux/macOS usam
   `SSH_AUTH_SOCK` + protocolo OpenSSH; Windows usa OpenSSH Agent
   (named pipe/socket) e Pageant (protocolo diferente). Não há crate Rust
   madura e multiplataforma que cubra todos sem adaptações específicas por SO.
   A implementação focará em Linux/macOS (UNIX socket) e Windows (OpenSSH
   Agent), com Pageant opcional.
2. **Secret Service:** Disponível apenas no Linux (D-Bus session bus).
   Windows/macOS não têm equivalente nativo; a funcionalidade será
   condicional e indicada como Linux-only na UI.
3. **YubiKey/OnlyKey:** Requerem acesso USB/HID. Em ambientes sem permissões
   de dispositivo (flatpak, sandbox, sem udev rules) o acesso falhará.
   OnlyKey tem protocolos diferentes da YubiKey; não se presume compatibilidade
   YubiKey para OnlyKey.
4. **KDBX compatibilidade:** O formato KDBX não possui campo nativo para
   Challenge-Response de hardware key. A integração de hardware key atua como
   **fator adicional na derivação/proteção da chave mestra** (não altera o
   formato KDBX), mantendo compatibilidade com KeePassXC quando aplicável.
5. **Confirmação por uso:** Agentes SSH do sistema geralmente não expõem
   confirmação individual por utilização. A política de confirmação será
   implementada no carregamento da chave, não necessariamente por uso.

---

## 16. Possíveis conflitos com funcionalidades existentes

- `keyring` já usado para quick unlock; uso adicional para Secret Service/SSH
  deve evitar colisão de nomes de serviço/conta.
- Entradas tipo `ssh` já existem em `api.js` (`ENTRY_TYPES`); novos campos
  protegidos de chave privada/pública não devem quebrar o editor genérico.
- Eventos `kpx:locked` já existem; novos módulos devem escutá-los (via
  comandos Tauri) para descarregar chaves/bloquear coleções.
- Nenhuma porta de rede ou endpoint HTTP local será criado (proibido pela
  seção 8).

---

## 17. Resumo do plano de implementação (ordem especificada)

1. Auditoria e documentação (este documento).
2. Núcleo de SSH Agent.
3. Armazenamento, importação e gerenciamento de chaves SSH.
4. Secret Service (Linux).
5. Abstração de dispositivos físicos.
6. YubiKey Challenge-Response.
7. OnlyKey (mecanismos oficialmente suportados).
8. Integração à interface (`Settings → Integrations`).
9. Testes de segurança e regressão.
10. Documentação final e validação.

---

## 18. Critérios de conclusão da Fase 1

1. SSH Agent integrado e funcional.
2. Chaves SSH importadas, geradas e armazenadas no KDBX.
3. Carregamento/descarregamento de chaves funcionando.
4. Comportamento após bloqueio/fechamento testado.
5. Secret Service via D-Bus em Linux.
6. Aplicativos compatíveis consultam credenciais autorizadas.
7. Sistema de permissões funcionando.
8. YubiKey implementada com mecanismo documentado.
9. OnlyKey implementada com mecanismo oficialmente suportado.
10. Desbloqueio por hardware key funcionando.
11. Compatibilidade KDBX validada.
12. Testes automatizados passando.
13. Funcionalidades antigas preservadas.
14. Documentação completa.
15. Nenhuma operação falsa ou simulada.
