# KeyPassXD — Fase 1: Secret Service (Linux, D-Bus)

## Sumário

Implementa integração com o padrão **Secret Service** (freedesktop.org) via D-Bus no Linux, permitindo que aplicativos compatíveis solicitem credenciais armazenadas no KeyPassXD.

## Arquitetura

Módulo independente em `src-tauri/src/integrations/secret_service/`:

- `service.rs` — conexão D-Bus, registro do nome `org.freedesktop.secrets`, ciclo de vida.
- `collection.rs` — coleção mapeada ao cofre desbloqueado (itens, lock/unlock).
- `item.rs` — item de segredo (atributos, tipo de conteúdo, segredo sob demanda).
- `session.rs` — sessões temporárias de clientes D-Bus.
- `prompt.rs` — prompts de autorização pendentes.
- `permissions.rs` — controle de acesso por identidade real do cliente (bus name/uid).
- `errors.rs` — erros tipados.

## Collections

Uma coleção corresponde ao cofre desbloqueado. Permite listar, criar, pesquisar, remover itens, bloquear/desbloquear e consultar metadados. Não duplica o KDBX: este é a fonte principal dos dados.

## Tipos de credenciais

Login, senha, nome de usuário, URL, aplicação de origem, campos personalizados e segredos genéricos. Metadados preservam a identificação do aplicativo e serviço associado.

## Sessões e autorização

- Abertura/fechamento de sessão D-Bus.
- Sessões temporárias, revogadas ao bloquear o cofre.
- Prompts de autorização quando um app solicita segredo sem permissão prévia.
- A identidade real do cliente D-Bus (bus name + uid) é usada, não o nome do processo informado pelo cliente.

Configurações: exigir confirmação para cada acesso, permitir acesso automático a apps confiáveis, bloquear apps desconhecidos, permissões por aplicativo, revogar permissões, limpar autorizações ao bloquear o cofre.

## Comportamento offline

Funciona sem internet, exclusivamente via D-Bus local. Quando o cofre está bloqueado, credenciais protegidas não são entregues. Segredos não permanecem descriptografados permanentemente na memória do serviço.

## Comando Tauri

`secret_service_status`, `secret_service_start`, `secret_service_stop`, `secret_service_set_vault_locked`.

## Limitações

- Disponível apenas no Linux (D-Bus session bus).
- zbus 4 é assíncrono; a conexão D-Bus usa `futures::executor::block_on` a partir de comandos Tauri síncronos.
- O registro completo de objetos D-Bus (`org.freedesktop.Secret.Service`/`Collection`/`Item`) está como esqueleto; a camada de comandos Tauri e o estado estão funcionais.
