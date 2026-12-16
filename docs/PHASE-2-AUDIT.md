# KeyPassXD — Fase 2: Auditoria de Arquitetura (PHASE-2-AUDIT.md)

Este documento registra a auditoria obrigatória da Etapa 1 da Fase 2 antes de
qualquer código ser escrito. Ele descreve a arquitetura atual, componentes a
reutilizar, arquivos a modificar, novos módulos, dependências, limitações e
riscos para o sistema de Auto-Type.

> Status: auditoria completa (pré-implementação da Fase 2).

---

## 1. Arquitetura atual (resumo da Fase 1)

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
                                          <-->  OS keyring (keyring crate)
```

Nenhum segredo cru trafega para resumos de lista. Segredos são buscados sob
demanda apenas quando o usuário solicita.

---

## 2. Sistema de atalhos existente

Não há sistema de atalhos globais (hotkeys) registrado no backend. O frontend
usa apenas eventos de teclado locais da janela da aplicação. Não existe:
- Registro de atalhos globais do sistema.
- Ouvinte de teclado fora da janela do app.
- Captura de teclas em segundo plano.

A bandeja (tray) existe e dispara ações de menu (mostrar, bloquear, sair).

---

## 3. Mecanismo de simulação de teclado

Não existe qualquer mecanismo de simulação de entrada de teclado no projeto.
Não há crates de acessibilidade, XTest, UI Automation, CGEvent ou similares.
Toda entrada de teclado é capturada apenas dentro da janela da própria
aplicação.

---

## 4. Recuperação de entradas KDBX

Arquivos: `src-tauri/src/entries.rs`, `src-tauri/src/vault.rs`,
`src-tauri/src/dto.rs`.

- `entries_tree` → árvore de grupos e resumos de entradas (`EntrySummary`).
- `entry_detail` → detalhe de uma entrada (`EntryDetail`), sem senhas.
- `entry_password` → senha de uma entrada sob demanda.
- `entry_otp` → código TOTP de uma entrada sob demanda.
- Campos padrão: Título, Usuário, URL, Notas (não protegidos); Senha, OTP e
  campos custom (protegidos).
- Campos custom SSH (Fase 1) armazenados em custom data e campos protegidos
  reservados.

---

## 5. Campos de usuário, senha, URL e TOTP

- Usuário: `fields::USERNAME` (não protegido).
- Senha: `fields::PASSWORD` (protegido, buscado via `entry_password`).
- URL: `fields::URL` (não protegido).
- TOTP: `fields::OTP` (protegido, buscado via `entry_otp`).
- Título: `fields::TITLE` (não protegido).

---

## 6. Sistema de permissões

Não existe sistema de permissões por aplicação ou recurso. O único controle
relacionado é o quick unlock (PIN) e a senha mestra para desbloquear o cofre.
A Fase 1 introduziu políticas de autorização para SSH, Secret Service e
hardware keys (módulos atrás da feature `phase-1`).

---

## 7. Detecção de bloqueio, desbloqueio e fechamento do cofre

Arquivos: `src-tauri/src/lib.rs`, `src-tauri/src/vault.rs`, `src/js/main.js`.

Comandos: `vault_lock`, `vault_unlock`, `vault_close`.
Eventos globais: `kpx:unlocked`, `kpx:locked`, `kpx:closed`, `kpx:vault-changed`.
O estado da sessão (`session.db`) indica se o cofre está bloqueado.

---

## 8. Suporte atual a Linux, Windows e macOS

- Build multiplataforma via Tauri 2.
- Empacotamento focado em AppImage (Linux) no `tauri.conf.json`.
- Detecção de socket SSH por `SSH_AUTH_SOCK` (Fase 1, Unix).
- Core dumps desabilitados via `prctl` apenas no Linux.
- Nenhum código específico de detecção de janela ativa ou simulação de teclado.

---

## 9. Suporte a X11 e Wayland

Não existe. Não há código de detecção de janela ativa nem de ambiente gráfico.
Não há detecção de X11 vs Wayland.

---

## 10. Persistência de configurações

Arquivo: `src-tauri/src/state.rs`.

- Struct `Settings` serializada em `<app_config_dir>/settings.json` (escrita
  atômica via tmp + rename).
- Comandos: `settings_get`, `settings_update`.
- Campos não sensíveis (aparência, auto-lock, backup, tema, integrações Fase 1).

---

## 11. Componentes que serão reutilizados (Fase 2)

| Componente | Uso na Fase 2 |
|------------|---------------|
| `Settings` / `settings_get` / `settings_update` | Persistir configurações do Auto-Type. |
| `entry_password`, `entry_otp` | Buscar senha e TOTP sob demanda. |
| `entries_tree`, `entry_detail` | Listar entradas para correspondência. |
| Eventos `kpx:locked` / `kpx:unlocked` / `kpx:closed` | Pausar/cancelar Auto-Type ao bloquear/fechar. |
| `EntrySummary` / `EntryDetail` (sem segredos) | Exibir candidatos no seletor. |
| Tauri command pattern | Novos comandos `auto_type_*`. |
| Módulos de segurança da Fase 1 (`integrations/security`) | Limpeza de buffers, decisões de autorização. |

---

## 12. Arquivos que precisam ser modificados

| Arquivo | Alteração |
|---------|-----------|
| `src-tauri/Cargo.toml` | Adicionar crates de janela/teclado/hotkey por plataforma. |
| `src-tauri/src/lib.rs` | Registrar módulo `auto_type` e novos comandos Tauri. |
| `src-tauri/src/state.rs` | Adicionar campos de Auto-Type a `Settings`. |
| `src/js/settings.js` | Adicionar seção `Settings → Integrations → Auto-Type`. |
| `src/js/api.js` | Nenhuma alteração obrigatória (mesmo `invoke`). |

---

## 13. Novos módulos necessários

```
src-tauri/src/auto_type/
├── mod.rs
├── engine.rs        (orquestração do fluxo Auto-Type)
├── keyboard.rs      (abstração de simulação de teclado)
├── window.rs        (abstração de detecção de janela ativa)
├── detection.rs     (detecção de ambiente gráfico: X11/Wayland/Win/macOS)
├── matching.rs      (correspondência de credenciais)
├── sequence.rs      (parser de sequências {USERNAME}{TAB}...)
├── execution.rs     (execução segura da sequência)
├── authorization.rs (políticas por aplicação)
├── history.rs       (auditoria opcional)
├── errors.rs
└── platforms/
    ├── mod.rs
    ├── linux/
    │   ├── mod.rs
    │   ├── x11.rs
    │   └── wayland.rs
    ├── windows.rs
    └── macos.rs
