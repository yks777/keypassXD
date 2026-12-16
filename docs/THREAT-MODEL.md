# THREAT-MODEL.md

## Modelo de Ameaças — KeyPassXD

**Data:** 2026-12-16  
**Versão:** 1.0.0  
**Metodologia:** STRIDE (Spoofing, Tampering, Repudiation, Information Disclosure, Denial of Service, Elevation of Privilege)

---

## 1. ESCOPO E PRESSUPOSTOS

### In escopo
- Cofres KDBX locais (abertura, leitura, gravação, bloqueio, fecho).
- Gerenciamento de senha mestra e arquivo-chave em memória.
- Clipboard (cópia e limpeza de senhas).
- Auto-Type e preenchimento automático (Fase 2).
- Integrações nativas: SSH Agent, Secret Service, Hardware Keys (Fase 1).
- Importação/exportação (CSV, JSON, XML, KDBX, HTML).
- Sincronização e merge de cofres (Fase 3).
- IPC Tauri entre frontend e backend.
- Interface do usuário (Electron-like webview local).

### Fora de escopo
- Ataques físicos diretos ao hardware (keylogger hardware, cold boot, DMA).
- Comprometimento total do sistema operacional do usuário (root/admin com acesso à memória do processo).
- Ataques à cadeia de suprimento de dependências (mitigado por auditoria, não eliminado).
- Ameaças de rede (o app é 100% offline; sem conexões de rede).

### Pressupostos de confiança
- O sistema operacional do usuário não está comprometido por malware com privilégios de kernel.
- O usuário não compartilha a senha mestra nem deixa o computador desbloqueado sem vigilância.
- O keyring do SO (quando usado para PIN rápido) é confiável para o propósito designado.
- A biblioteca `keepass` implementa corretamente a criptografia KDBX.

---

## 2. ATORS DE AMEAÇA

| Ator | Motivacao | Capacidade | Alvos |
|------|-----------|------------|-------|
| Usuário malintencionado (familiar, colega) | Acesso a senhas do alvo | Acesso físico ao computador desbloqueado | Cofre aberto, clipboard |
| Malware de usuário (sem root) | Roubo de credenciais | Ler clipboard, inspecionar processos do usuário, acessar IPC local | Senhas no clipboard, memória do processo, IPC |
| Malware com privilégios root/admin | Controle total | Dump de memória, core dumps, swap, keylogger, acesso a todos os arquivos | Senha mestra em memória, keyfile, chave de derivação |
| Ataque via arquivo importado | Execução de código/corrupção | Arquivo KDBX/CSV/XML malicioso | Parser, memória, disco |
| Ataque via anexo | Path traversal, escrita arbitrária | Anexos com nomes maliciosos | Sistema de arquivos do usuário |

---

## 3. AMEAÇAS POR CATEGORIA (STRIDE)

### Spoofing (Falsificação de identidade)

| ID | Ameaça | Impacto | Probabilidade | Mitigação |
|----|--------|---------|---------------|-----------|
| S1 | Outro processo se passa pelo KeyPassXD via IPC | Acesso a comandos sensíveis | Baixa (IPC local, mesma máquina) | IPC é interno ao app; nenhum autenticação externa |
| S2 | Frontend falso simula resposta do backend | Engana o usuário | Baixa | Frontend é estático, servido localmente |

### Tampering (Violação de integridade)

| ID | Ameaça | Impacto | Probabilidade | Mitigação |
|----|--------|---------|---------------|-----------|
| T1 | Modificação do arquivo KDBX em disco por outro programa | Sobrescrita silenciosa de dados | Média | Fingerprint SHA-256 + `ensure_not_changed_externally` |
| T2 | Modificação de `settings.json` | Alteração de configurações de segurança | Baixa | Arquivo de configuração em texto claro (metadados apenas, sem segredos) |
| T3 | Anexos com nomes de caminho maliciosos | Path traversal | Média | Sanitização necessária (não implementada) |

### Repudiation (Negação de autoria)

| ID | Ameaça | Impacto | Probabilidade | Mitigação |
|----|--------|---------|---------------|-----------|
| R1 | Usuário nega ter feito alteração no cofre | Sem rastreamento de quem alterou | Baixa | Sem autenticação de usuário individual; sem logs de auditoria |

### Information Disclosure (Divulgação de informações)

