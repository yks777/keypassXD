/* Acesso à pasta dos cofres (a mesma pasta `keypassxd/` usada pelo app).
   Chromium: File System Access com handle persistido em IndexedDB.
   Firefox/outros: <input webkitdirectory> temporário (sem persistência). */

const DB_NAME = 'keypassxd-extension';
const STORE = 'kv';
const HANDLE_KEY = 'vaultsDirHandle';

export const supportsDirectoryPicker = () =>
  typeof window !== 'undefined' && typeof window.showDirectoryPicker === 'function';

function stemOf(fileName) {
  return fileName.replace(/\.kdbx$/i, '');
}

function sortFiles(list) {
  return list.sort(
    (a, b) => b.modified - a.modified || a.fileName.toLowerCase().localeCompare(b.fileName.toLowerCase()),
  );
}

/* ---------------- Chromium: FileSystemDirectoryHandle ---------------- */

export async function pickDirectoryHandle() {
  const handle = await window.showDirectoryPicker({ mode: 'read' });
  await idbSet(HANDLE_KEY, handle);
  return handle;
}

export async function loadSavedHandle() {
  try {
    return await idbGet(HANDLE_KEY);
  } catch {
    return null;
  }
}

export async function handlePermission(handle, request) {
  if (!handle || typeof handle.queryPermission !== 'function') return 'granted';
  try {
    let perm = await handle.queryPermission({ mode: 'read' });
    if (perm !== 'granted' && request && typeof handle.requestPermission === 'function') {
      perm = await handle.requestPermission({ mode: 'read' });
    }
    return perm;
  } catch {
    return 'denied';
  }
}

export async function listVaultFilesFromHandle(dirHandle) {
  const out = [];
  for await (const handle of dirHandle.values()) {
    if (handle.kind !== 'file') continue;
    if (!/\.kdbx$/i.test(handle.name)) continue;
    const file = await handle.getFile().catch(() => null);
    if (!file) continue;
    out.push({
      fileName: file.name,
      stem: stemOf(file.name),
      modified: file.lastModified || 0,
      readBytes: () => file.arrayBuffer(),
    });
  }
  return sortFiles(out);
}

/* ---------------- Fallback: <input webkitdirectory> ------------------ */

/** Só arquivos `.kdbx` diretos da pasta raiz escolhida (sem recursão),
    espelhando `vault_list` do app. */
export function listVaultFilesFromFileList(fileList) {
  const files = Array.from(fileList || []);
  const out = [];
  for (const file of files) {
    if (!/\.kdbx$/i.test(file.name)) continue;
    const rel = file.webkitRelativePath || '';
    const segments = rel ? rel.split('/') : [];
    // webkitRelativePath = "<pasta>/<arquivo>" para filhos diretos.
    if (segments.length > 2) continue;
    out.push({
      fileName: file.name,
      stem: stemOf(file.name),
      modified: file.lastModified || 0,
      readBytes: () => file.arrayBuffer(),
    });
  }
  return sortFiles(out);
}

export function folderNameFromFileList(fileList) {
  for (const file of Array.from(fileList || [])) {
    const rel = file.webkitRelativePath || '';
    if (rel.includes('/')) return rel.split('/')[0];
  }
  return '';
}

/* ---------------- IndexedDB mínima (só o handle) --------------------- */

function idbOpen() {
  return new Promise((resolve, reject) => {
    const req = indexedDB.open(DB_NAME, 1);
    req.onupgradeneeded = () => req.result.createObjectStore(STORE);
    req.onsuccess = () => resolve(req.result);
    req.onerror = () => reject(req.error);
  });
}

async function idbSet(key, value) {
  const db = await idbOpen();
  return new Promise((resolve, reject) => {
    const tx = db.transaction(STORE, 'readwrite');
    tx.objectStore(STORE).put(value, key);
    tx.oncomplete = () => resolve();
    tx.onerror = () => reject(tx.error);
  });
}

async function idbGet(key) {
  const db = await idbOpen();
  return new Promise((resolve, reject) => {
    const tx = db.transaction(STORE, 'readonly');
    const req = tx.objectStore(STORE).get(key);
    req.onsuccess = () => resolve(req.result || null);
    req.onerror = () => reject(req.error);
  });
}
