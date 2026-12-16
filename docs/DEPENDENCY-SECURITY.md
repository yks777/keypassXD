# DEPENDENCY-SECURITY.md

## Auditoria de Dependências — KeyPassXD

**Data:** 2026-12-16  
**Projeto:** KeyPassXD

---

## 1. DEPENDÊNCIAS RUST (Cargo)

### Crates diretas em src-tauri/Cargo.toml

| Crate | Versão | Uso | Obrigatório | Status |
|-------|--------|-----|-------------|--------|
| tauri | 2 | Framework desktop | Sim | Ativo, mantido |
| tauri-plugin-dialog | 2 | Diálogos de arquivo | Sim | Ativo |
| tauri-plugin-clipboard-manager | 2 | Área de transferência | Sim | Ativo |
| tauri-plugin-single-instance | 2 | Instância única | Sim | Ativo |
| tauri-plugin-global-shortcut | 2 | Atalhos globais (Auto-Type) | Não (opcional) | Ativo |
| argon2 | 0.5 | KDF para PIN rápido | Não (opcional) | Ativo |
| chacha20poly1305 | 0.10 | Cifra AEAD para PIN | Não (opcional) | Ativo |
| keyring | 3 | Cofre de chaves do SO | Não (opcional) | Ativo |
| libc | 0.2 | prctl (core dumps) | Sim | Ativo |
| serde / serde_json | 1 | Serialização | Sim | Ativo |
| keepass | 0.18 | Engine KDBX | Sim | Ativo |
| chrono | 0.4 | Datas/horas | Sim | **Não mantido** (aviso) |
| uuid | 1 | IDs de entradas/grupos | Sim | Ativo |
| getrandom | 0.3 | Números aleatórios | Sim | Ativo |
| zeroize | 1 | Limpeza de memória de segredos | Sim | Ativo |
| qrcode | 0.14 | QR codes (TOTP) | Sim | Ativo |
| base64 | 0.22 | Codificação base64 | Sim | Ativo |
| quick-xml | 0.41 | Parse XML (KeePass XML import) | Sim | Ativo |
| sha2 | 0.10 | SHA-256 (fingerprint, BIP39) | Sim | Ativo |
| zbus | 4 | Secret Service (Linux) | Não (opcional) | Ativo |
| ssh2 | 0.9 | SSH Agent | Não (opcional) | Ativo |
| hidapi | 1 | Hardware keys (YubiKey/OnlyKey) | Não (opcional) | Ativo |
| openssl | 0.10 | Chaves SSH (RSA/Ed25519) | Não (opcional) | Ativo |
| rsa | 0.10 | Geração de chaves SSH | Não (opcional) | **Corrigido** (era 0.9, vulnerável a Marvin Attack) |
| ed25519 | 2 | Chaves SSH Ed25519 | Não (opcional) | Ativo |
| signature | 2 | Assinaturas SSH | Não (opcional) | Ativo |
| rand | 0.8 | Números aleatórios (SSH) | Não (opcional) | Ativo |
| thiserror | 1 | Tratamento de erros | Sim | Ativo |
| futures | 0.3 | Async (Secret Service) | Não (opcional) | Ativo |
| x11rb | 0.13 | X11 (Auto-Type Linux) | Não (opcional) | Ativo |

### Avisos de "não mantido" (cargo audit)

As seguintes crates são reportadas como "não mantidas" pelo `cargo audit`, mas não possuem vulnerabilidades conhecidas:

| Crate | Motivo do aviso | Impacto | Mitigação |
|-------|-----------------|---------|-----------|
| chrono | Não mantido | Uso para datas/horas locais | Sem substituto direto equivalente; monitorar |
| zbus_names | Não mantido | Dependência de zbus (Secret Service) | Apenas se `secret-service` feature estiver ativa |
| zvariant | Não mantido | Dependência de zbus | Idem acima |
| zvariant_derive | Não mantido | Dependência de zbus | Idem acima |

### Vulnerabilidades corrigidas

| Crate | Versão anterior | Vulnerabilidade | Severidade | Correção |
|-------|----------------|-----------------|------------|----------|
| rsa | 0.9.10 | Marvin Attack (timing sidechannel na recuperação de chave RSA) | 5.9 (Média) | Atualizado para 0.10.0 |

---

## 2. DEPENDÊNCIAS FRONTEND (npm)

O frontend do KeyPassXD não utiliza dependências npm externas. Todo o código JavaScript é escrito manualmente (vanilla JS), sem frameworks, bundlers ou bibliotecas de terceiros.

- `npm audit`: 0 vulnerabilidades encontradas.
- Não há `package.json` com dependências de produção no frontend.
- O único `package.json` na raiz é para scripts de build do Tauri (devDependencies apenas).

---

## 3. POLÍTICA DE ATUALIZAÇÃO

- Dependências Rust são revisadas a cada release via `cargo audit`.
- Atualizações são aplicadas caso a caso, avaliando compatibilidade e regressões.
- Não são feitas atualizações indiscriminadas ("blind upgrade").
- Crates opcionais (funcionalidades atrás de feature flags) têm menor prioridade de atualização, já que não estão presentes em builds padrão.

---

## 4. SBOM (Software Bill of Materials)

Um SBOM pode ser gerado a partir do `Cargo.lock` para auditoria externa. Ainda não é gerado automaticamente em builds de release (item pendente).
