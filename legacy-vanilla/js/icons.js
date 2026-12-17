/* Ícones Lucide incluídos localmente em src/assets/icons (licença ISC).
   Nenhum recurso é carregado da internet em tempo de execução. */

const FALLBACK = "key-round";

export function iconSrc(name) {
  return `assets/icons/${name || FALLBACK}.svg`;
}

export function icon(name, cls = "") {
  return `<img class="icon ${cls}" src="${iconSrc(name)}" alt="" draggable="false">`;
}

/* Logo do projeto (chave + impressão digital, branca sobre transparente).
   Não usa a classe .icon: já é branca e não deve receber o invert(1) global. */
export function logo() {
  return `<img class="logo-img" src="assets/logo.png" alt="KeyPassXD" draggable="false">`;
}
