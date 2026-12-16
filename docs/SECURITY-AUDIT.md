# SECURITY-AUDIT.md

## Auditoria de Segurança — KeyPassXD Fase 4

**Data:** 2026-12-16  
**Projeto:** KeyPassXD  
**Versão:** 1.0.0  
**Escopo:** Backend Rust (src-tauri/src), Frontend (src/), Configuração Tauri (tauri.conf.json)

---

## 1. RESUMO EXECUTIVO

Esta auditoria examina a postura de segurança atual do KeyPassXD antes da Fase 4
(Security Hardening & Security Center). Lista os controles já implementados, as
lacunas identificadas e as vulnerabilidades classificadas por severidade.

O aplicativo é 100% local/offline, usa cofres KDBX (KeePassXC compatível),
criptografia delegada à crate `keepass`, e protege segredos em memória com
`Zeroizing`. Nenhum servidor, telemetria ou API externa está presente.

---

## 2. CONTROLES DE SEGURANÇA JÁ IMPLEMENTADOS

| Controle | Arquivo | Status | Observações |
|----------|---------|--------|-------------|
| Senha mestra em `Zeroizing<String>` | `state.rs:21` | Implementado | Nunca em disco |
| Arquivo-chave em `Zeroizing<Vec<u8>>` | `state.rs:22` | Implementado | Limite de 16 MiB |
| Comparação de senha em tempo aproximado constante | `state.rs:41-53` | Implementado | Não é HMAC, mas evita timing óbvio |
| Desabilitar core dumps (Linux) | `lib.rs:34-41` | Implementado | `prctl(PR_SET_DUMPABLE, 0)` |
| Gravação atômica (tmp + fsync + rename) | `vault.rs:87-116` | Implementado | Evita corrupção por interrupção |
| Detecção de alteração externa (fingerprint SHA-256) | `vault.rs:142-173` | Implementado | Previne sobrescrita silenciosa |
| Clipboard com hash SHA-256 (não retém texto claro) | `clipboard_cmd.rs` | Implementado | Limpeza condicional após N segundos |
| Bloqueio automático por inatividade (configurável) | `state.rs:219` | Implementado | Padrão 5 min |
| Limpeza de clipboard configurável | `state.rs:221` | Implementado | Padrão 30s |
| Senhas ocultas por padrão na UI | `state.rs:229` | Implementado | `hide_passwords_default` |
| Senhas nunca expostas em `EntrySummary` | `dto.rs` | Implementado | Apenas via `entry_password` sob demanda |
| TOTP protegido (sob demanda) | `totp_cmd.rs` | Implementado | Não em sumários |
| Frase BIP39 nunca logada | `crypto.rs` | Implementado | Erros não ecoam a frase |
| Plugins Tauri mínimos | `lib.rs:114-122` | Implementado | single-instance, dialog, clipboard-manager |
| Instance única | `lib.rs:117` | Implementado | Previne dois processos com mesmo cofre |
| Write panic = abort | `Cargo.toml:75` | Implementado | `panic = "abort"` em release |
| LTO + opt-level 3 | `Cargo.toml:77-78` | Implementado | Reduz superfície de código |

---

## 3. VULNERABILIDADES ENCONTRADAS

### Critical

#### C1 — Senha mestra permanece em memória após bloqueio do cofre

**Arquivo:** `state.rs` — `VaultSession.key` é `KeyMaterial` (senha + keyfile em `Zeroizing`).

**Impacto:** Quando o cofre é "bloqueado" (`db = None`), o `KeyMaterial` (incluindo a senha mestra em texto claro) permanece na memória. Qualquer memória vazada (core dump, swap, hibernação, inspeção de processo) expõe a senha mestra de todos os cofres bloqueados.

**Possibilidade de exploração:** Alta — requer acesso ao processo ou à memória (root, dump, swap).

**Correção:** Implementar `SecretManager` que descarte `KeyMaterial` no bloqueio e exija re-digitação da senha mestra no desbloqueio. O desbloqueio não deve reutilizar material de chave em memória.

**Testes:** Verificar que `KeyMaterial` é zeroizado após `vault_lock`; verificar que desbloqueio exige nova senha.

---

### High

#### H1 — Clipboard padrão limpa após 30s (não 15s como recomendado)

**Arquivo:** `state.rs:282` — `clipboard_clear_seconds: 30`.

**Impacto:** Senhas permanecem na área de transferência por mais tempo do que o necessário, aumentando a janela de exposição para outros processos ou visualização acidental.

**Possibilidade de exploração:** Média — qualquer processo com acesso ao clipboard pode ler.

**Correção:** Alterar padrão para 15 segundos; adicionar limpeza no bloqueio/fecho do aplicativo/troca de cofre.

**Testes:** Verificar tempo padrão; verificar limpeza ao bloquear.

