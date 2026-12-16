# PHASE-3-AUDIT.md

## Auditoria de Fase 3 — Gerenciamento Avançado de Cofres

Data: 2026-12-16
Projeto: KeyPassXD
Arquitetura atual: Rust + Tauri 2 + biblioteca `keepass` (KDBX3/KDBX4)

---

## 1. RESUMO EXECUTIVO

Esta auditoria documenta o estado atual do KeyPassXD antes da Fase 3
(Advanced Vault Management). Lista os recursos existentes que serão
aproveitados, as lacunas a preencher e os novos módulos necessários,
seguindo a ordem de implementação do plano da Fase 3.

Nenhuma funcionalidade existente será removida. O KDBX permanece como
formato principal. A aplicação continua 100% offline, sem servidores,
sem nuvem e sem contas de usuário.

---

## 2. RECURSOS JÁ EXISTENTES (aproveitar, não duplicar)

### 2.1 Cofre único (estado atual)

| Recurso | Arquivo | Status |
|---------|---------|--------|
| `vault_create` | `src-tauri/src/vault.rs:418` | Implementado |
| `vault_open` | `src-tauri/src/vault.rs:490` | Implementado |
| `vault_lock` / `vault_unlock` | `src-tauri/src/vault.rs:627` | Implementado |
| `vault_close` | `src-tauri/src/vault.rs:663` | Implementado |
| `vault_save` | `src-tauri/src/vault.rs:673` | Implementado |
| `vault_reload` | `src-tauri/src/vault.rs:825` | Implementado |
| `vault_info` / `vault_stats` | `src-tauri/src/vault.rs:691` | Implementado |
| `vault_change_credentials` | `src-tauri/src/vault.rs:741` | Implementado |
| `vault_probe_file` | `src-tauri/src/vault.rs:997` | Implementado |
| `vault_list` / `vaults_ensure_dir` | `src-tauri/src/vault.rs:548` | Implementado |
| Gravação atômica (`atomic_write`) | `src-tauri/src/vault.rs:85` | Implementado |
| Detecção de alteração externa (`EXTERNAL_CHANGE`) | `src-tauri/src/vault.rs:119` | Implementado |

### 2.2 Estado e sessão

| Recurso | Arquivo | Status |
|---------|---------|--------|
| `AppState` com `session: Mutex<Option<Session>>` | `src-tauri/src/state.rs:89` | Único cofre apenas |
| `Session` (path, key, db, dirty, fingerprint) | `src-tauri/src/state.rs:56` | Único cofre apenas |
| `KeyMaterial` (senha + keyfile em Zeroizing) | `src-tauri/src/state.rs:19` | Implementado |
| Configurações persistentes (`Settings`) | `src-tauri/src/state.rs:127` | Implementado |

### 2.3 Entradas e grupos

| Recurso | Arquivo | Status |
|---------|---------|--------|
| `entries_tree` | `src-tauri/src/entries.rs:409` | Implementado |
| `entry_detail` / `entry_password` | `src-tauri/src/entries.rs:417` | Implementado |
| `entry_create` / `entry_update` / `entry_delete` | `src-tauri/src/entries.rs:447` | Implementado |
| `entry_duplicate` / `entry_move` | `src-tauri/src/entries.rs` | Implementado |
| `entry_set_favorite` | `src-tauri/src/entries.rs` | Implementado |
| Histórico básico (entry_history, restore, delete) | `src-tauri/src/entries.rs` | Implementado |
| Anexos (add, remove, save_to, content) | `src-tauri/src/entries.rs` | Implementado |
| Grupos (create, update, delete, move, duplicate) | `src-tauri/src/entries.rs` | Implementado |
| Pesquisa (`search_entries`) | `src-tauri/src/entries.rs` | Implementado |
| `DeepEntry` snapshot + `insert_deep_entry` | `src-tauri/src/entries.rs:37` | Implementado |
| `find_or_create_group_path` | `src-tauri/src/entries.rs:378` | Implementado |

### 2.4 Backup, importação e exportação (básicos)