| ID | Ameaça | Impacto | Probabilidade | Mitigação |
|----|--------|---------|---------------|-----------|
| I1 | Senha mestra em memória após bloqueio | Exposição total do cofre | Alta | **Não mitigado** — correção: `SecretManager` descarta `KeyMaterial` no bloqueio |
| I2 | Senhas no clipboard após 30s | Exposição de senhas individuais | Média | **Parcialmente mitigado** — limpeza temporizada; correção: 15s padrão + limpeza no bloqueio |
| I3 | Senhas trafegam via IPC (`DeepEntry`) | Exposição no canal local | Média | **Não mitigado** — correção: separar dados sensíveis |
| I4 | Core dumps contêm cofre em memória | Exposição total | Média | Mitigado — `prctl(PR_SET_DUMPABLE, 0)` no Linux |
| I5 | Swap/hibernação contém segredos | Exposição persistente | Média | Não mitigado totalmente (depende do SO) |
| I6 | Logs contêm segredos acidentalmente | Exposição via logs | Baixa | Não mitigado — correção: sanitização de logs |
| I7 | `settings.json` revela caminhos de cofre | Metadados de uso | Baixa | Aceitável — não contém segredos |
| I8 | Histórico do gerador de senhas em memória | Senhas recentes expostas | Baixa | Não mitigado — correção: limpar no bloqueio |

### Denial of Service (Negação de serviço)

| ID | Ameaça | Impacto | Probabilidade | Mitigação |
|----|--------|---------|---------------|-----------|
| D1 | Arquivo de importação muito grande | OOM, travamento | Média | **Não mitigado** — correção: limite de 50 MiB |
| D2 | Anexos grandes | Consumo de disco/memória | Baixa | **Não mitigado** — correção: limite por anexo |
| D3 | KDBX corrompido | Falha ao abrir | Baixa | Mitigado — tratamento de erros de abertura |

### Elevation of Privilege (Elevação de privilégio)

| ID | Ameaça | Impacto | Probabilidade | Mitigação |
|----|--------|---------|---------------|-----------|
| E1 | Comando Tauri genérico permite acesso ao sistema de arquivos | Leitura/escrita arbitrária | Média | Comandos são específicos e validados; nenhum comando genérico de shell/exec |
| E2 | Importador executa código malicioso | Execução remota de código | Baixa | Importadores apenas parseiam dados; nenhuma execução |

---

## 4. AMEAÇAS POR VETOR

### Arquivos importados (KDBX, CSV, JSON, XML)
- Parser de KDBX delegado à crate `keepass` (bem mantida).
- CSV/JSON/XML parseados no backend; sem execução de conteúdo.
- Limite de tamanho: **não implementado** (risco de OOM).
- Path traversal: **não implementado** em `attachment_save_to`.

### Clipboard
- Limpeza temporizada implementada, mas padrão é 30s (recomendado: 15s).
- Sem limpeza no bloqueio/fecho/troca de cofre.
- Conteúdo claro é escrito no clipboard (necessário para usabilidade).

### Memória
- `Zeroizing` usado para senha mestra e keyfile.
- `KeyMaterial` **não** é descartado no bloqueio — vulnerabilidade crítica.
- Core dumps desabilitados no Linux.

### IPC (Tauri)
- Comandos específicos, sem execução genérica.
- CSP permite `unsafe-inline` para styles (risco menor).
- Nenhuma autenticação de comando (tudo local, mesmo processo).

### Sistema operacional
- Sem detecção de suspensão/bloqueio de tela.
- Sem limpeza ao fechar janela (exceto save-if-dirty).

---

## 5. MATRIZ DE RISCO (RESUMO)

| Risco | Severidade | Probabilidade | Impacto | Status |
|-------|-----------|---------------|---------|--------|
| Senha mestra em memória após bloqueio | Critical | Alta | Total | Aberto |
| Clipboard sem limpeza no bloqueio/fecho | High | Média | Individual | Aberto |
| Senhas via IPC em `DeepEntry` | High | Média | Individual | Aberto |
| Importação sem limite de tamanho | High | Média | DoS | Aberto |
| Path traversal em anexos | High | Média | Escrita arbitrária | Aberto |
| Auto-lock sem detecção de SO | Medium | Média | Sessão exposta | Aberto |
| Logs sem sanitização | Medium | Baixa | Exposição acidental | Aberto |
| Comparação de senha não constante-tempo | Medium | Baíssima | Senha mestra | Aberto |
| Limite de tamanho de anexo | Low | Baixa | DoS | Aberto |

---

## 6. DECISÕES DE SEGURANÇA (ACEITE / MITIGAÇÃO)

- **Senha mestra em `Zeroizing`:** Aceito como boa prática, mas insuficiente sem descarte no bloqueio. Corrigir via `SecretManager`.
- **Clipboard claro é inevitável:** Necessário para usabilidade (colar senha em outro app). Mitigar com tempo curto e limpeza contextual.
- **IPC local sem autenticação:** Aceito — frontend e backend são do mesmo processo local; sem superfície de rede.
- **Settings em texto claro:** Aceito — não contém segredos, apenas metadados.
