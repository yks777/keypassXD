/* Páginas Ajuda e Sobre (informações do KeyPassXD). */

import { invoke, escapeHtml } from "./api.js";
import { icon, logo } from "./icons.js";

const SHORTCUTS = [
  ["Ctrl + N", "Nova entrada"],
  ["Ctrl + Shift + N", "Novo grupo"],
  ["Ctrl + F", "Pesquisa global"],
  ["Ctrl + G", "Gerador de senhas"],
  ["Ctrl + S", "Salvar cofre agora"],
  ["Ctrl + O", "Abrir cofre (na tela inicial)"],
  ["Ctrl + E", "Página de backup"],
  ["Ctrl + B", "Bloquear cofre"],
  ["Esc", "Fechar modal / cancelar"],
];

const FAQS = [
  {
    q: "O KeyPassXD funciona sem internet?",
    a: "Sim, completamente. O aplicativo não faz nenhuma requisição de rede: não há servidor, conta, telemetria, CDN, fontes remotas nem verificação online de atualizações. Você pode desativar a conexão e usar todas as funções — criar e abrir cofres, gerar senhas, TOTP, backups e importações.",
  },
  {
    q: "Posso abrir um banco criado no KeePassXC?",
    a: "Sim. O KeyPassXD lê e escreve o formato KDBX (3.x e 4.x) com senha mestra e/ou arquivo-chave, Argon2d, Argon2id, AES-KDF, AES-256, ChaCha20 e Twofish, além de grupos, anexos, histórico, campos personalizados e TOTP. Bancos KDBX 3.x são convertidos para KDBX 4.x ao salvar.",
  },
  {
    q: "Esqueci minha senha mestra. É possível recuperar?",
    a: "Não. Por segurança, a senha mestra nunca é armazenada nem transmitida: sem ela (e sem o arquivo-chave, se você o utilizou) o cofre não pode ser descriptografado por ninguém. Mantenha backups dos seus arquivos .kdbx e, se usar arquivo-chave, uma cópia dele em local seguro.",
  },
  {
    q: "O que acontece se o computador desligar durante o salvamento?",
    a: "O salvamento é atômico: o novo conteúdo é gravado em arquivo temporário no mesmo diretório, sincronizado em disco e só então substitui o arquivo do cofre. Se houver interrupção no meio, o arquivo anterior permanece íntegro. Com a opção ativa, uma cópia .bak do estado anterior é mantida ao lado do cofre.",
  },
  {
    q: "Como funciona o TOTP (2FA)?",
    a: "Na entrada desejada, use a seção TOTP do painel de detalhes: cole o segredo Base32 ou a URL otpauth:// fornecida pelo serviço. O código, o temporizador e o QR Code são gerados localmente e o segredo fica protegido dentro do cofre, no mesmo formato usado pelo KeePassXC.",
  },
  {
    q: "O KeyPassXD se integra ao navegador ou tem SSH Agent?",
    a: "Parcialmente: a extensão para Chromium (pasta `extension/`) acessa os cofres em modo somente leitura — popup/sidepanel, busca, copiar senha e TOTP — sem precisar abrir o aplicativo. Autofill, SSH Agent e Secret Service do FreeDesktop ainda não existem.",
  },
  {
    q: "Exportar CSV/XML é seguro?",
    a: "Esses formatos guardam senhas em texto puro. O KeyPassXD exige confirmação explícita (com caixa de ciência) antes de exportar. Prefira backups KDBX criptografados e, se exportar CSV/XML, apague o arquivo assim que terminar.",
  },
];

export async function renderHelp(container) {
  container.innerHTML = `
    <div class="content-inner">
      <div class="page-head">
        <div>
          <h1 class="page-title">Ajuda</h1>
          <p class="page-sub">Guia rápido de uso do KeyPassXD.</p>
        </div>
      </div>

      <h2 class="section-title">${icon("sparkles", "sm")} Primeiros passos</h2>
      <div class="help-grid">
        <div class="card feature-card"><h3>${icon("database", "sm")} 1. Crie ou abra um cofre</h3><p>Na tela inicial, crie um novo arquivo .kdbx com senha mestra (e arquivo-chave opcional) ou abra um banco existente do KeePassXC.</p></div>
        <div class="card feature-card"><h3>${icon("key-round", "sm")} 2. Organize em grupos</h3><p>Crie grupos e subgrupos (ex.: Pessoal, Trabalho) e cadastre entradas com usuário, senha, URL, tags, campos extras e anexos.</p></div>
        <div class="card feature-card"><h3>${icon("timer", "sm")} 3. Ative o 2FA (TOTP)</h3><p>Em cada entrada, adicione o segredo TOTP em otpauth://. Os códigos ficam no painel de detalhes, com temporizador e QR Code.</p></div>
      </div>

      <h2 class="section-title">${icon("keyboard", "sm")} Atalhos de teclado</h2>
      <div class="card">
        ${SHORTCUTS.map(([keys, desc]) => `<div class="shortcut-row"><span>${escapeHtml(desc)}</span><span class="kbd">${escapeHtml(keys)}</span></div>`).join("")}
      </div>

      <h2 class="section-title">${icon("circle-help", "sm")} Perguntas frequentes</h2>
      <div class="faq-stack">
        ${FAQS.map((f, i) => `
          <div class="faq-item card card--compact" data-faq="${i}">
            <button class="faq-head">${icon("chevron-right", "sm")} ${escapeHtml(f.q)}</button>
            <div class="faq-body">${escapeHtml(f.a)}</div>
          </div>`).join("")}
      </div>
    </div>`;

  container.querySelectorAll(".faq-item .faq-head").forEach((btn) =>
    btn.addEventListener("click", () => btn.closest(".faq-item")?.classList.toggle("open"))
  );
}

