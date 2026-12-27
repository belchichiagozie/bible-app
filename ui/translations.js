// Your own translations: XML files kept on this device, never part of the app.
'use strict';

const Translations = (() => {
  const native = () => window.__TAURI__;
  const call = (command, args) => native().core.invoke(command, args);

  // In a plain browser there is no translations folder, so use IndexedDB.
  function idb(mode, action) {
    return new Promise((resolve, reject) => {
      const open = indexedDB.open('studybible-xml', 1);
      open.onupgradeneeded = () => open.result.createObjectStore('files');
      open.onerror = () => reject(open.error);
      open.onsuccess = () => {
        const tx = open.result.transaction('files', mode);
        const req = action(tx.objectStore('files'));
        tx.oncomplete = () => { open.result.close(); resolve(req.result); };
        tx.onerror = () => reject(tx.error);
      };
    });
  }

  // <bible><testament><book number><chapter number><verse number>. Books are numbered 1-66.
  function parse(text, codes) {
    const doc = new DOMParser().parseFromString(text.replace(/^\uFEFF/, ''), 'application/xml');
    if (doc.querySelector('parsererror')) return { books: {}, notice: '' };
    const root = doc.documentElement;
    const notice = root.getAttribute('status') || root.getAttribute('translation') || '';
    const books = {};
    for (const book of doc.getElementsByTagName('book')) {
      const code = codes[book.getAttribute('number') - 1];
      if (!code) continue;
      for (const chapter of book.getElementsByTagName('chapter')) {
        // No paragraphs of its own ("flat"); the reader borrows the WEB's layout.
        const out = { p: [{ k: 'p', l: 0, r: [] }], n: [], flat: true };
        for (const node of chapter.getElementsByTagName('verse')) {
          const verse = +node.getAttribute('number');
          let body = node.textContent.trim();
          // Empty or "***" stands for a verse the translation leaves out.
          if (!verse || !body || body === '***') continue;
          // Some files run psalm titles into verse 1 in capitals.
          const title = code === 'PSA' && verse === 1
            && body.match(/^(?:[A-Z0-9 ,;:?'’"“”()-]{6,}(?:\.["”]?|\?["”])\s*)+/);
          if (title) {
            out.p.unshift({ k: 'h', l: 0, r: [[0, title[0].trim()]] });
            body = body.slice(title[0].length);
          }
          out.p[out.p.length - 1].r.push([verse, body]);
        }
        (books[code] ||= {})[+chapter.getAttribute('number')] = out;
      }
    }
    return { books, notice };
  }

  return {
    parse,
    // "EnglishNIVBible.xml" is shown as "NIV".
    label: (file) => file.replace(/\.xml$/i, '').replace(/^english[ _-]*/i, '').replace(/[ _-]*bible$/i, '') || file,
    list: async () => (native() ? call('list_translations') : idb('readonly', (s) => s.getAllKeys())),
    read: (name) => (native() ? call('read_translation', { name }) : idb('readonly', (s) => s.get(name))),
    save: (name, text) => (native() ? call('save_translation', { name, text })
      : idb('readwrite', (s) => s.put(text, name))),
    remove: (name) => (native() ? call('remove_translation', { name }) : idb('readwrite', (s) => s.delete(name))),
    folder: async () => (native() ? call('translations_folder') : ''),
  };
})();