| Recurso | Arquivo | Status |
|---------|---------|--------|
| `backup_create` / `backup_history_list` | `src-tauri/src/backup.rs:122` | Implementado |
| `restore_backup` (com validação em memória) | `src-tauri/src/backup.rs:151` | Implementado |
| `export_csv` / `export_xml` / `export_kdbx` | `src-tauri/src/backup.rs:227` | Implementado |
| `import_csv` / `import_xml` / `import_kdbx` | `src-tauri/src/backup.rs:422` | Implementado |
| `ImportResult` (entries, groups, skipped) | `src-tauri/src/backup.rs:356` | Implementado |

### 2.5 DTOs

| Struct | Arquivo | Uso |
|--------|---------|-----|
| `EntrySummary` | `src-tauri/src/dto.rs:128` | Listagem (sem segredos) |
| `EntryDetail` | `src-tauri/src/dto.rs:210` | Detalhe da entrada |
| `GroupNode` | `src-tauri/src/dto.rs:309` | Árvore de grupos |
| `FieldDto` / `AttachmentDto` / `TimesDto` | `src-tauri/src/dto.rs` | Campos, anexos, datas |
| `VaultInfo` | `src-tauri/src/dto.rs:429` | Info do cofre aberto |
| `Stats` / `ActivityItem` | `src-tauri/src/dto.rs:448` | Estatísticas |
| `EntryInput` / `CryptoInput` / `FieldInput` | `src-tauri/src/dto.rs:342` | Entrada do frontend |

### 2.6 Outras funcionalidades existentes

- Gerador de senhas (`generator.rs`)
- TOTP (`totp_cmd.rs`)
- Carteira crypto (`crypto.rs`)
- PIN rápido / quick unlock (`quick_unlock.rs`)
- Relatórios (`reports.rs`)
- Fase 1: SSH Agent, Secret Service, Hardware Keys (`integrations/`)
- Fase 2: Auto-Type (`auto_type/`)
- Frontend: `src/js/{api,ui,settings,vault,dashboard,backup,reports,generator,totp,misc,welcome,icons}.js`

---

## 3. LACUNAS — O QUE PRECISA SER CRIADO / APRIMORADO

### 3.1 Múltiplos cofres (Módulo 1)

**Ausente completamente.** `AppState.session` armazena apenas `Option<Session>`
único. Não é possível abrir mais de um cofre simultaneamente.

Necessário:
- `AppState` com `HashMap<String, VaultSession>` (múltiplas sessões independentes)
- ID único por cofre, caminho, estado de bloqueio, dirty, fingerprint
- `active_vault_id` para rastrear qual cofre está ativo na UI
- Comandos: abrir cofre adicional, listar cofres abertos, alternar ativo,
  fechar individual, bloquear individual/todos, desbloquear individual
- Detecção de arquivo já aberto (mesmo caminho)
- Isolamento: senhas, keyfiles, sessões nunca compartilhados entre cofres

### 3.2 Importação avançada (Módulo 2)

**Parcial.** Existem apenas `import_csv` e `import_xml` genéricos.

Necessário (novo diretório `src-tauri/src/import_export/`):
- Importador Bitwarden JSON
- Importador 1Password CSV
- Importador Proton Pass CSV/JSON
- Importador KeePass XML (KeePass 1.x/2.x)
- Importador JSON genérico
- Sistema de mapeamento de campos
- Detecção de duplicados (título + usuário + URL, não só título)
- Pré-visualização antes de importar
- Opções: ignorar / novo / atualizar / manter ambas / comparar manual
- Assistente em 6 etapas

### 3.3 Exportação avançada (Módulo 3)

**Parcial.** Existem CSV, XML, KDBX (tudo ou nada).

Necessário:
- Exportação HTML para impressão
- Exportação seletiva (grupos, entradas, favoritos)
- Aviso de segurança explícito antes de exportar
- Seleção de diretório e nome de arquivo

### 3.4 Sincronização KDBX (Módulo 4)

**Ausente.**

Necessário:
- Detecção de alterações externas (já existe parcialmente via fingerprint)
- Comparação semântica (não só hash) de dois KDBX
- Identificação de entradas novas/modificadas/removidas
- Detecção de conflitos
- Backup antes de sincronizar
- Mesclagem com resolução manual

### 3.5 Comparação e merge de cofres (Módulo 5)

**Ausente.**

