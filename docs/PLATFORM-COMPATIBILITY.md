# KeyPassXD — Matriz de Compatibilidade Multiplataforma

Data: 2026-12-16
Versão: 1.0.0
Status: Pré-release (Release Candidate pendente)

Legenda:
- ✅ Totalmente suportado — implementado e testado nesta plataforma
- ⚠️ Parcialmente suportado — implementado com limitações conhecidas
- ❌ Não suportado — não implementado nesta plataforma
- 🔧 Requer configuração adicional — funciona, mas precisa de setup do usuário
- 📋 Não testado — implementado mas não validado nesta plataforma

---

## 1. COFRES KDBX (core)

| Funcionalidade | Linux | Windows | macOS | Notas |
|----------------|-------|---------|-------|-------|
| Criar cofre KDBX | ✅ | ⚠️ | ⚠️ | Build apenas validado em Linux |
| Abrir cofre KDBX 3.x/4.x | ✅ | ⚠️ | ⚠️ | |
| Salvar cofre (gravação atômica) | ✅ | ⚠️ | ⚠️ | |
| Bloquear / desbloquear cofre | ✅ | ⚠️ | ⚠️ | |
| Fechar cofre | ✅ | ⚠️ | ⚠️ | |
| Recarregar cofre (vault_reload) | ✅ | ⚠️ | ⚠️ | |
| Detectar alteração externa (EXTERNAL_CHANGE) | ✅ | ⚠️ | ⚠️ | |
| Alterar credenciais (senha mestra / keyfile) | ✅ | ⚠️ | ⚠️ | |
| Backup pré-save (.bak automático) | ✅ | ⚠️ | ⚠️ | |
| Core dumps desligados (PR_SET_DUMPABLE) | ✅ | N/A | N/A | Linux apenas |

---

## 2. ENTRADAS E GRUPOS

| Funcionalidade | Linux | Windows | macOS | Notas |
|----------------|-------|---------|-------|-------|
| Criar / editar / excluir entrada | ✅ | ⚠️ | ⚠️ | |
| Duplicar entrada (inclui segredos crypto) | ✅ | ⚠️ | ⚠️ | |
| Mover entrada entre grupos | ✅ | ⚠️ | ⚠️ | |
| Criar / editar / excluir grupo | ✅ | ⚠️ | ⚠️ | |
| Favoritar entrada | ✅ | ⚠️ | ⚠️ | |
| Histórico com restauração | ✅ | ⚠️ | ⚠️ | |
| Anexos (limite 256 MiB) | ✅ | ⚠️ | ⚠️ | |
| Campos personalizados e protegidos | ✅ | ⚠️ | ⚠️ | |
| Carteiras crypto (frase / passphrase ocultas) | ✅ | ⚠️ | ⚠️ | |

---

## 3. PESQUISA E RELATÓRIOS

| Funcionalidade | Linux | Windows | macOS | Notas |
|----------------|-------|---------|-------|-------|
| Pesquisa por título/usuário/URL/tags/grupo | ✅ | ⚠️ | ⚠️ | |
| Operadores avançados (tag:, type:, fav:, has:totp, updated:) | ✅ | ⚠️ | ⚠️ | |
| Senhas não são pesquisadas por substring | ✅ | ⚠️ | ⚠️ | Segurança por design |
| Relatórios: senhas fracas | ✅ | ⚠️ | ⚠️ | |
| Relatórios: senhas repetidas/semelhantes | ✅ | ⚠️ | ⚠️ | |
| Relatórios: senhas antigas / expiradas | ✅ | ⚠️ | ⚠️ | |
| Relatórios: sem usuário / sem URL / sem senha | ✅ | ⚠️ | ⚠️ | |

---

## 4. GERADOR DE SENHAS E TOTP