#### H2 — Nenhuma limpeza de clipboard ao bloquear o cofre ou fechar o app

**Arquivo:** `clipboard_cmd.rs` — apenas limpeza temporizada; `lib.rs` — nenhum hook de limpeza no fechamento/bloqueio.

**Impacto:** Senhas copiadas permanecem no clipboard após bloqueio ou saída do aplicativo.

**Possibilidade de exploração:** Média — acesso físico ou processo malicioso lê o clipboard.

**Correção:** Limpar clipboard em `vault_lock`, fechamento da janela, saída pelo tray, e troca de cofre.

**Testes:** Simular bloqueio e verificar clipboard vazio.

#### H3 — `DeepEntry` serializável expõe senhas ao frontend via IPC

**Arquivo:** `entries.rs:37` — `DeepEntry` deriva `Serialize, Deserialize` e contém `password`, `otp`, `attachments` (bytes brutos).

**Impacto:** Senhas trafegam pelo IPC Tauri em texto claro sempre que `DeepEntry` é serializado. Embora o IPC seja local, aumenta a superfície de exposição.

**Possibilidade de exploração:** Média — requer comprometimento do canal IPC ou frontend.

**Correção:** Separar `DeepEntry` (dados não sensíveis) de `DeepEntrySecrets` (somente sob demanda, via comando dedicado como `entry_password`).

**Testes:** Verificar que senhas não viajam em `entries_tree`/`entry_detail`.

#### H4 — CSP permite `unsafe-inline` para styles

**Arquivo:** `tauri.conf.json:28` — `style-src 'self' 'unsafe-inline'`.

**Impacto:** Reduz a proteção contra injeção de estilo malicioso, embora não permita execução de JS.

**Possibilidade de exploração:** Baixa/Média — depende de vetor de injeção de CSS.

**Correção:** Remover `unsafe-inline` se possível, ou justificar documentadamente.

**Testes:** Verificar CSP em build de produção.

#### H5 — Nenhum limite de tamanho para arquivos importados (CSV/JSON/XML)

**Arquivo:** `import_export/` — `parse()` não impõe limite máximo de arquivo além de `MAX_IMPORT_ENTRIES`.

**Impacto:** Arquivo muito grande pode causar OOM (out of memory) e negação de serviço.

**Possibilidade de exploração:** Média — arquivo importado malicioso.

**Correção:** Adicionar limite de tamanho de arquivo (ex.: 50 MiB) antes do parse.

**Testes:** Importar arquivo oversize e verificar rejeição.

#### H6 — Nenhuma validação de path traversal em anexos salvos

**Arquivo:** `entries.rs:849` — `attachment_save_to` recebe caminho do frontend.

**Impacto:** Caminho malicioso pode escrever fora do diretório pretendido.

**Possibilidade de exploração:** Média — requer que o usuário selecione um destino (mitigado por diálogo do SO).

**Correção:** Sanitizar/validar caminho de destino; impedir escrita fora do diretório do usuário.

**Testes:** Tentar path traversal em `attachment_save_to`.

---

### Medium

#### M1 — Comparação de senha não é criptograficamente constante-tempo

**Arquivo:** `state.rs:41-53` — loop simples com XOR acumulado.

**Impacto:** Ataque de timing extremamente difícil na prática (senha nunca sai do processo local), mas não é garantido constante-tempo pelo compilador.

**Possibilidade de exploração:** Baíssima — requer medição de nanossegundos no mesmo processo.

**Correção:** Usar `subtle::ConstantTimeEq` da crate `subtle` ou `zeroize::Zeroizing` com comparação segura.

**Testes:** Teste unitário de comparação.

#### M2 — Logs não possuem sanitização centralizada

**Arquivo:** Diversos — `println!`, `eprintln!`, `log` não configurado.

**Impacto:** Segredos podem acidentalmente ser logados em futuras alterações.

**Possibilidade de exploração:** Baixa — requer alteração de código.

**Correção:** Implementar macro de log sanitizado que impeça campos sensíveis.

**Testes:** Revisão de código de todos os pontos de log.

#### M3 — Nenhuma expiração de sessão por bloqueio de tela do SO

**Arquivo:** `lib.rs` — nenhum listener de evento do SO (suspend, screen lock).

**Impacto:** Cofre permanece desbloqueado quando o usuário trava a tela do computador.

**Possibilidade de exploração:** Média — acesso físico ao computador travado.

**Correção:** Ouvir eventos de suspensão/bloqueio do SO e travar cofres automaticamente.

**Testes:** Simular suspensão e verificar travamento.

#### M4 — Keyfile em memória persiste após bloqueio (mesmo problema do C1)

**Arquivo:** `state.rs` — `KeyMaterial.keyfile` não é descartado no bloqueio.

**Impacto:** Mesmo que a senha mestra seja descartada, o keyfile permanece.

