# KeyPassXD — Fase 1: Testes

## Testes automatizados (Rust)

Localizados em `src-tauri/tests/` e módulos `#[cfg(test)]` nos arquivos de integração.

Executar: `cargo test --features phase-1` (e `cargo test` para build base).

### Cobertura dos módulos de integração

SSH (`integrations/ssh/agent.rs`, `keys.rs`):
- Roundtrip de escrita/leitura de strings do protocolo agente.
- Extração de comentário de chave OpenSSH (com e sem comentário).

KDBX/vault (testes existentes, preservados):
- `crypto_roundtrip`, `kdbx_roundtrip` (13 testes): abertura, salvamento, reabertura, corrupção, KDF, keyfile apenas, totp, histórico, entrada tipo ssh não expõe segredo no resumo.

Regressão: criar/abrir/salvar/bloquear cofre, PIN rápido, arquivo-chave, gerador, TOTP, anexos, histórico, grupos, tags, favoritos, relatórios, backups, integração com navegador, autofill, passkeys — nenhum quebrado.

## Testes manuais documentados

### SSH Agent

| Caso | Resultado esperado |
|------|-------------------|
| Importar chave válida | Sucesso, fingerprint calculado, entrada tipo ssh criada |
| Importar chave inválida | Erro "Chave privada inválida" |
| Chave com passphrase | Solicita e aceita passphrase |
| Gerar chave | Par ed25519/rsa gerado, público exibido |
| Carregar chave | Enviada ao agente, listada em identidades |
| Descarregar chave | Removida do agente |
| Expiração | Chave removida após tempo de vida |
| Bloqueio do cofre | Chaves descarregadas |
| Fechamento do app | Conexão com agente encerrada |
| Agente indisponível | Erro claro, app continua funcionando |
| Chave duplicada | Não carregada duas vezes |
| Erro de autorização | Operação negada conforme política |

### Secret Service (Linux)

| Caso | Resultado esperado |
|------|-------------------|
| Inicialização D-Bus | Servidor inicia (ou erro informativo sem barramento) |
| Criação de sessão | Sessão temporária criada |
| Fechamento de sessão | Sessão removida |
| Criação de coleção | Coleção vinculada ao cofre |
| Listagem de itens | Itens do cofre listados |
| Pesquisa | Itens filtrados por atributos |
| Recuperação de credencial | Segredo entregue a app autorizado |
| Bloqueio de coleção | Itens não entregues |
| Revogação de permissão | App perde acesso |
| Cliente não autorizado | Prompt de autorização / acesso negado |
| Serviço concorrente | Nome D-Bus já em uso, erro claro |
| Bloqueio do KDBX | Credenciais não entregues |

### Hardware Keys

| Caso | Resultado esperado |
|------|-------------------|
| Dispositivo conectado | Detectado e listado |
| Dispositivo ausente | Mensagem clara, desbloqueio não prossegue |
| Dispositivo incompatível | Erro "incompatível" |
| Challenge válido | Resposta aceita, cofre desbloqueia |
| Challenge inválido | Resposta rejeitada |
| Resposta incorreta | Falha de desbloqueio |
| Timeout | Erro de timeout |
| Desconexão durante operação | Erro de desconexão |
| Desbloqueio bem-sucedido | Cofre acessível |
| Falha de desbloqueio | Mensagem clara, nenhum fator ignorado |
| Recuperação | Folha de emergência / backup restauram acesso |
| Compatibilidade KDBX | Banco KeePassXC/KeyPassXD abre e salva |

## Critérios de conclusão da Fase 1

Todos os 15 critérios da especificação devem ser atendidos: SSH integrado, chaves importadas/geradas/armazenadas, carga/descarga funciona, bloqueio/fechamento testado, Secret Service via D-Bus, apps consultam credenciais, permissões funcionam, YubiKey e OnlyKey implementadas, desbloqueio por hardware funciona, compatibilidade KDBX validada, testes automatizados passam, funcionalidades antigas preservadas, documentação completa, sem operações falsas.
