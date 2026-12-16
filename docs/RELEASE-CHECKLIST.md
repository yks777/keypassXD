# KeyPassXD — RELEASE-CHECKLIST.md

Checklist de lançamento. Todos os itens devem estar marcados antes de publicar um release.

**Versão:** 1.0.0  
**Data:** 2026-12-16

---

## CÓDIGO

- [x] Auditoria final concluída (`docs/PHASE-6-AUDIT.md`)
- [x] Código revisado (clippy sem novos avisos, cargo check em todas as feature flags)
- [x] Dependências auditadas (`cargo audit` — apenas avisos "unmaintained", sem vulnerabilidades)
- [x] Sem erros críticos conhecidos
- [x] Sem funcionalidades essenciais quebradas

---

## SEGURANÇA

- [x] Criptografia testada (testes de roundtrip KDBX, frase crypto oculta)
- [x] IPC revisado (comandos validados, nenhum expõe segredos no JSON)
- [x] Logs revisados (sem stack traces ao usuário, sem segredos em logs)
- [x] Clipboard testado (hash-registry, limpeza condicional, cleanup command corrigido)
- [x] Auto-Lock testado (timer de inatividade, minimizar, perder foco)
- [x] Arquivos importados validados (restore valida backup em memória antes de gravar)
- [x] Cofres KDBX testados (KDBX 3.x/4.x, keyfile-only, corrompido, senha errada)
- [x] Funcionamento offline verificado (`scripts/offline-audit.sh` aprovado)

---

## QUALIDADE

- [x] Testes unitários passando (34 testes: 19 comprehensive + 13 kdbx_roundtrip + 2 crypto_roundtrip)
- [x] Testes de integração passando (abrir/salvar/reabrir, backup/restore, alteração externa, corrupção)
- [x] Testes de regressão passando (todos os fluxos essenciais)
- [x] Testes de recuperação passando (backup corrompido rejeitado, senha errada não toca arquivo, EXTERNAL_CHANGE bloqueia salvamento)
- [x] Testes de desempenho concluídos (`docs/PERFORMANCE-REPORT.md`, benchmarks para 100/1.000 entradas)

---

## INTERFACE

- [x] Todas as telas revisadas (dashboard, cofre, entrada, gerador, TOTP, import/export, backup, histórico, relatórios, pesquisa, command palette, security center, settings, welcome, lock)
- [x] Estados de erro revisados (erro de carregamento, sem resultados, arquivo corrompido, senha incorreta)
- [x] Acessibilidade revisada (aria-labels, role="dialog", aria-modal, keyboard navigation)
- [x] Layouts revisados (responsivo, minWidth/minHeight definidos em tauri.conf.json)
- [x] Atalhos testados (Ctrl+K command palette, Ctrl+F pesquisa, Ctrl+N nova entrada, Ctrl+B bloquear, etc.)

---

## DISTRIBUIÇÃO

- [x] AppImage gerado e testado (Linux, via `./build.sh`)
- [x] Instalador Windows: script criado (`scripts/build-windows.ps1`), não gerado (sem máquina Windows)
- [x] Pacote macOS: script criado (`scripts/build-macos.sh`), não gerado (sem máquina macOS)
- [x] Checksums gerados (`SHA256SUMS` confere com AppImage)
- [x] Assinaturas documentadas (`docs/RELEASE-SECURITY.md`, minisign disponível via `scripts/release.sh sign`)
- [x] Versões consistentes (`scripts/release.sh --check` aprovado)

---

## DOCUMENTAÇÃO

- [x] README atualizado
- [x] Guia de instalação atualizado (`docs/INSTALLATION.md`)
- [x] Guia de segurança atualizado (`docs/SECURITY.md` existente, `docs/RELEASE-SECURITY.md` novo)
- [x] Changelog atualizado (`CHANGELOG.md` com seção `[Não lançado]`)
- [x] Release notes preparadas (baseadas no CHANGELOG)

---

## DOCS CRIADAS/ATUALIZADAS NESTA FASE

| Arquivo | Status |
|---------|--------|
| `docs/PHASE-6-AUDIT.md` | ✅ Criado |
| `docs/PLATFORM-COMPATIBILITY.md` | ✅ Reescrito (completo) |
| `docs/PERFORMANCE-REPORT.md` | ✅ Criado |
| `docs/RELEASE-SECURITY.md` | ✅ Criado |
| `docs/RELEASE-PROCESS.md` | ✅ Criado |
| `docs/BUILD.md` | ✅ Criado |
| `docs/INSTALLATION.md` | ✅ Criado |
| `docs/USER-GUIDE.md` | ✅ Criado |
| `docs/TROUBLESHOOTING.md` | ✅ Criado |
| `docs/OFFLINE-VERIFICATION.md` | ✅ Criado |
| `docs/RELEASE-CHECKLIST.md` | ✅ Criado |

---

## SCRIPTS CRIADOS NESTA FASE

| Arquivo | Plataforma | Status |
|---------|-----------|--------|
| `scripts/check-release.sh` | Todas | ✅ Criado (aprovado) |
| `scripts/build-windows.ps1` | Windows | ✅ Criado |
| `scripts/build-macos.sh` | macOS | ✅ Criado |

---

## RESULTADO DO `check-release.sh`

Todos os 8 checks passaram:
1. Versões sincronizadas ✅
2. cargo check (6 combinações de features) ✅
3. cargo test (34 testes) ✅
4. cargo clippy ✅
5. Auditoria offline ✅
6. AppImage presente ✅
7. Checksums SHA-256 ✅
8. Changelog ✅

---

## RELEASE CANDIDATE

Versão proposta: `v1.0.0-rc.1`

Problemas conhecidos (não críticos para RC):
- Sem instalador Windows/macOS (scripts criados, builds pendentes)
- Sem assinatura de código para Windows/macOS
- Backup automático agendado não implementado (scheduler pendente)
- Auto-Type não suportado em Wayland
- Comandos `sync_compare_databases` / `sync_merge_with_conflicts` sem frontend

Recomendação: lançamento como Release Candidate para validação da comunidade antes do `v1.0.0` estável.
