# KeyPassXD — Fase 1: Arquitetura de Segurança

## Princípios

- Local e offline por padrão; sem servidores, contas, nuvem, telemetria ou APIs externas obrigatórias.
- Banco KDBX como armazenamento principal.
- Princípio do menor privilégio; validação de entradas; proteção de memória.
- Tratamento de erros sem revelar segredos.
- Todas as operações locais; sem endpoints HTTP, portas de rede ou dependência de internet.

## Proteção de memória

- `Zeroizing<String>` para senha mestra (`KeyMaterial.password`).
- `Zeroizing<Vec<u8>>` para arquivo-chave.
- `Zeroizing<[u8;32]>` para chaves derivadas.
- `fill(0)` explícito após uso de buffers sensíveis.
- `prctl(PR_SET_DUMPABLE, 0)` no Linux (desabilita core dumps).
- DTOs (`EntrySummary`, `EntryDetail`) excluem senhas, OTP, segredos crypto e chaves SSH privadas.
- Segredos trafegam sob demanda apenas quando o usuário solicita.
- Chaves SSH privadas em campo protegido do KDBX; nunca em logs nem arquivos temporários.

## Controle de acesso

- Agente SSH: confirmação configurável antes de carregar, tempo de vida por chave, revogação imediata.
- Secret Service: permissões por identidade real do cliente D-Bus (bus name/uid), prompts de autorização, revogação ao bloquear cofre.
- Hardware keys: fator obrigatório não pode ser ignorado silenciosamente; remoção requer autenticação.
- Inicialização falha segura: se um módulo não estiver disponível, o app continua funcionando sem ele.

## Ciclo de vida do cofre

| Evento | Ação nas integrações |
|--------|----------------------|
| Abrir | Inicializar integrações habilitadas, detectar dispositivos/agentes |
| Desbloquear | Aplicar permissões, disponibilizar credenciais autorizadas |
| Bloquear | Descargar chaves SSH, bloquear coleções, revogar sessões, limpar buffers |
| Fechar | Encerrar conexões, descarregar chaves, liberar dispositivos |

## Dependências adicionais (Fase 1)

`zbus`, `ssh2`, `hidapi`, `openssl`, `rsa`, `ed25519`, `signature`, `rand`, `futures`, `thiserror` — todas opcionais, atrás da feature `phase-1`. Build sem a feature compila normalmente.

## O que não é feito

- Sem protocolo SSH proprietário.
- Sem protocolo Secret Service proprietário.
- Sem alteração silenciosa do formato KDBX.
- Sem mecanismo criptográfico próprio sem justificativa.
- Sem localStorage para segredos.
- Sem chaves privadas em configurações.
- Sem rede.