**Possibilidade de exploração:** Alta — idêntica ao C1.

**Correção:** Mesma do C1 — `SecretManager` descarta todo `KeyMaterial` no bloqueio.

**Testes:** Verificar que keyfile é zeroizado após bloqueio.

---

### Low

#### L1 — Nenhum limite de tamanho para anexos importados

**Arquivo:** `entries.rs` — `attachment_add` não valida tamanho do anexo.

**Impacto:** Anexos grandes consomem memória e disco.

**Possibilidade de exploração:** Baixa — requer importação de anexo malicioso.

**Correção:** Limite de tamanho por anexo (ex.: 10 MiB) e total por cofre.

**Testes:** Anexar arquivo oversize.

#### L2 — Configurações em disco não criptografadas (`settings.json`)

**Arquivo:** `state.rs:396-408` — `settings.json` em texto claro.

**Impacto:** Caminhos de cofre, frequência de backup e outras metadados são visíveis. Não contém segredos, mas revela padrões de uso.

**Possibilidade de exploração:** Baixa — apenas metadados.

**Correção:** Aceitável — não contém segredos. Documentar como metadados não sensíveis.

**Testes:** Nenhum necessário.

#### L3 — Histórico do gerador de senhas em memória (opcional)

**Arquivo:** `state.rs:241` — `generator_history`.

**Impacto:** Senhas geradas recentemente permanecem em memória.

**Possibilidade de exploração:** Baixa — apenas se o gerador for usado.

**Correção:** Limpar histórico no bloqueio/fecho.

**Testes:** Verificar limpeza no bloqueio.

---

### Informational

#### I1 — Nenhum SBOM (Software Bill of Materials)

**Impacto:** Difícil rastrear dependências para vulnerabilidades futuras.

**Correção:** Gerar SBOM em builds de release.

#### I2 — Builds não reproduzíveis

**Impacto:** Não é possível verificar que um binário foi construído a partir do fonte publicado.

**Correção:** Documentar limitações; não prometer reproduzibilidade.

#### I3 — Nenhum teste de fuzzing configurado

**Impacto:** Parsers (KDBX, CSV, XML) não testados contra entrada maliciosa estruturada.

**Correção:** Adicionar `cargo-fuzz` para parsers críticos.

---

## 4. TABELA RESUMO POR SEVERIDADE

| Severidade | ID | Título | Status |
|------------|----|--------|--------|
| Critical | C1 | Senha mestra persiste após bloqueio | Aberto |
| High | H1 | Clipboard padrão 30s (não 15s) | Aberto |
| High | H2 | Sem limpeza de clipboard no bloqueio/fecho | Aberto |
| High | H3 | `DeepEntry` expõe senhas via IPC | Aberto |
| High | H4 | CSP `unsafe-inline` | Aberto |
| High | H5 | Sem limite de tamanho de importação | Aberto |
| High | H6 | Sem validação de path traversal em anexos | Aberto |
| Medium | M1 | Comparação de senha não é constante-tempo garantido | Aberto |
| Medium | M2 | Sem sanitização centralizada de logs | Aberto |
| Medium | M3 | Sem travar no bloqueio de tela do SO | Aberto |
| Medium | M4 | Keyfile persiste após bloqueio | Aberto |
| Low | L1 | Sem limite de tamanho de anexo | Aberto |
| Low | L2 | `settings.json` em texto claro (metadados apenas) | Aceitável |
| Low | L3 | Histórico do gerador persiste em memória | Aberto |
| Informational | I1-I3 | SBOM, builds reproduzíveis, fuzzing | Aberto |

---

## 5. CORREÇÕES PLANEJADAS (Fase 4)

1. **C1/M4:** Criar `SecretManager` que zeroiza `KeyMaterial` no bloqueio e exige re-autenticação no desbloqueio.
2. **H1/H2:** Alterar padrão de clipboard para 15s; limpar clipboard em `vault_lock`, fechamento e troca de cofre.
3. **H3:** Separar dados sensíveis de `DeepEntry`; expor apenas sob demanda.
4. **H4:** Remover `unsafe-inline` do CSP.
5. **H5:** Limite de 50 MiB para arquivos importados.
6. **H6:** Sanitizar caminhos em `attachment_save_to`.
7. **M3:** Ouvir eventos de suspensão/bloqueio do SO.
8. **M2:** Macro de log sanitizado.
9. **M1:** Comparação constante-tempo.
10. **L1:** Limite de tamanho de anexo.
11. **L3:** Limpar histórico do gerador no bloqueio.
12. **I1-I3:** SBOM, documentação, fuzzing.

---

## 6. ARQUIVOS CRIADOS / MODIFICADOS (esta fase)

A serem preenchidos no `PHASE-4-REPORT.md` ao final da implementação.
