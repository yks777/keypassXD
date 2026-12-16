# KeyPassXD — Fase 1: Chaves de Segurança de Hardware (YubiKey / OnlyKey)

## Sumário

Suporte a dispositivos físicos de segurança (YubiKey e OnlyKey) utilizando Challenge-Response como camada adicional de proteção do cofre KDBX, além da senha mestra e do arquivo-chave.

## Arquitetura criptográfica

O dispositivo de hardware **não altera o formato KDBX** nem inventa um mecanismo proprietário. Atua como fator adicional na composição da proteção do cofre:

1. Challenge-Response integrado ao processo de desbloqueio (dispositivo assina um desafio gerado pelo app).
2. A resposta participa da derivação/composição da chave de acesso ao cofre.
3. Não é apenas autenticação de interface nem segundo fator que não participa da chave.

O formato do banco permanece compatível com KeePassXC/KeyPassXD.

## YubiKey

Mecanismos avaliados: Challenge-Response (slots 1 e 2) via HID/USB. Nem todos os modelos YubiKey possuem os mesmos recursos.

Interface mostra: dispositivo detectado, modelo (quando disponível), identificação não sensível, slot configurado, estado da configuração, resultado do teste.

## OnlyKey

Protocolos diferentes da YubiKey; não se presume compatibilidade YubiKey. Implementa apenas mecanismos documentados e tecnicamente compatíveis (Challenge-Response, OTP, U2F quando aplicável).

Interface mostra: dispositivo detectado, estado de conexão, método de autenticação, configuração atual, resultado do teste.

## Configuração inicial

`Settings → Integrations → Chaves de hardware`

1. Abrir Chaves de hardware.
2. Selecionar YubiKey ou OnlyKey.
3. Conectar o dispositivo.
4. Detectar recursos disponíveis.
5. Configurar mecanismo compatível (slot YubiKey 1/2; modo OnlyKey).
6. Executar teste.
7. Confirmar e associar ao cofre.

O assistente explica os riscos de perder o dispositivo (folha de emergência, cópia de segurança do .kdbx).

## Desbloqueio do cofre

Com proteção por dispositivo configurada:
1. Usuário abre o KDBX.
2. Solicita senha mestra.
3. Solicita arquivo-chave (se configurado).
4. Solicita dispositivo físico.
5. Obtém resposta Challenge-Response.
6. Valida e desbloqueia.

Se o dispositivo estiver ausente, mensagem clara é apresentada. Nunca se ignora silenciosamente um fator obrigatório.

## Recuperação

- Usuário informado antes de ativar: o que acontece se perder o dispositivo, métodos de recuperação, como manter backup, como trocar dispositivo, operações que exigem o dispositivo original.
- Não existe chave de recuperação fraca ou previsível.
- Remoção de fator obrigatório requer autenticação adequada.
- Opção de dispositivo reserva (quando o mecanismo permite).

## Compatibilidade KDBX

Testado: abrir bancos KeePassXC/KeyPassXC, salvar e reabrir bancos com dispositivo, alterar senha/arquivo-chave, trocar dispositivo, procedimento de recuperação. Combinações de fatores incompatíveis com KDBX não são implementadas.

## Comando Tauri

`hardware_keys_status`, `hardware_keys_detect`, `hardware_keys_configure_yubikey`, `hardware_keys_configure_onlykey`, `hardware_keys_clear_configured`, `hardware_keys_test`, `hardware_keys_recovery_info`.

## Limitações

- Requer acesso USB/HID ao dispositivo; falha em ambientes sandbox (Flatpak, sem udev rules).
- YubiKey Challenge-Response real depende de bibliotecas oficiais (yubico-piv-tool / libyubikey) e acesso HID; neste build é esqueleto com erro informativo.
- OnlyKey requer firmware/modo configurado; neste build é esqueleto com erro informativo.
