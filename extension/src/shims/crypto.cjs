/* Shim do módulo `crypto` para o bundle browser do kdbxweb.
   No build web (KeeWeb), o externo `crypto` do UMD é o WebCrypto global
   (window.crypto, com .subtle/.getRandomValues) — é exatamente isso aqui.
   Usado apenas pelo esbuild (alias em build.mjs); nunca importado pelo
   código-fonte nem pelos testes Node. */
module.exports = globalThis.crypto;
