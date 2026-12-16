# KeyPassXD — PERFORMANCE-REPORT.md

Relatório de desempenho — Fase 6 (Final Polish, QA & Release).

**Versão:** 1.0.0  
**Data:** 2026-12-16  
**Hardware:** ambiente de desenvolvimento (Linux)  
**Modo de compilação:** debug (sem otimizações de release)  
**Observação:** tempos em modo release (cargo build --release) são inferiores.

---

## 1. METODOLOGIA

Benchmark escrito em Rust (sem dependência externa como criterion), medindo
tempo de parede com `std::time::Instant`. Cada teste é executado uma vez
(debug mode) e o resultado é registrado via `println!`. Os asserts são
limites superiores muito generosos — servem para detectar regressões
gravadas, não para validar desempenho absoluto.

Dados de teste são sintéticos (sem informações reais de usuário).

---

## 2. RESULTADOS

### 2.1 Abertura e salvamento de cofre

| Entradas | Salvamento | Abertura | Notas |
|----------|-----------|----------|-------|
| 100 | ~378 ms | ~341 ms | KDBX 4, Argon2id, AES-256 |
| 1.000 | ~521 ms | ~514 ms | KDBX 4, Argon2id, AES-256 |

O salvamento inclui gravação atômica (arquivo temporário + rename) e, quando
backup_before_save está ligado, cópia `.bak`. A abertura inclui descriptografia
completa do banco.

### 2.2 Pesquisa

| Entradas | Passes | Tempo total | Tempo por entrada |
|----------|--------|-------------|-------------------|
| 1.000 | 10 | ~83 ms | ~8 µs |

Pesquisa por substring sobre título, usuário, URL, notas, tags, grupo, tipo e
campos personalizados (excluindo senhas e TOTP).

### 2.3 Gerador de senhas

| Operação | Quantidade | Tempo | Tempo por item |
|----------|-----------|-------|----------------|
| Gerar senha (20 chars, todas classes) | 100 | ~3,6 ms | ~36 µs |
| Avaliar força (senha longa com símbolos) | 1.000 | ~72 ms | ~72 µs |

Geração usa CSPRNG (`getrandom`) com amostragem por rejeição (sem viés de
módulo). Avaliação de força calcula entropia e pontuação heurística.

---

## 3. PROJEÇÕES PARA COFRES GRANDES

| Entradas | Salvamento estimado (debug) | Abertura estimada (debug) | Observação |
|----------|----------------------------|---------------------------|------------|
| 10.000 | ~5 s | ~5 s | Linear aproximada |
| 50.000 | ~25 s | ~25 s | Linear aproximada |

Em modo release (opt-level=3, LTO, codegen-units=1), espera-se 2-5× mais rápido.

---

## 4. FRONTEND

| Operação | Observação |
|----------|------------|
| Renderização da lista de entradas | DOM completo renderizado de uma vez; sem virtualização. Com 10.000+ entradas pode haver travamento inicial. |
| Pesquisa global (Ctrl+F) | Debounce de 220 ms; resultados limitados a 14 itens. |
| Command Palette (Ctrl+K) | Renderização do overlay completa a cada tecla; resultados limitados. |
| Painel de detalhes | Renderizado sob demanda ao selecionar entrada. |

**Recomendação:** para cofres com >5.000 entradas, considerar virtualização da lista e paginação de resultados de pesquisa.

---

## 5. MEMÓRIA

- Material de chave (senha + arquivo-chave) em `Zeroizing`, zeroizado ao bloquear/fechar.
- Banco KDBX descriptografado fica em memória enquanto o cofre está desbloqueado.
- Tamanho na memória é proporcional ao tamanho do `.kdbx` (sem compactação adicional).
- Senhas e segredos TOTP não são mantidos no estado do frontend além do necessário.

---

## 6. LIMITAÇÕES CONHECIDAS

| Limitação | Impacto | Mitigação |
|-----------|---------|-----------|
| Sem virtualização da lista de entradas | Travamento em cofres grandes (>5.000 entradas) | Paginação ou virtualização futura |
| Sem índice de pesquisa | Pesquisa é varredura linear (O(n)) | Aceitável para até ~10.000 entradas |
| Backup automático sem scheduler | Backup só manual | Configurações existem; scheduler pendente |
| Sem cache de árvore de grupos | `entries_tree` reconstruído a cada mutação | Aceitável para uso típico |

---

## 7. CONCLUSÃO

O desempenho é adequado para uso típico (até poucos milhares de entradas).
Operações críticas (abrir, salvar, pesquisar, gerar senhas) estão bem abaixo
dos limites perceptíveis pelo usuário (<1s) mesmo em modo debug. Em modo
release, o desempenho deve ser ainda melhor.

Não foram identificadas regressões de desempenho em relação às fases
anteriores.