Necessário:
- Comparar dois arquivos KDBX lado a lado
- Visualização de diferenças (adicionado/removido/modificado)
- Resolução de conflitos (manter A / manter B / ambas / mesclar campos)
- Salvar resultado em novo arquivo após confirmação

### 3.6 Histórico avançado (Módulo 6)

**Básico existe.** `entry_history`, `entry_restore_history`, `entry_delete_history`.

Necessário:
- Comparação de duas versões (campo a campo)
- Restauração de campo individual (não só entrada inteira)
- Limites configuráveis (máx versões, idade, tamanho)
- Exclusão manual de versões antigas
- Não mostrar senhas em texto puro por padrão

### 3.7 Referências entre campos (Módulo 7)

**Ausente.**

Necessário:
- Sintaxe compatível com KeePassXC (`{REF:uuid#field}`)
- Resolução de referências (entrada + campo de origem)
- Detecção de referências quebradas e circulares
- Prevenção de recursão infinita
- Ação "Insert Reference" na UI

### 3.8 Gerenciamento avançado de entradas (Módulo 8)

**Parcial.** Ícones, campos personalizados, anexos, tags, favoritos existem.

Necessário:
- Modelos de entrada (Login, Cartão, Identidade, Servidor, Wi-Fi, etc.)
- Campos protegidos / ocultos
- Ordenação personalizada
- Biblioteca local de ícones (sem download automático)

### 3.9 Backup e restauração avançados (Módulo 9)

**Parcial.** Backup manual e automático existem.

Necessário:
- Backup antes de operações destrutivas (merge, sync, import massiva)
- Histórico de backups com verificação de integridade
- Teste de abertura do backup (validar que pode ser aberto)
- Política de retenção (limite de armazenamento)
- Restauração seletiva

### 3.10 Interface (Módulo 11)

**Parcial.** Settings já tem seção de Integrações (Fase 1).

Necessário:
- Barra de abas para múltiplos cofres
- Menu Database reorganizado (New, Open, Recent, Save, Save As, Close,
  Compare, Merge, Synchronize, Import, Export, Backup & Restore)
- Configurações: Database Management, Import & Export, Synchronization,
  History, References, Backup & Recovery
- Identidade visual preservada (P&B, minimalista, terminal, Lucide)

---

## 4. NOVOS MÓDULOS NECESSÁRIO

```
src-tauri/src/
├── multi_vault.rs          (Módulo 1 — gerenciador de múltiplas sessões)
├── import_export/
│   ├── mod.rs
│   ├── importer.rs         (Módulo 2 — trait Importador + registro)
│   ├── exporter.rs         (Módulo 3 — trait Exportador + registro)
│   ├── formats/
│   │   ├── bitwarden.rs    (Módulo 2 — Bitwarden JSON)
│   │   ├── onepassword.rs  (Módulo 2 — 1Password CSV)
│   │   ├── proton_pass.rs  (Módulo 2 — Proton Pass CSV/JSON)
│   │   ├── keepass_xml.rs  (Módulo 2 — KeePass XML)
│   │   ├── generic_csv.rs  (Módulo 2 — CSV genérico, já existe em backup.rs)
│   │   └── generic_json.rs (Módulo 2 — JSON genérico)
│   ├── mapping.rs          (Módulo 2 — mapeamento de campos)
│   ├── preview.rs          (Módulo 2 — pré-visualização)
│   ├── validation.rs       (Módulo 2 — validação de dados importados)
│   ├── duplicates.rs       (Módulo 2 — detecção de duplicados)
│   └── errors.rs           (Módulo 2/3 — erros de importação/exportação)
├── sync/
│   ├── mod.rs              (Módulo 4 — sincronização KDBX)
│   ├── compare.rs          (Módulo 4/5 — comparação semântica)
│   └── merge.rs            (Módulo 5 — mesclagem de cofres)
├── history_advanced.rs     (Módulo 6 — histórico avançado)
├── references.rs           (Módulo 7 — referências entre campos)
├── templates.rs            (Módulo 8 — modelos de entrada)
└── backup_advanced.rs      (Módulo 9 — backup avançado)
```

---

## 5. MUDANÇAS NO `AppState` (crítico para Módulo 1)

