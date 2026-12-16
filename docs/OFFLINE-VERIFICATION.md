# KeyPassXD — OFFLINE-VERIFICATION.md

Verificação de operação 100% offline.

**Versão:** 1.0.0  
**Data:** 2026-12-16

---

## 1. PRINCÍPIO

O KeyPassXD deve funcionar completamente offline, sem:
- Requisições de telemetria
- Analytics externos
- Servidores obrigatórios
- Autenticação online
- Serviços em nuvem obrigatórios
- Carregamento de recursos remotos
- Atualizações obrigatórias online

---

## 2. AUDITORIA ESTÁTICA (scripts/offline-audit.sh)

O script `scripts/offline-audit.sh` verifica:

1. **Frontend (src/):** nenhuma URL remota (`http://` ou `https://`) fora de comentários de licença e namespace SVG.
2. **Frontend (src/):** nenhum `fetch()`, `XMLHttpRequest`, `WebSocket`, `EventSource` ou `sendBeacon`.
3. **CSP:** `connect-src` restrito a `'self'` + `ipc` local em `tauri.conf.json`.
4. **Cargo.toml:** nenhuma crate HTTP (`reqwest`, `ureq`, `hyper`, `tokio`).
5. **Extensão (extension/):** nenhum padrão de rede, nenhum `host_permissions`, nenhuma URL remota no manifest.

Executar:

```bash
./scripts/offline-audit.sh
```

Saída esperada (sucesso):

```
==> Verificando referências remotas no frontend (src/)…
OK: nenhuma URL remota no frontend.
OK: nenhum fetch/XHR/WebSocket/beacon no frontend (se nada acima).
==> Verificando CSP (src-tauri/tauri.conf.json)…
OK: connect-src restrito a 'self' + ipc local.
==> Dependências Rust com rede em runtime?
    (nenhuma crate do KeyPassXD abre sockets; HTTP só existiria via features não habilitadas)
OK: nenhuma crate HTTP no Cargo.toml.
==> Extensão do navegador (extension/): sem rede, sem acesso a sites…
OK: extensão sem padrões de rede e sem host_permissions (se nada acima).

RESULTADO: auditoria offline aprovada.
```

Esse script também é executado como parte de `./scripts/check-release.sh` (check 5/8).

---

## 3. CSP (Content Security Policy)

Definida em `src-tauri/tauri.conf.json`:

```json
"csp": "default-src 'self'; script-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' data:; font-src 'self' data:; connect-src 'self' ipc: http://ipc.localhost; frame-src 'none'; frame-ancestors 'none'; object-src 'none'; base-uri 'self'; form-action 'self';"
```

Pontos-chave:
- `connect-src 'self' ipc: http://ipc.localhost` — apenas IPC local do Tauri, nenhuma origem externa.
- `frame-src 'none'`; `frame-ancestors 'none'`; `object-src 'none'` — sem iframes, objetos ou incorporação externa.
- `style-src 'self' 'unsafe-inline'` — apenas estilos locais (inline permitido para dinamismo da UI).

---

## 4. DEPENDÊNCIAS RUST

Nenhuma crate do KeyPassXD abre sockets de rede em runtime. O Cargo.toml não contém `reqwest`, `ureq`, `hyper` nem `tokio` como dependência direta. Qualquer uso de rede seria exclusivamente via crates opcionais de integração (ex.: `zbus` para Secret Service via D-Bus, que é IPC local, não rede).

---

## 5. FRONTEND

HTML/CSS/JS vanilla. Todos os recursos (ícones, fontes, logo) são arquivos locais em `src/assets/`. Nenhum CDN, nenhuma fonte remota, nenhum script externo.

---

## 6. TESTE COM REDE DESATIVADA

Para verificar manualmente que o aplicativo funciona offline:

1. Desative a rede do computador (desconecte Wi-Fi/Ethernet ou use firewall).
2. Execute o KeyPassXD.
3. Crie ou abra um cofre.
4. Execute operações: criar entrada, editar, pesquisar, gerar senha, TOTP, backup, exportar/importar.
5. Todas as funções essenciais devem continuar operando normalmente.
6. Nenhuma conexão de rede deve ser estabelecida (verificável com ferramentas como `netstat` ou `lsof`).

---

## 7. ATUALIZAÇÃO OPCIONAL

Não há mecanismo de atualização automática no KeyPassXD. Qualquer atualização futura será opcional, transparente e independente do funcionamento básico do aplicativo (o usuário baixa e instala manualmente um novo AppImage/instalador).

---

## 8. EXTENSÃO DO NAVEGADOR

A extensão Chromium (`extension/`) também é 100% offline:
- Sem `host_permissions` no manifest.
- Sem URLs remotas no manifest.
- Sem `fetch()`/`XMLHttpRequest`/`WebSocket` no código.
- Descriptografia JS/WASM local (kdbxweb).
- Sessão só em memória.
