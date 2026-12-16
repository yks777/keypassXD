# PHASE-5-AUDIT.md

# Auditoria de Fase 5 — UX, Workflow & Produtividade

Data: 2026-12-16
Projeto: KeyPassXD
Arquitetura atual: Rust + Tauri 2 + biblioteca `keepass` (KDBX3/KDBX4)

---

## 1. RESUMO EXECUTIVO

Esta auditoria documenta o estado do KeyPassXD antes da Fase 5 (UX,
Workflow & Produtividade). Lista os recursos existentes que serão
aproveitados, as lacunas a preencher e os novos módulos necessários,
seguindo a ordem de implementação do plano da Fase 5.

Nenhuma funcionalidade existente será removida. O KDBX permanece como
formato principal. A aplicação continua 100% offline, sem servidores,
sem nuvem e sem contas de usuário. Nenhuma senha será exposta na UI do
Command Palette.

---

## 2. RECURSOS JÁ EXISTENTES (aproveitar, não duplicar)

### 2.1 Pesquisa global (shell)

| Recurso | Arquivo | Status |
|---------|---------|--------|
| `global-search` input + `search-results` painel | `src/main.js:214` | Implementado |
| `search_entries` invoke (busca por título/usuário/URL/tags/grupo) | `src-tauri/src/commands.rs` | Implementado |
| Atalho `Ctrl+F` para focar pesquisa global | `src/main.js:293` | Implementado |
| Navegação `navigate("vault", entryId)` | `src/main.js:30` | Implementado |

### 2.2 Estado e sessão

| Recurso | Arquivo | Status |
|---------|---------|--------|
| `AppState` com `sessions: Mutex<HashMap<String, VaultSession>>` + `active_vault_id` | `src-tauri/src/state.rs` | Multi-cofre |
| `S` (estado global da UI) | `src/js/api.js:35` | Implementado |
| `S.lastActivity`, `resetAutoLockTimer` | `src/main.js` | Implementado |

### 2.3 Entradas, grupos e cofres

| Recurso | Arquivo | Status |
|---------|---------|--------|
| `entries_tree` | `src-tauri/src/entries.rs:409` | Implementado |
| `entry_detail` / `entry_password` | `src-tauri/src/entries.rs:417` | Implementado |
| `entry_create` / `entry_update` / `entry_delete` | `src-tauri/src/entries.rs:447` | Implementado |
| `entry_set_favorite` | `src-tauri/src/entries.rs` | Implementado |
| `group_duplicate` | `src-tauri/src/vault.rs` | Implementado |
| `vault_lock` / `vault_unlock` / `vault_save` | `src-tauri/src/vault.rs` | Implementado |

### 2.4 Atalhos de teclado (shell)

| Atalho | Ação | Arquivo |
|--------|------|---------|
| `Ctrl+F` | Focar pesquisa global | `src/main.js:293` |
| `Ctrl+O` | Abrir cofre | `src/main.js:299` |
| `Ctrl+N` | Nova entrada | `src/main.js:306` |
| `Ctrl+Shift+N` | Novo grupo | `src/main.js:310` |
| `Ctrl+G` | Gerador de senha | `src/main.js:314` |
| `Ctrl+E` | Backup | `src/main.js:319` |
| `Ctrl+S` | Salvar cofre | `src/main.js:322` |
| `Ctrl+B` | Bloquear cofre | `src/main.js:325` |
| `Escape` | Fechar modal / detalhe | `src/main.js:283`, `src/js/vault.js:355` |

---

## 3. LACUNAS A PREENCHER

| Item | Descrição | Prioridade |
|------|-----------|------------|
| Command Palette (Ctrl+K) | Overlay com busca instantânea, agrupamento de comandos, navegação por teclado, histórico de uso, sem senhas | Alta |
| Atalho `Ctrl+K` para abrir/fechar a paleta | Registrado em `bindShortcuts` | Alta |
| Ações rápidas da paleta | Abrir cofre, bloquear, salvar, gerador, backup, configurações, nova entrada, novo grupo, bloquear todos, copiar senha de entrada recente | Alta |
| Histórico de comandos usados | Persistido em memória (sessão), ordenado por frequência/recência | Média |
| Integração com pesquisa global existente | Reutilizar `search_entries` e `search-results` renderização | Média |

---

## 4. NOVOS MÓDULOS / ARQUIVOS

| Arquivo | Responsabilidade |
|---------|------------------|
| `src/js/command-palette.js` | Overlay da paleta, estado (query, resultados, índice selecionado, histórico), renderização, teclado |
| `src/js/api.js` (adição) | Helpers `cpCommands()` (lista de comandos da paleta), `cpRun(command)` (executa ação) |
| `src/main.js` (edição) | Registro de `Ctrl+K`, montagem/desmontagem do overlay, integração com `navigate` e atalhos existentes |

---

## 5. ORDEM DE IMPLEMENTAÇÃO

1. Criar `docs/PHASE-5-AUDIT.md` (este documento) — **feito**
2. Implementar Command Palette (Ctrl+K, busca instantânea, agrupamento, teclado, histórico, sem senhas)
3. Registrar `Ctrl+K` em `bindShortcuts` e montar overlay no shell
4. Integrar ações rápidas da paleta (navegação, cofre, gerador, backup, etc.)
5. Verificar `cargo check` e execução da UI

---

## 6. RESTRITÇÕES DE SEGURANÇA (Phase 4)

- Nenhuma senha, frase de recuperação ou passphrase exposta no Command Palette.
- Ações que revelam senhas (ex.: copiar senha de entrada) exigem que o cofre esteja desbloqueado e usam o fluxo existente `copy_secret` + registro de clipboard.
- Histórico de comandos armazena apenas identificadores de ação, nunca segredos.
- Paleta respeita `hasOpenModal()` e fecha modais abertos ao abrir.
