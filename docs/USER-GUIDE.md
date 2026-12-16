# KeyPassXD — Guia do Usuário

**Versão:** 1.0.0  
**Filosofia:** 100% local, offline, sem contas, sem servidor, sem telemetria.

---

## 1. TELA INICIAL

Na primeira execução, você escolhe a pasta onde os cofres (`.kdbx`) ficarão. O KeyPassXD cria uma subpasta `keypassxd/` dentro dela.

Em execuções seguintes, você vê:
- **Boas-vindas** — se não houver cofres na pasta.
- **Abrir cofre** — lista dos `.kdbx` disponíveis; selecione um para abrir.
- **Cofre bloqueado** — se o último cofre estiver bloqueado, informe a senha mestra.

---

## 2. COFRES

### Criar cofre

Informe nome, senha mestra forte e (opcional) arquivo-chave. Escolha KDF (Argon2id recomendado) e cifra (AES-256 recomendado). Salve o arquivo `.kdbx` na pasta de cofres.

### Abrir cofre

Selecione o arquivo `.kdbx` e informe senha mestra e/ou arquivo-chave. Bancos KDBX 3.x são convertidos para 4.x ao salvar.

### Bloquear / desbloquear

- **Bloquear** — descarta o banco descriptografado da memória; exige senha mestra para reabrir.
- **Fechar** — remove a sessão completamente.
- **Bloqueio automático** — após N minutos de inatividade (padrão: 5 min), ao minimizar ou perder o foco (configurável).

---

## 3. ENTRADAS

### Criar entrada

Título, usuário, senha, URL, notas, tags, tipo de credencial (login, cartão, e-mail, servidor, Wi-Fi, licença, documento, SSH, carteira crypto, outro), campos personalizados, campos protegidos (ocultos no resumo), anexos, TOTP.

### Editar / duplicar / excluir

Use o painel de detalhes ou os botões na lista. A exclusão move para a lixeira (restaurável pelo histórico).

### Favoritar

Marque entradas como favoritas para acesso rápido (filtro "Favoritas" na lista).

### Senha e segredos

- Senhas nunca aparecem no resumo da lista.
- No painel de detalhes, senhas aparecem como `••••••••••••` até serem reveladas sob demanda.
- Revelações são ocultadas automaticamente após 15 segundos.
- Frase de recuperação e passphrase de carteira crypto nunca aparecem no JSON do detalhe.

---

## 4. GRUPOS

Crie grupos hierárquicos para organizar entradas. Mova entradas entre grupos. Duplicar e excluir grupos (com confirmação).

---

## 5. GERADOR DE SENHAS

- **Aleatória** — CSPRNG do sistema operacional, sem viés de módulo. Classes: minúsculas, maiúsculas, dígitos, símbolos.
- **Pronunciável** — sílabas fáceis de lembrar.
- **Passphrase** — palavras da EFF Large Wordlist local, separadas por caractere escolhido.
- **Avaliação de força** — pontuação e entropia estimadas localmente.

---

## 6. TOTP (2FA)

Adicione um segredo `otpauth://` a uma entrada. O código de 6 dígitos é calculado localmente, atualizado a cada 30 segundos. QR Code local para configurar no app autenticador.

---

## 7. BACKUP E RESTAURAÇÃO

### Backup manual

Crie uma cópia criptografada do cofre `.kdbx`. O histórico de backups fica nas configurações.

### Backup automático

Antes de salvar, uma cópia `.bak` pode ser guardada (configurável). Backup automático agendado ainda não implementado (configurações existem, scheduler pendente).

### Restaurar

Selecione um backup do histórico. O backup é validado em memória antes de gravar sobre o cofre atual. Restauração com senha incorreta não altera o arquivo.

---

## 8. PESQUISA

Busca por texto livre no título, usuário, URL, notas, tags, grupo e tipo. Operadores avançados:
- `tag:trabalho` — apenas entradas com essa tag
- `type:login` — apenas entradas desse tipo
- `fav:true` — apenas favoritas
- `has:totp` — apenas entradas com TOTP
- `updated:>2026-01-01` — modificadas após a data

Senhas nunca são pesquisadas por substring (segurança por design).

---

## 9. RELATÓRIOS

Análise local de saúde do cofre:
- Senhas fracas (baixa entropia)
- Senhas repetidas (mesma senha em várias entradas)
- Senhas antigas (sem alteração há >1 ano)
- Entradas expiradas
- Sem usuário / sem URL / sem senha

Nenhum dado é enviado a terceiros.

---

## 10. SECURITY CENTER

- Status de segurança dos cofres (bloqueados/desbloqueados).
- Eventos de sessão (desbloquear, bloquear, fechar, auto-lock, acesso a segredo).
- Bloquear todos os cofres de uma vez.
- Limpar área de transferência.
- Status do bloqueio automático.

---

## 11. CLIPBOARD

Ao copiar uma senha, ela fica na área de transferência por 15 segundos (padrão) e é limpa automaticamente **apenas se o conteúdo não mudou** (evita apagar algo que você copiou de outro app entre-temps).

---

## 12. PIN RÁPIDO (OPCIONAL)

Proteja o desbloqueio rápido com um PIN armazenado no keyring do sistema (Secret Service no Linux). Após 5 erros, é exigida a senha mestra. Desligado por padrão.

---

## 13. EXTENSÃO DO NAVEGADOR

Extensão Chromium (somente leitura) na pasta `extension/`. Sidepanel que acessa cofres locais sem rede. Descriptografia JS/WASM local. Consulte `extension/README.md`.

---

## 14. SEGURANÇA

- Nenhuma senha é enviada pela rede.
- Sem telemetria, sem analytics, sem servidores.
- Core dumps desligados no Linux.
- Gravação atômica (nunca corrompe o arquivo em caso de interrupção).
- Detecção de alteração externa (recusa salvar se o `.kdbx` mudou em disco).