| Funcionalidade | Linux | Windows | macOS | Notas |
|----------------|-------|---------|-------|-------|
| Senhas aleatórias (CSPRNG, getrandom) | ✅ | ⚠️ | ⚠️ | |
| Sem viés de módulo (amostragem por rejeição) | ✅ | ⚠️ | ⚠️ | |
| Passphrases (EFF Large Wordlist local) | ✅ | ⚠️ | ⚠️ | |
| Senhas pronunciáveis | ✅ | ⚠️ | ⚠️ | |
| Avaliação de força / entropia | ✅ | ⚠️ | ⚠️ | |
| TOTP (otpauth://, código ao vivo) | ✅ | ⚠️ | ⚠️ | |
| QR Code local (SVG, sem rede) | ✅ | ⚠️ | ⚠️ | |

---

## 5. SEGURANÇA DE SESSÃO E CLIPBOARD

| Funcionalidade | Linux | Windows | macOS | Notas |
|----------------|-------|---------|-------|-------|
| Bloqueio manual | ✅ | ⚠️ | ⚠️ | |
| Bloqueio automático (inatividade) | ✅ | ⚠️ | ⚠️ | 5 min padrão |
| Bloqueio ao minimizar | ✅ | ⚠️ | ⚠️ | Configurável |
| Bloqueio ao perder foco | ✅ | ⚠️ | ⚠️ | Configurável |
| Limpeza automática do clipboard (hash-registry) | ✅ | ⚠️ | ⚠️ | 15s padrão |
| Limpeza condicional (não apagar conteúdo alheio) | ✅ | ⚠️ | ⚠️ | |
| PIN rápido (keyring do SO) | ✅ | ⚠️ | ⚠️ | Opção, 5 erros exigem senha mestra |
| Zeroize de material de chave em memória | ✅ | ⚠️ | ⚠️ | |

---

## 6. INTEGRAÇÕES NATIVAS (FASE 1)

| Funcionalidade | Linux | Windows | macOS | Notas |
|----------------|-------|---------|-------|-------|
| SSH Agent (UNIX socket `SSH_AUTH_SOCK`) | ✅ | ⚠️ | ✅ | Windows sem socket compatível |
| OpenSSH Agent | ✅ | ⚠️ | ✅ | |
| Pageant (Windows) | N/A | ❌ | N/A | Não implementado |
| Secret Service (D-Bus, Linux) | ✅ | N/A | N/A | Linux apenas |
| YubiKey (HID/USB) | 🔧 | 🔧 | 🔧 | Requer udev rules no Linux |
| OnlyKey (HID/USB) | 🔧 | 🔧 | 🔧 | Requer udev rules no Linux |

---

## 7. AUTO-TYPE (FASE 2)

| Funcionalidade | Linux | Windows | macOS | Notas |
|----------------|-------|---------|-------|-------|
| Detecção de janela ativa | ✅ | ⚠️ | 📋 | Linux via X11/x11rb |
| Auto-Type via XTest | ✅ | ❌ | ❌ | Linux X11 apenas |
| Auto-Type Wayland | ❌ | N/A | N/A | Não suportado (limitação do protocolo) |
| Auto-Type Windows (SendInput) | N/A | ⚠️ | N/A | US-layout aproximado |
| Auto-Type macOS | N/A | N/A | 📋 | Não testado |
| Sequências personalizadas | ✅ | ⚠️ | 📋 | |
| Políticas por aplicativo | ✅ | ⚠️ | 📋 | |
| Histórico de execuções | ✅ | ⚠️ | 📋 | |

---

## 8. BACKUP, IMPORTAÇÃO E EXPORTAÇÃO

| Funcionalidade | Linux | Windows | macOS | Notas |
|----------------|-------|---------|-------|-------|
| Backup manual (.kdbx criptografado) | ✅ | ⚠️ | ⚠️ | |
| Backup automático agendado | ❌ | ❌ | ❌ | Config existe, scheduler não implementado |
| Restaurar backup (validado em memória) | ✅ | ⚠️ | ⚠️ | |
| Exportar KDBX | ✅ | ⚠️ | ⚠️ | |
| Exportar CSV (texto puro, aviso explícito) | ✅ | ⚠️ | ⚠️ | |
| Exportar XML (texto puro, aviso explícito) | ✅ | ⚠️ | ⚠️ | |
| Importar KDBX | ✅ | ⚠️ | ⚠️ | Limite 64 MiB |
| Importar CSV | ✅ | ⚠️ | ⚠️ | Limite 64 MiB |
| Importar XML | ✅ | ⚠️ | ⚠️ | Limite 64 MiB |
| Comparar bancos (sync_compare) | ✅ | ⚠️ | ⚠️ | Sem frontend |
| Mesclar com conflitos (sync_merge) | ✅ | ⚠️ | ⚠️ | Sem frontend |

---

## 9. COMMAND PALETTE (FASE 5)

| Funcionalidade | Linux | Windows | macOS | Notas |
|----------------|-------|---------|-------|-------|
| Overlay Ctrl+K | ✅ | ⚠️ | ⚠️ | Frontend-only, funciona em todas |
| Busca instantânea (histórico, ações, entradas) | ✅ | ⚠️ | ⚠️ | |
| Navegação por teclado (↑↓, Enter, Esc) | ✅ | ⚠️ | ⚠️ | |
| Histórico de comandos (sessão, sem segredos) | ✅ | ⚠️ | ⚠️ | |

---

## 10. DEKSTOP E INSTALAÇÃO

| Funcionalidade | Linux | Windows | macOS | Notas |
|----------------|-------|---------|-------|-------|
| AppImage | ✅ | N/A | N/A | Testado via build.sh |
| DEB / RPM | ❌ | N/A | N/A | Não configurado |
| Instalador NSIS / MSI | N/A | ❌ | N/A | Não configurado |
| DMG / APP | N/A | N/A | ❌ | Não configurado |
| Associação de arquivos .kdbx | ❌ | ❌ | ❌ | Não configurada |
| Bandeja do sistema (tray) | ✅ | 📋 | 📋 | Abrir/bloquear/sair |
| Instância única | ✅ | ⚠️ | ⚠️ | |
| Fechar janela para bandeja | ✅ | ⚠️ | ⚠️ | Configurável |
| Native Messaging (extensão navegador) | ❌ | ❌ | ❌ | Não configurado |
| Assinatura de código | ❌ | ❌ | ❌ | Não configurado |
| Notarização (macOS) | N/A | N/A | ❌ | Não configurado |

---

## 11. EXTENSÃO DO NAVEGADOR (CHROMIUM)

| Funcionalidade | Linux | Windows | macOS | Notas |
|----------------|-------|---------|-------|-------|
| Sidepanel (somente leitura) | ✅ | ⚠️ | ⚠️ | |
| Descriptografia local (WASM, kdbxweb) | ✅ | ⚠️ | ⚠️ | |
| Sem rede, sem host_permissions | ✅ | ✅ | ✅ | Verificado por scripts/offline-audit.sh |
| Coletar TOTP ao vivo | ✅ | ⚠️ | ⚠️ | |
| Bancos Twofish mostram erro explícito | ✅ | ⚠️ | ⚠️ | Abrir no app desktop |

---

## 12. LIMITAÇÕES CONHECIDAS POR PLATAFORMA

### Linux
- Auto-Type não funciona em Wayland (requer XDG Desktop Portal ou cooperação do compositor; não implementado por restrições de segurança do Wayland).
- YubiKey/OnlyKey requer regras udev para acesso HID/USB sem sudo.
- AppImage é o único formato de distribuição testado.

### Windows
- Nenhum instalador (NSIS/MSI) configurado.
- Auto-Type usa aproximação de layout US para keycodes; caracteres não-US podem falhar.
- OpenSSH Agent sem socket compatível neste build.
- Pageant não implementado.
- Secret Service não se aplica.

### macOS
- Build não testado (ambiente de desenvolvimento é Linux).
- Nenhuma assinatura de código (Developer ID) configurada.
- Nenhuma notarização configurada.
- Gatekeeper pode bloquear execução sem assinatura.
- Permissões de acessibilidade para Auto-Type não documentadas.
- DMG/APP não configurado.

---

## 13. RESUMO GERAL

| Categoria | Linux | Windows | macOS |
|-----------|-------|---------|-------|
| Cofres KDBX | ✅ Completo | ⚠️ Parcial | ⚠️ Parcial |
| Entradas/grupos | ✅ Completo | ⚠️ Parcial | ⚠️ Parcial |
| Pesquisa/relatórios | ✅ Completo | ⚠️ Parcial | ⚠️ Parcial |
| Gerador/TOTP | ✅ Completo | ⚠️ Parcial | ⚠️ Parcial |
| Segurança/clipboard | ✅ Completo | ⚠️ Parcial | ⚠️ Parcial |
| Integrações nativas | ✅ Completo | ⚠️ Parcial | ⚠️ Parcial |
| Auto-Type | ✅ X11 / ❌ Wayland | ⚠️ Parcial | 📋 Não testado |
| Backup/import/export | ✅ Completo | ⚠️ Parcial | ⚠️ Parcial |
| Command Palette | ✅ Completo | ⚠️ Parcial | ⚠️ Parcial |
| Desktop/instalação | ✅ AppImage | ❌ Nenhum | ❌ Nenhum |
| Extensão navegador | ✅ Completo | ⚠️ Parcial | ⚠️ Parcial |

**Nota:** Windows e macOS são marcados como "parcial" ou "não testado" porque o ambiente de build e validação é Linux. Os binários para essas plataformas exigem toolchains de cross-compilation ou runners de CI dedicados, que não estão configurados neste release.