Atual:
```rust
pub struct AppState {
    pub session: Mutex<Option<Session>>,
}
```

Novo:
```rust
pub struct VaultSession {
    pub id: String,
    pub path: PathBuf,
    pub key: KeyMaterial,
    pub db: Option<Database>,
    pub dirty: bool,
    pub last_saved: Option<String>,
    pub file_fingerprint: Option<String>,
    pub quick_failures: u32,
}

pub struct AppState {
    pub sessions: Mutex<HashMap<String, VaultSession>>,
    pub active_vault_id: Mutex<Option<String>>,
}
```

Compatibilidade: comandos existentes que usam `with_session` continuarão
funcionando sobre o cofre ativo (`active_vault_id`). Novos comandos
multi-vault recebem um parâmetro `vault_id`.

---

## 6. SEGURANÇA (regras obrigatórias da Fase 3)

- Senha mestra e keyfile nunca em disco, apenas `Zeroizing` em memória
- Bloqueio de um cofre limpa apenas esse cofre; outros permanecem abertos
- Descarregar chaves SSH associadas ao cofre bloqueado (Fase 1)
- Bloquear coleções Secret Service associadas (Fase 1)
- Cancelar operações de Auto-Type do cofre bloqueado (Fase 2)
- Gravação atômica (`atomic_write`) preservada
- Backup antes de operações destrutivas
- Nenhum segredo em logs
- Sem cache persistente de valores resolvidos de referências
- Importação: não executar conteúdo, prevenir path traversal, validar anexos

---

## 7. COMPATIBILIDADE KDBX

- KDBX 3.x e 4.x suportados via `keepass` 0.18
- UUIDs preservados em importação/exportação/merge
- Anexos preservados
- Campos protegidos preservados
- Histórico de entradas preservado (KDBX nativo)
- Nenhum campo proprietário incompatível inventado
- Referências entre campos usam sintaxe KeePassXC compatível

---

## 8. ORDEM DE IMPLEMENTAÇÃO (etapas)

1. **Auditoria** (este documento) — concluída
2. **Módulo 1** — Múltiplos cofres (refatorar AppState)
3. **Módulo 2** — Importação avançada
4. **Módulo 3** — Exportação avançada
5. **Módulo 4/5** — Sincronização e comparação/merge
6. **Módulo 6** — Histórico avançado
7. **Módulo 7** — Referências entre campos
8. **Módulo 8** — Gerenciamento avançado de entradas
9. **Módulo 9** — Backup e restauração avançados
10. **Interface** — abas, menu Database, configurações
11. **Testes, lint, clippy, docs finais**

---

## 9. CRITÉRIOS DE CONCLUSÃO

1. Vários cofres abertos simultaneamente, cada um com estado independente
2. Cada cofre pode ser bloqueado/desbloqueado/fechado individualmente
3. Importadores funcionam com arquivos reais (Bitwarden, 1Password, Proton, KeePass XML)
4. Exportações funcionam (CSV, JSON, XML, HTML, KDBX, seletiva)
5. Duplicados detectados sem substituição silenciosa
6. Sincronização identifica alterações reais (não só hash)
7. Conflitos resolvidos manualmente
8. Dois bancos KDBX comparados lado a lado
9. Mesclagem preserva dados
10. Histórico de entradas funciona (comparar versões, restaurar campo)
11. Referências entre campos funcionam (detectar quebradas/circulares)
12. Modelos de entradas funcionam
13. Backups restauráveis e validados
14. Compatibilidade KDBX testada com KeePassXC
15. Todas as funcionalidades das Fases 1 e 2 continuam funcionando
16. Documentação completa em `docs/`

---

## 10. ARQUIVOS DE DOCUMENTAÇÃO A CRIAR

```text
docs/
├── PHASE-3-AUDIT.md          (este documento)
├── MULTIPLE-VAULTS.md
├── IMPORT-EXPORT.md
├── SYNCHRONIZATION.md
├── DATABASE-MERGING.md
├── ENTRY-HISTORY.md
├── FIELD-REFERENCES.md
├── ADVANCED-ENTRIES.md
├── BACKUP-RECOVERY.md
├── KDBX-COMPATIBILITY.md
└── PHASE-3-TESTING.md
```
