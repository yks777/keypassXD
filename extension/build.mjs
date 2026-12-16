/* Build da extensão: bundle com esbuild (só empacotamento; o código é
   vanilla) e monta dist/chromium (+ zip). Escopo atual: Chromium. */
import { build } from 'esbuild';
import {
  cpSync,
  existsSync,
  mkdirSync,
  readFileSync,
  readdirSync,
  rmSync,
  statSync,
  writeFileSync,
} from 'node:fs';
import { deflateRawSync } from 'node:zlib';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const root = path.dirname(fileURLToPath(import.meta.url));
const pkg = JSON.parse(readFileSync(path.join(root, 'package.json'), 'utf8'));

/* ZIP mínimo (deflate) sem depender do binário `zip` do sistema. */
let crcTableCache = null;

function crc32(buf) {
  if (!crcTableCache) {
    crcTableCache = new Int32Array(256);
    for (let n = 0; n < 256; n++) {
      let c = n;
      for (let k = 0; k < 8; k++) c = c & 1 ? 0xedb88320 ^ (c >>> 1) : c >>> 1;
      crcTableCache[n] = c;
    }
  }
  let c = 0xffffffff;
  for (const b of buf) c = (c >>> 8) ^ crcTableCache[(c ^ b) & 0xff];
  return (c ^ 0xffffffff) >>> 0;
}

function zipDirectory(dir) {
  const files = [];
  (function walk(current, prefix) {
    for (const name of readdirSync(current).sort()) {
      const full = path.join(current, name);
      const rel = prefix ? `${prefix}/${name}` : name;
      if (statSync(full).isDirectory()) walk(full, rel);
      else files.push({ rel, full });
    }
  })(dir, '');

  const localChunks = [];
  const centrals = [];
  let offset = 0;
  for (const { rel, full } of files) {
    const data = readFileSync(full);
    const compressed = deflateRawSync(data, { level: 9 });
    const crc = crc32(data);
    const nameBuf = Buffer.from(rel, 'utf8');

    const local = Buffer.alloc(30);
    local.writeUInt32LE(0x04034b50, 0);
    local.writeUInt16LE(20, 4);
    local.writeUInt16LE(0x0800, 6); // UTF-8 filename flag
    local.writeUInt16LE(8, 8); // deflate
    local.writeUInt32LE(crc, 14);
    local.writeUInt32LE(compressed.length, 18);
    local.writeUInt32LE(data.length, 22);
    local.writeUInt16LE(nameBuf.length, 26);
    localChunks.push(local, nameBuf, compressed);

    const central = Buffer.alloc(46);
    central.writeUInt32LE(0x02014b50, 0);
    central.writeUInt16LE(20, 4);
    central.writeUInt16LE(20, 6);
    central.writeUInt16LE(0x0800, 8);
    central.writeUInt16LE(8, 10);
    central.writeUInt32LE(crc, 16);
    central.writeUInt32LE(compressed.length, 20);
    central.writeUInt32LE(data.length, 24);
    central.writeUInt16LE(nameBuf.length, 28);
    central.writeUInt32LE(offset, 42);
    centrals.push(central, nameBuf);

    offset += local.length + nameBuf.length + compressed.length;
  }

  const centralBuf = Buffer.concat(centrals);
  const end = Buffer.alloc(22);
  end.writeUInt32LE(0x06054b50, 0);
  end.writeUInt16LE(files.length, 8);
  end.writeUInt16LE(files.length, 10);
  end.writeUInt32LE(centralBuf.length, 12);
  end.writeUInt32LE(offset, 16);
  return Buffer.concat([...localChunks, centralBuf, end]);
}

const targets = ['chromium'];

for (const target of targets) {
  const out = path.join(root, 'dist', target);
  rmSync(out, { recursive: true, force: true });
  mkdirSync(out, { recursive: true });

  for (const [entry, outfile] of [
    ['src/ui.js', 'panel.bundle.js'],
    ['src/background.js', 'background.bundle.js'],
  ]) {
    await build({
      entryPoints: [path.join(root, entry)],
      bundle: true,
      platform: 'browser',
      // O UMD do kdbxweb pede o módulo node `crypto`; no navegador quem
      // supre esse externo é o WebCrypto global (ver src/shims/crypto.cjs).
      alias: { crypto: path.join(root, 'src/shims/crypto.cjs') },
      format: 'iife',
      target: ['es2022'],
      outfile: path.join(out, outfile),
      minify: false,
    });
  }

  cpSync(path.join(root, 'src/panel.html'), path.join(out, 'panel.html'));
  cpSync(path.join(root, 'src/panel.css'), path.join(out, 'panel.css'));
  cpSync(path.join(root, 'icons'), path.join(out, 'icons'), { recursive: true });

  const manifest = readFileSync(path.join(root, 'manifests', `${target}.json`), 'utf8').replaceAll(
    '__VERSION__',
    pkg.version,
  );
  JSON.parse(manifest); // valida o JSON gerado
  writeFileSync(path.join(out, 'manifest.json'), manifest);

  // Licenças das dependências empacotadas.
  for (const [dep, dest] of [
    ['kdbxweb', 'LICENSE-kdbxweb.txt'],
    ['argon2-browser', 'LICENSE-argon2-browser.txt'],
  ]) {
    const lic = path.join(root, 'node_modules', dep, 'LICENSE');
    if (existsSync(lic)) cpSync(lic, path.join(out, dest));
  }
  const notice = [
    'KeyPassXD — extensão de navegador',
    `versão ${pkg.version}`,
    '',
    'Licenças de terceiros incluídas nos arquivos LICENSE-*.txt desta pasta:',
    '- kdbxweb (leitura KDBX em JS): MIT',
    '- argon2-browser (Argon2 em WASM): MIT',
    '',
    'A extensão é somente leitura e não acessa a rede.',
    '',
  ].join('\n');
  writeFileSync(path.join(out, 'THIRD-PARTY-NOTICES.txt'), notice);

  console.log(`built dist/${target}`);

  const zipPath = path.join(root, 'dist', `keypassxd-extension-${target}.zip`);
  rmSync(zipPath, { force: true });
  writeFileSync(zipPath, zipDirectory(out));
  console.log(`built dist/keypassxd-extension-${target}.zip`);

  // Cópia carregável direto na raiz de extension/: permite "Carregar sem
  // compactação" escolhendo a pasta extension/ (sem precisar achar dist/).
  for (const name of ['manifest.json', 'panel.html', 'panel.css', 'panel.bundle.js', 'background.bundle.js']) {
    cpSync(path.join(out, name), path.join(root, name));
  }
  cpSync(path.join(out, 'icons'), path.join(root, 'icons'), { recursive: true });
  console.log('built extension/ (loadable unpacked from this folder)');
}
