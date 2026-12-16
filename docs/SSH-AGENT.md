# KeyPassXD — Fase 1: SSH Agent

## Sumário

O módulo de **SSH Agent Integration** permite que o KeyPassXD armazene chaves privadas SSH dentro do cofre KDBX e disponibilize essas chaves a programas que utilizam agentes SSH (OpenSSH `ssh-agent`), sem armazenar chaves privadas em arquivos desprotegidos.

## Armazenamento

Cada chave SSH é uma entrada do tipo `ssh` no cofre KDBX, com os seguintes campos:

| Campo | Proteção | Descrição |
|-------|----------|-----------|
| Título | não | Nome da chave |
| Descrição | custom data | Descrição livre |
| Chave privada | campo protegido (KDBX) | Material privado, cifrado no banco |
| Chave pública | campo protegido | Parte pública |
| Fingerprint | custom data | SHA-256 da chave pública (`SHA256:...`) |
| Algoritmo | custom data | `ed25519`, `rsa`, `ecdsa` |
| Comentário | custom data | Comentário da chave |
| Expiração | custom data | Data opcional |
| Auto-carga | custom data | Carregar após desbloqueio |
| Tempo de vida | custom data | Segundos de validade após carga |
| Criação | custom data | Data/hora de criação |

A chave privada nunca é exposta ao resumo da interface nem a logs, e só é lida do banco sob demanda explícita.

## Algoritmos suportados

- Ed25519
- RSA (3072 bits por padrão)
- ECDSA (prime256v1) — geração; leitura via OpenSSL

## Importação

Fluxo: selecionar arquivo → detectar formato (OpenSSH, PKCS#8, PKCS#1) → solicitar passphrase (se necessário) → validar → derivar chave pública → calcular fingerprint → prévia → confirmação → armazenar no KDBX.

Formatos detectados: `ssh-ed25519`, `ssh-rsa`, `ecdsa-sha2-`, `-----BEGIN OPENSSH PRIVATE KEY-----`, `-----BEGIN PRIVATE KEY-----`, `-----BEGIN RSA PRIVATE KEY-----`, `-----BEGIN EC PRIVATE KEY-----`.

## Geração

O gerador oferece seleção de algoritmo (`ed25519`, `rsa`, `ecdsa`), tamanho de chave (RSA), comentário e passphrase opcional. Exibe a chave pública para exportação.

## Integração com agente SSH

O cliente implementa o protocolo OpenSSH Agent sobre UNIX socket (`SSH_AUTH_SOCK`) no Linux/macOS:

- `SSH_AGENTC_REQUEST_IDENTITIES` → listar identidades
- `SSH_AGENTC_ADD_IDENTITY` → carregar chave
- `SSH_AGENTC_REMOVE_IDENTITY` → descarregar chave
- `SSH_AGENTC_REMOVE_ALL_IDENTITIES` → descarregar todas
- `SSH_AGENTC_SIGN_REQUEST` → assinar desafio (esqueleto)

Windows (OpenSSH Agent / Pageant) é detectado como indisponível neste build sem socket compatível.

## Comando Tauri

`ssh_status`, `ssh_enable`, `ssh_disable`, `ssh_list_agent_identities`, `ssh_import_key`, `ssh_generate_key`, `ssh_load_key`, `ssh_unload_key`, `ssh_unload_all`, `ssh_policy_get`, `ssh_policy_set`.

## Ciclo de vida

- Ao desbloquear o cofre: inicializa integração SSH se habilitada.
- Ao bloquear o cofre: descarrega chaves conforme política e limpa estado.
- Ao fechar o aplicativo: encerra conexão com o agente.

## Segurança

- Chave privada cifrada no KDBX (mesmo campo protegido de senhas).
- Nunca gravada em logs nem arquivos temporários.
- Buffers autozera (`Zeroizing`).
- Sem carregamento permanente por padrão.
- Confirmação configurável antes de carregar.

## Limitações

- Confirmação por uso individual (assinatura) depende do agente do sistema; não é garantida por todos os agentes.
- Windows: OpenSSH Agent/Pageant sem socket compatível não é suportado neste build.
- A assinatura via agente (`sign`) está como esqueleto; a listagem e carga/descarga funcionam sobre UNIX socket.