export async function renderAbout(container) {
  let info = null;
  try {
    info = await invoke("get_app_info");
  } catch {}
  container.innerHTML = `
    <div class="content-inner">
      <div class="welcome-hero" style="text-align:left;padding-top:8px">
        <div class="row">
          <span class="welcome-logo" style="margin:0;width:64px;height:64px">${logo()}</span>
          <div>
            <h1 style="font-size:26px">KeyPassXD ${escapeHtml(info?.version || "")}</h1>
            <p class="muted">Gerenciador de senhas desktop, 100% local e offline, compatível com KDBX.</p>
          </div>
        </div>
      </div>
      <div class="grid-2">
        <div class="card">
          <h2 class="section-title" style="margin-top:0">${icon("info", "sm")} Sobre esta versão</h2>
          <table class="table">
            <tbody>
              <tr><td class="muted">Motor KDBX</td><td>${escapeHtml(info?.engine || "keepass-rs")}</td></tr>
              <tr><td class="muted">Formato de escrita</td><td>${escapeHtml(info?.kdbx_target_version || "KDBX 4.x")}</td></tr>
              <tr><td class="muted">Plataforma</td><td>${escapeHtml(info?.platform || "linux")} · ${escapeHtml(info?.arch || "")}</td></tr>
              <tr><td class="muted">Interface</td><td>Tauri 2 (WebView local) + Rust</td></tr>
              <tr><td class="muted">Rede</td><td>Nenhuma — CSP sem origens externas</td></tr>
            </tbody>
          </table>
        </div>
        <div class="card">
          <h2 class="section-title" style="margin-top:0">${icon("scroll-text", "sm")} Créditos e licenças</h2>
          <p class="small muted" style="line-height:1.7">
            Formato KDBX e comportamento de referência: KeePass / KeePassXC (GPLv3).<br>
            Crate <span class="mono">keepass</span> (keepass-rs): MIT.<br>
            Ícones Lucide: ISC. Fontes Inter e JetBrains Mono: SIL OFL 1.1.<br>
            Lista de palavras EFF: CC-BY 3.0.<br>
            Tauri e dependências: MIT/Apache-2.0.<br>
            KeyPassXD: GPL-3.0-or-later.
          </p>
        </div>
      </div>
      <div class="card" style="margin-top:16px">
        <h2 class="section-title" style="margin-top:0">${icon("list-checks", "sm")} Matriz rápida de compatibilidade</h2>
        <table class="table">
          <thead><tr><th>Recurso</th><th>Status</th></tr></thead>
          <tbody>
            <tr><td>Leitura KDBX 3.x / 4.x (KeePassXC), senha e arquivo-chave</td><td><span class="badge solid">Implementado</span></td></tr>
            <tr><td>Escrita KDBX 4.x (AES-256, ChaCha20, Twofish; Argon2d/Argon2id/AES-KDF)</td><td><span class="badge solid">Implementado</span></td></tr>
            <tr><td>Entradas, grupos hierárquicos, tags, favoritos, anexos, histórico</td><td><span class="badge solid">Implementado</span></td></tr>
            <tr><td>Gerador CSPRNG, passphrases, TOTP + QR Code local</td><td><span class="badge solid">Implementado</span></td></tr>
            <tr><td>Backup/restore, importar/exportar KDBX, CSV e XML</td><td><span class="badge solid">Implementado</span></td></tr>
            <tr><td>Bandeja (tray) + instância única, fechar para a bandeja, PIN rápido opt-in via keyring do SO, tema claro/escuro/sistema, folha de emergência, busca avançada (<span class="mono">tag:</span>, <span class="mono">type:</span>, <span class="mono">updated:</span>), benchmark/troca de KDF, proteção anti-sobrescrita com recarga</td><td><span class="badge solid">Implementado</span></td></tr>
            <tr><td>Auto-Type, SSH Agent, Secret Service, YubiKey, merge automático de cofres</td><td><span class="badge">Planejado (módulos independentes)</span></td></tr>
          </tbody>
        </table>
      </div>
    </div>`;
}
