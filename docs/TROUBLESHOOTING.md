# KeyPassXD — TROUBLESHOOTING.md

Guia de resolução de problemas comuns.

**Versão:** 1.0.0

---

## 1. O APP NÃO ABRE

### Sintoma: AppImage não executa no Linux

**Causa provável:** faltam bibliotecas do sistema (WebKitGTK, GTK3, libsoup3).

**Solução:**
```bash
# Debian/Ubuntu
sudo apt install libwebkit2gtk-4.1-dev libgtk-3-dev libsoup-3.0-dev

# Arch/Manjaro
sudo pacman -S webkit2gtk-4.1 gtk3 libsoup3
```

Execute com `./KeyPassXD.AppImage` e veja a saída de erro se falhar.

### Sintoma: janela branca ou não carrega

**Causa:** problema de renderização WebView.

**Solução:** verifique se as bibliotecas WebKitGTK estão instaladas. No Wayland, tente definir `GDK_BACKEND=x11` antes de executar.

---

## 2. NÃO CONSEGUE ABRIR O COFRE

### Sintoma: "Senha incorreta ou arquivo-chave inválido"

**Causa:** senha mestra ou arquivo-chave errado.

**Solução:** confirme a senha mestra e selecione o arquivo-chave correto, se usado.

### Sintoma: "Arquivo inválido, corrompido ou em formato não suportado"

**Causa:** o `.kdbx` está corrompido ou é de versão não suportada.

**Solução:** restaure a partir de um backup. O KeyPassXD suporta KDBX 3.x e 4.x.

---

## 3. BLOQUEIO / DESBLOQUEIO

### Sintoma: cofre bloqueado sozinho

**Causa:** bloqueio automático por inatividade (padrão 5 min), minimizar ou perder foco.

**Solução:** desbloqueie com a senha mestra. Ajuste ou desative em Configurações > Segurança.

### Sintoma: PIN rápido não funciona após 5 erros

**Causa:** após 5 tentativas falhas, o PIN é invalido e exige a senha mestra.

**Solução:** informe a senha mestra para redefinir o estado do PIN rápido.

---

## 4. ÁREA DE TRANSFERÊNCIA

### Sintoma: senha copiada não é limpa após 15s

**Causa:** o conteúdo da área de transferência mudou entre-temps (você copiou algo de outro app). O KeyPassXD só limpa se o conteúdo ainda for o que foi copiado.

**Solução:** use o Security Center > "Limpar área de transferência" para limpar forçadamente.

---

## 5. ALTERAÇÃO EXTERNA

### Sintoma: "O cofre mudou em disco" ao salvar

**Causa:** outro programa (ou você mesmo) modificou o `.kdbx` fora do KeyPassXD.

**Solução:** escolha:
- **Salvar cópia e recarregar** — salva suas alterações em um novo arquivo e recarrega do disco.
- **Recarregar do disco** — descarta alterações não salvas e carrega o estado do disco.
- **Decidir depois** — continua sem alterar nada.

---

## 6. BACKUP / RESTAURAÇÃO

### Sintoma: restauração falha com "Nada foi alterado"

**Causa:** o arquivo de backup está corrompido ou não é um KDBX válido.

**Solução:** use outro backup. O cofre atual não é modificado quando a validação falha.

### Sintoma: backup automático não ocorre

**Causa:** o scheduler de backup automático ainda não está implementado (configurações existem, agendamento pendente).

**Solução:** use backup manual na página Backup.

---

## 7. AUTO-TYPE

### Sintoma: Auto-Type não digita nada (Linux Wayland)

**Causa:** Wayland não permite acesso a janelas de outros aplicativos sem cooperação do compositor/XDG Desktop Portal.

**Solução:** use X11 em vez de Wayland, ou digite manualmente.

### Sintoma: caracteres especiais não digitam corretamente (Windows)

**Causa:** mapeamento de keycodes usa layout US aproximado.

**Solução:** use caracteres ASCII ou ajuste a sequência manualmente.

---

## 8. EXTENSÃO DO NAVEGADOR

### Sintoma: extensão não vê os cofres

**Causa:** a extensão lê cofres da mesma pasta `keypassxd/` do app desktop.

**Solução:** confirme que o app desktop foi executado pelo menos uma vez e que a pasta de cofres está configurada.

### Sintoma: bancos Twofish mostram erro

**Causa:** a extensão (kdbxweb) não suporta a cifra Twofish.

**Solução:** abra o cofre no app desktop (que suporta Twofish).

---

## 9. BUILD

### Sintoma: `cargo build` falha com erro de linkagem (WebKit/GTK)

**Causa:** cabeçalhos de desenvolvimento do WebKitGTK/GTK não instalados.

**Solução:** instale os pacotes `-dev` listados em `docs/BUILD.md`.

### Sintoma: `tauri build` falha

**Causa:** Node.js/npm ou Tauri CLI não instalados.

**Solução:** `npm install` no diretório raiz, depois rode o build novamente.

---

## 10. AINDA NÃO RESOLVEU?

Abra uma issue no repositório com:
- Sistema operacional e versão.
- Versão do KeyPassXD.
- Passos para reproduzir.
- Mensagem de erro completa (se houver).
- Logs de diagnóstico (Security Center > Diagnóstico — sem segredos).