```

---

## 14. Dependências que precisam ser adicionadas

| Crate | Finalidade | Plataformas | Licença |
|-------|-----------|-------------|---------|
| `tauri-plugin-global-shortcut` | Atalhos globais (Tauri) | Linux/Win/macOS | MIT/Apache |
| `x11rb` | Detecção de janela ativa X11 | Linux | MIT |
| `xtest` | Simulação de teclado X11 | Linux | MIT |
| `libc` | Chaves X11/Wayland | Linux | MIT/Apache |
| `windows-sys` / `winapi` | Janela ativa e teclado Windows | Windows | MIT/Apache |
| `cocoa` / `core-graphics` | Janela ativa e teclado macOS | macOS | MIT |

> Antes de adicionar cada crate: verificar se já existe equivalente no
> `Cargo.lock`, avaliar manutenção, compatibilidade multiplataforma, licença
> e vulnerabilidades (ver `deny.toml` / `scripts/offline-audit.sh`).

---

## 15. Limitações encontradas

1. **Wayland:** A maioria dos compositores Wayland não permite que uma
   aplicação identifique janelas de terceiros nem simule teclado globalmente
   por razões de segurança. O Auto-Type em Wayland dependerá de XDG Desktop
   Portal ou será limitado a modo manual/seleção de credenciais.
2. **Simulação de teclado:** Não existe crate madura e multiplataforma que
   cubra X11 + Wayland + Windows + macOS sem adaptadores específicos por SO.
3. **Privilégios:** Aplicações executadas com privilégios elevados (admin/root)
   não podem ser automatizadas por uma aplicação de menor privilégio.
4. **macOS:** Requer permissão de Acessabilidade para simulação de teclado e
   detecção de janela ativa.
5. **Janela flutuante:** O seletor de credenciais é uma janela do próprio
   KeyPassXD; não é uma sobreposição desenhada sobre outra aplicação.

---

## 16. Possíveis conflitos com funcionalidades existentes

- Eventos `kpx:locked` já existem; o módulo Auto-Type deve escutá-los (via
  comandos Tauri) para cancelar operações em andamento.
- Atalhos globais podem conflitar com atalhos do sistema ou de outras apps;
  detecção de conflito e aviso ao usuário são necessários.
- Nenhuma porta de rede ou endpoint HTTP local será criado (proibido pela
  seção de segurança da Fase 1).
- O TOTP já existe (`totp_cmd.rs`); reutilizar `entry_otp` para obter o
  código no momento da execução.

---

## 17. Resumo do plano de implementação (ordem especificada)

1. Auditoria e documentação (este documento).
2. Adaptadores de identificação de janelas.
3. Abstração de entrada de teclado.
4. Parser de sequências.
5. Correspondência de credenciais.
6. Seletor de credenciais.
7. Atalhos globais.
8. TOTP.
9. Permissões e segurança.
10. Testes e documentação.

Priorizar Linux X11 como primeira implementação funcional, mas manter a
arquitetura preparada para Windows, macOS e Wayland.

---

## 18. Critérios de conclusão da Fase 2

1. Auto-Type funcionar em aplicativos desktop.
2. Identificação da janela funcionar nos ambientes suportados.
3. Sistema de sequências implementado.
4. Atalhos globais funcionarem.
5. Correspondência de credenciais funcionar.
6. Modo manual funcionar.
7. Modo assistido funcionar.
8. Modo automático funcionar quando explicitamente habilitado.
9. Preenchimento de TOTP funcionar.
10. Seletor flutuante funcionar.
11. Permissões por aplicativo funcionarem.
12. Cancelamento de emergência funcionar.
13. Sistema respeitar bloqueio do cofre.
14. Testes passando.
15. Documentação completa.
16. Nenhuma funcionalidade anterior quebrada.

---

## 19. Riscos

- Dependências de simulação de teclado podem não compilar em todas as plataformas
  (feature flags isolarão cada plataforma).
- Wayland pode limitar significativamente o escopo funcional.
- Simulação de teclado em aplicações elevadas pode falhar por design do SO.
- Necessidade de permissão de acessibilidade no macOS pode impedir o uso sem
  configuração manual do usuário.
