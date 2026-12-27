'use strict';

const $ = (id) => document.getElementById(id);
const store = {
  get(key, fallback) {
    try { return JSON.parse(localStorage.getItem(key)) ?? fallback; } catch { return fallback; }
  },
  set(key, value) { localStorage.setItem(key, JSON.stringify(value)); },
};

// Element builder. Text always goes in as text nodes, never as HTML.
function el(tag, props = {}, ...children) {
  const node = Object.assign(document.createElement(tag), props);
  node.append(...children.filter((c) => c != null));
  return node;
}

const state = Object.assign(
  { book: 'JHN', chapter: 1, verse: 0, version: 'web', commentary: 'tyndale', work: 'institutes', section: 0 },
  store.get('state', {}),
);
const marks = store.get('marks', {}); // "JHN.3.16" -> {hl, note}
const settings = store.get('settings', { size: 18, theme: '' });

let manifest;
const cache = new Map();

async function load(path) {
  if (!cache.has(path)) {
    const p = fetch(`data/${path}.json`).then((r) => {
      if (!r.ok) throw new Error(`${path}: ${r.status}`);
      return r.json();
    });
    p.catch(() => cache.delete(path));
    cache.set(path, p);
  }
  return cache.get(path);
}

// ---------------------------------------------------------- imported text

function idb(mode, action) {
  return new Promise((resolve, reject) => {
    const open = indexedDB.open('studybible', 1);
    open.onupgradeneeded = () => open.result.createObjectStore('bible');
    open.onerror = () => reject(open.error);
    open.onsuccess = () => {
      const tx = open.result.transaction('bible', mode);
      const req = action(tx.objectStore('bible'));
      tx.oncomplete = () => { open.result.close(); resolve(req.result); };
      tx.onerror = () => reject(tx.error);
    };
  });
}
let imported = null;

async function bibleBook(code) {
  if (state.version === 'own' && imported) return imported[code] || {};
  return load(`bible/${code}`);
}

// ---------------------------------------------------------- references

const bookById = (id) => manifest.books.find((b) => b.id === id);
const squash = (s) => s.toLowerCase().replace(/[^a-z0-9]/g, '');
const ALIASES = {
  gen: 'GEN', exod: 'EXO', ex: 'EXO', deut: 'DEU', dt: 'DEU', ps: 'PSA', psalm: 'PSA', psa: 'PSA', prov: 'PRO',
  eccles: 'ECC', song: 'SNG', songofsongs: 'SNG', isa: 'ISA', ezek: 'EZK', mt: 'MAT', matt: 'MAT', mk: 'MRK',
  mark: 'MRK', lk: 'LUK', jn: 'JHN', john: 'JHN', phil: 'PHP', philem: 'PHM', jas: 'JAS', rev: 'REV',
  '1jn': '1JN', '2jn': '2JN', '3jn': '3JN', judg: 'JDG',
};

function findBook(name) {
  const key = squash(name);
  if (!key) return null;
  if (ALIASES[key]) return ALIASES[key];
  const hit = manifest.books.find((b) => squash(b.id) === key)
    || (key.length >= 2 && manifest.books.find((b) => squash(b.name).startsWith(key)));
  return hit ? hit.id : null;
}

function parseRef(text) {
  const m = text.trim().match(/^((?:[1-3]\s*)?[A-Za-z][A-Za-z .]*?)\.?\s*(\d+)(?:\s*[:.]\s*(\d+))?$/);
  const book = m && findBook(m[1]);
  if (!book) return null;
  const chapter = +m[2];
  // One-chapter books are cited by verse alone, e.g. "Jude 3".
  if (bookById(book).chapters === 1 && m[3] === undefined) return { book, chapter: 1, verse: chapter };
  return chapter >= 1 && chapter <= bookById(book).chapters ? { book, chapter, verse: +(m[3] || 0) } : null;
}

// Turn "Rom 3:23" inside prose into links.
function linkify(text) {
  const out = [];
  const re = /\b((?:[1-3]\s)?[A-Z][a-z]+\.?)\s(\d{1,3}):(\d{1,3})/g;
  let last = 0, m;
  while ((m = re.exec(text))) {
    const ref = parseRef(`${m[1]} ${m[2]}:${m[3]}`);
    if (!ref) continue;
    out.push(text.slice(last, m.index), el('a', { className: 'ref', textContent: m[0], onclick: () => go(ref) }));
    last = re.lastIndex;
  }
  out.push(text.slice(last));
  return out;
}

const prose = (text) => text.split(/\n\n+/).map((p) => el('p', {}, ...linkify(p)));

// ---------------------------------------------------------- reader

const refName = (book, chapter, verse) => `${bookById(book).name} ${chapter}${verse ? ':' + verse : ''}`;
let renderToken = 0;

async function renderReader() {
  const token = ++renderToken;
  const data = await bibleBook(state.book);
  if (token !== renderToken) return;
  const chapter = data[state.chapter];
  const reader = $('reader');
  reader.replaceChildren(el('h1', { textContent: refName(state.book, state.chapter) }));
  if (!chapter) {
    reader.append(el('p', { className: 'muted', textContent: 'Your imported text does not include this chapter.' }));
    return;
  }
  const seen = new Set();
  for (const para of chapter.p) {
    if (para.k === 'h') { reader.append(el('h2', { textContent: para.r[0][1] })); continue; }
    const p = el('p', { className: para.k === 'q' ? `q l${para.l}` : '' });
    for (const [verse, text] of para.r) {
      const span = el('span', { className: 'v' });
      span.dataset.v = verse;
      if (verse && !seen.has(verse)) { span.append(el('sup', { textContent: verse })); seen.add(verse); }
      span.append(text);
      p.append(span, ' ');
    }
    reader.append(p);
  }
  if (chapter.n.length) {
    reader.append(el('div', { className: 'footnotes' },
      ...chapter.n.map(([v, t]) => el('div', { textContent: `${v ? v + ' ' : ''}${t}` }))));
  }
  paintMarks();
  const target = state.verse && reader.querySelector(`.v[data-v="${state.verse}"]`);
  if (target) target.scrollIntoView({ block: 'center' });
  else reader.scrollTop = 0;
}

function paintMarks() {
  for (const span of $('reader').querySelectorAll('.v')) {
    const mark = marks[`${state.book}.${state.chapter}.${span.dataset.v}`] || {};
    span.className = ['v', mark.hl, mark.note && 'noted', +span.dataset.v === state.verse && 'sel']
      .filter(Boolean).join(' ');
  }
}

// ---------------------------------------------------------- commentary

let commToken = 0;

async function renderCommentary() {
  const token = ++commToken;
  const resource = manifest.commentaries.find((c) => c.id === state.commentary);
  const body = $('commbody');
  if (!resource.books.includes(state.book)) {
    body.replaceChildren(el('p', { className: 'muted',
      textContent: `${resource.title} has no notes on ${bookById(state.book).name}.` }));
    return;
  }
  const data = await load(`comm/${resource.id}/${state.book}`);
  if (token !== commToken) return;
  const chapter = data.c[state.chapter];
  const out = el('div', { className: 'prose' });
  const intro = (title, text, open) => text
    && out.append(el('details', { open }, el('summary', { textContent: title }), ...prose(text)));
  intro(`Introduction to ${bookById(state.book).name}`, data.i, state.chapter === 1 && !state.verse);
  intro('Chapter introduction', chapter?.i, false);
  const entries = chapter?.v || [];
  // A note covers its verse up to the next note.
  const active = [...entries].reverse().find(([v]) => v <= state.verse)?.[0];
  const verseCount = Math.max(0, ...((await load(`bible/${state.book}`))[state.chapter]?.p || [])
    .flatMap((p) => p.r.map((r) => r[0])));
  if (token !== commToken) return;
  for (const [i, [verse, text]] of entries.entries()) {
    const end = (entries[i + 1]?.[0] ?? verseCount + 1) - 1;
    const label = !verse ? 'Overview' : end > verse ? `Verses ${verse}–${end}` : `Verse ${verse}`;
    out.append(el('div', { className: 'entry' + (state.verse && verse === active ? ' active' : '') },
      el('h4', { textContent: label }), ...prose(text)));
  }
  if (!entries.length) out.append(el('p', { className: 'muted', textContent: 'No notes on this chapter.' }));
  out.append(el('p', { className: 'muted', textContent: resource.licence }));
  body.replaceChildren(out);
  const hit = body.querySelector('.entry.active');
  if (hit) hit.scrollIntoView({ block: 'start' });
  else $('study').scrollTop = 0;
}

// ---------------------------------------------------------- library

async function renderLibrary() {
  const work = state.work;
  const data = await load(`books/${work}`);
  if (work !== state.work) return;
  const select = $('section');
  select.replaceChildren();
  let group = select;
  data.sections.forEach((s, i) => {
    if (s.group && s.group !== group.label) select.append(group = el('optgroup', { label: s.group }));
    else if (!s.group) group = select;
    group.append(el('option', { value: i, textContent: s.title }));
  });
  state.section = Math.min(state.section, data.sections.length - 1);
  select.value = state.section;
  const s = data.sections[state.section];
  const turn = (step, label) => el('button', {
    textContent: label, disabled: !data.sections[state.section + step],
    onclick: () => { state.section += step; save(); renderLibrary().then(() => { $('study').scrollTop = 0; }); },
  });
  $('workbody').replaceChildren(el('div', { className: 'prose' },
    el('h2', { textContent: s.title }),
    s.ref ? el('button', { textContent: 'Open passage', onclick: () => go({ book: s.ref[0], chapter: s.ref[1], verse: 0 }) }) : null,
    ...prose(s.text),
    s.notes?.length ? el('details', {}, el('summary', { textContent: 'Footnotes' }), ...s.notes.flatMap(prose)) : null,
    el('div', { className: 'row' }, turn(-1, '‹ Previous'), turn(1, 'Next ›')),
    el('p', { className: 'muted', textContent: manifest.library.find((w) => w.id === work).licence })));
}

// ---------------------------------------------------------- notes & search

function renderNotes() {
  const order = manifest.books.map((b) => b.id);
  const items = Object.entries(marks)
    .map(([key, mark]) => { const [b, c, v] = key.split('.'); return { b, c: +c, v: +v, mark }; })
    .sort((x, y) => order.indexOf(x.b) - order.indexOf(y.b) || x.c - y.c || x.v - y.v);
  $('notes').replaceChildren(...(items.length
    ? items.map(({ b, c, v, mark }) => el('button', { className: 'card', onclick: () => go({ book: b, chapter: c, verse: v }) },
        el('b', { textContent: refName(b, c, v) }), ' ', mark.note || '(highlight)'))
    : [el('p', { className: 'muted', textContent: 'Tap a verse to highlight it or write a note.' })]));
}

const verseText = (chapter, verse) => chapter.p
  .filter((p) => p.k !== 'h')
  .flatMap((p) => p.r.filter((r) => r[0] === verse).map((r) => r[1]))
  .join(' ');

const MAX_RESULTS = 200;
let searchToken = 0;

async function search(query, scope) {
  const token = ++searchToken;
  const box = $('results');
  const words = query.toLowerCase().split(/\s+/).filter(Boolean);
  const matches = (t) => { const low = t.toLowerCase(); return words.every((w) => low.includes(w)); };
  const hits = [];
  const full = () => hits.length >= MAX_RESULTS;
  const snippet = (t) => {
    const at = Math.max(0, t.toLowerCase().indexOf(words[0]) - 60);
    return (at ? '…' : '') + t.slice(at, at + 180) + (at + 180 < t.length ? '…' : '');
  };
  const hit = (title, text, onclick) => !full() && hits.push(
    el('button', { className: 'card', onclick }, el('b', { textContent: title }), ' ', text));
  showTab('results');
  box.replaceChildren(el('p', { className: 'muted', textContent: 'Searching…' }));

  if (scope === 'bible') {
    for (const b of manifest.books) {
      if (full()) break;
      const data = await bibleBook(b.id);
      for (const [c, chapter] of Object.entries(data)) {
        const verses = new Set(chapter.p.filter((p) => p.k !== 'h').flatMap((p) => p.r.map((r) => r[0])));
        for (const v of verses) {
          const text = verseText(chapter, v);
          if (matches(text)) hit(refName(b.id, c, v), text, () => go({ book: b.id, chapter: +c, verse: v }));
        }
      }
    }
  } else if (manifest.commentaries.some((c) => c.id === scope)) {
    for (const id of manifest.commentaries.find((c) => c.id === scope).books) {
      if (full() || token !== searchToken) break;
      const data = await load(`comm/${scope}/${id}`);
      for (const [c, chapter] of Object.entries(data.c)) {
        for (const [v, text] of chapter.v) {
          if (!matches(text)) continue;
          hit(refName(id, c, v), snippet(text), () => {
            state.commentary = $('commentary').value = scope;
            go({ book: id, chapter: +c, verse: v });
            showTab('comm'); // after go(), which switches phones to the Bible pane
          });
        }
      }
    }
  } else {
    const data = await load(`books/${scope}`);
    data.sections.forEach((s, i) => {
      if (matches(s.text)) hit(s.title, snippet(s.text), () => {
        Object.assign(state, { work: scope, section: i });
        $('work').value = scope;
        save();
        showTab('library');
        renderLibrary();
      });
    });
  }
  if (token !== searchToken) return;
  const count = full() ? `First ${MAX_RESULTS} results` : `${hits.length} result${hits.length === 1 ? '' : 's'}`;
  box.replaceChildren(el('p', { className: 'muted', textContent: `${count} for “${query}”` }), ...hits);
}

// ---------------------------------------------------------- navigation

function save() { store.set('state', state); }

function syncPickers() {
  $('book').value = state.book;
  $('chapter').replaceChildren(...Array.from({ length: bookById(state.book).chapters },
    (_, i) => el('option', { value: i + 1, textContent: i + 1 })));
  $('chapter').value = state.chapter;
}

function showTab(name) {
  for (const b of document.querySelectorAll('.tabs button')) b.classList.toggle('on', b.dataset.tab === name);
  for (const s of document.querySelectorAll('#study section')) s.hidden = s.id !== name;
  document.body.dataset.pane = 'study';
  if (name === 'notes') renderNotes();
  if (name === 'library') renderLibrary();
}

function go({ book, chapter, verse = 0 }) {
  Object.assign(state, { book, chapter, verse });
  save();
  syncPickers();
  hideBar();
  document.body.dataset.pane = 'read';
  renderReader();
  renderCommentary();
}

function step(delta) {
  let i = manifest.books.findIndex((b) => b.id === state.book);
  let chapter = state.chapter + delta;
  if (chapter < 1) { if (!i) return; chapter = manifest.books[--i].chapters; }
  else if (chapter > manifest.books[i].chapters) { if (i === manifest.books.length - 1) return; i++; chapter = 1; }
  go({ book: manifest.books[i].id, chapter });
}

// ---------------------------------------------------------- verse actions

const markKey = () => `${state.book}.${state.chapter}.${state.verse}`;

function setMark(patch) {
  const mark = { ...marks[markKey()], ...patch };
  if (mark.hl || mark.note) marks[markKey()] = mark;
  else delete marks[markKey()];
  store.set('marks', marks);
  paintMarks();
  if (!$('notes').hidden) renderNotes();
}

function hideBar() { $('versebar').hidden = true; }

const native = () => window.__TAURI__;

function openExternal(url) {
  if (native()) native().opener.openUrl(url);
  else window.open(url, '_blank', 'noopener');
}

async function exportMarks() {
  const json = JSON.stringify({ marks }, null, 2);
  if (native()) {
    const path = await native().dialog.save({ defaultPath: 'study-bible-notes.json' });
    if (!path) return;
    await native().fs.writeTextFile(path, json);
  } else {
    const a = el('a', { href: URL.createObjectURL(new Blob([json])), download: 'study-bible-notes.json' });
    a.click();
    URL.revokeObjectURL(a.href);
  }
  $('setmsg').textContent = 'Notes exported.';
}

// ---------------------------------------------------------- settings

function applySettings() {
  document.documentElement.style.setProperty('--size', `${settings.size}px`);
  document.documentElement.dataset.theme = settings.theme;
  $('size').value = settings.size;
  $('theme').value = settings.theme;
}

function fillVersions() {
  $('version').replaceChildren(
    el('option', { value: 'web', textContent: 'WEB British' }),
    imported ? el('option', { value: 'own', textContent: 'My ESVUK' }) : null);
  if (!imported) state.version = 'web';
  $('version').value = state.version;
}

async function importBible(files) {
  const books = {};
  for (const file of files) {
    const text = await file.text();
    Object.assign(books, /^\uFEFF?\\id /.test(text) ? Importer.usfm(text.replace(/^\uFEFF/, '')) : Importer.lines(text, findBook));
  }
  const found = Object.keys(books).filter(bookById);
  if (!found.length) { $('setmsg').textContent = 'No Bible text recognised in those files.'; return; }
  const merged = { ...imported };
  for (const id of found) merged[id] = { ...merged[id], ...books[id] };
  await idb('readwrite', (s) => s.put(merged, 'own'));
  imported = merged;
  state.version = 'own';
  fillVersions();
  save();
  renderReader();
  $('setmsg').textContent = `Imported ${found.length} book(s).`;
}

// ---------------------------------------------------------- start

function wire() {
  $('book').onchange = (e) => go({ book: e.target.value, chapter: 1 });
  $('chapter').onchange = (e) => go({ book: state.book, chapter: +e.target.value });
  $('prev').onclick = () => step(-1);
  $('next').onclick = () => step(1);
  $('version').onchange = (e) => { state.version = e.target.value; save(); renderReader(); };
  $('esvuk').onclick = () => openExternal('https://www.biblegateway.com/passage/?version=ESVUK&search='
    + encodeURIComponent(refName(state.book, state.chapter)));
  $('commentary').onchange = (e) => { state.commentary = e.target.value; save(); renderCommentary(); };
  $('work').onchange = (e) => { state.work = e.target.value; state.section = 0; save(); renderLibrary(); };
  $('section').onchange = (e) => { state.section = +e.target.value; save(); renderLibrary(); };

  $('searchform').onsubmit = (e) => {
    e.preventDefault();
    const query = $('search').value.trim();
    if (!query) return;
    const ref = parseRef(query);
    if (ref) go(ref);
    else search(query, $('scope').value);
  };
  // Mobile keyboards submit on Enter; a second select in the form blocks that by default.
  $('search').onkeydown = (e) => { if (e.key === 'Enter') { e.preventDefault(); $('searchform').requestSubmit(); } };

  for (const b of document.querySelectorAll('.tabs button')) b.onclick = () => showTab(b.dataset.tab);
  for (const b of document.querySelectorAll('footer button')) b.onclick = () => { document.body.dataset.pane = b.dataset.pane; };

  $('reader').onclick = (e) => {
    const span = e.target.closest('.v');
    if (!span || !+span.dataset.v || !getSelection().isCollapsed) return;
    state.verse = +span.dataset.v;
    save();
    paintMarks();
    $('vref').textContent = refName(state.book, state.chapter, state.verse);
    $('versebar').hidden = false;
    renderCommentary();
  };
  for (const b of document.querySelectorAll('[data-hl]')) b.onclick = () => setMark({ hl: b.dataset.hl });
  $('closebar').onclick = hideBar;
  $('copy').onclick = async () => {
    const data = await bibleBook(state.book);
    const version = state.version === 'own' ? 'ESVUK' : 'WEBBE';
    await navigator.clipboard.writeText(
      `${verseText(data[state.chapter], state.verse)} (${refName(state.book, state.chapter, state.verse)}, ${version})`);
    hideBar();
  };
  $('addnote').onclick = () => {
    $('notetitle').textContent = $('vref').textContent;
    $('notetext').value = marks[markKey()]?.note || '';
    $('notedlg').showModal();
  };
  $('notesave').onclick = () => { setMark({ note: $('notetext').value.trim() }); $('notedlg').close(); };
  $('notecancel').onclick = () => $('notedlg').close();

  $('settings').onclick = () => { $('setmsg').textContent = ''; $('setdlg').showModal(); };
  $('setclose').onclick = () => $('setdlg').close();
  $('size').oninput = (e) => { settings.size = +e.target.value; store.set('settings', settings); applySettings(); };
  $('theme').onchange = (e) => { settings.theme = e.target.value; store.set('settings', settings); applySettings(); };
  $('export').onclick = () => exportMarks().catch((err) => { $('setmsg').textContent = `Export failed: ${err}`; });
  $('restore').onchange = async (e) => {
    try {
      const incoming = JSON.parse(await e.target.files[0].text()).marks;
      const valid = Object.entries(incoming).filter(([k, m]) => /^[0-9A-Z]{3}\.\d+\.\d+$/.test(k) && bookById(k.slice(0, 3))
        && m && ['', 'y', 'g', 'b', undefined].includes(m.hl) && ['string', 'undefined'].includes(typeof m.note));
      Object.assign(marks, Object.fromEntries(valid));
      store.set('marks', marks);
      paintMarks();
      $('setmsg').textContent = `Restored ${valid.length} item(s).`;
    } catch {
      $('setmsg').textContent = 'That file is not a notes backup.';
    }
    e.target.value = '';
  };
  $('importbible').onchange = (e) => importBible([...e.target.files])
    .catch((err) => { $('setmsg').textContent = `Import failed: ${err}`; })
    .finally(() => { e.target.value = ''; });
  $('removebible').onclick = async () => {
    if (!imported || !(await confirm('Remove your imported Bible text from this device?'))) return;
    await idb('readwrite', (s) => s.delete('own'));
    imported = null;
    fillVersions();
    save();
    renderReader();
    $('setmsg').textContent = 'Imported text removed.';
  };

  document.addEventListener('keydown', (e) => {
    if (e.target.closest('input, textarea, select, dialog')) return;
    if (e.key === 'ArrowLeft') step(-1);
    if (e.key === 'ArrowRight') step(1);
    if (e.key === 'Escape') hideBar();
  });
}

async function start() {
  applySettings();
  manifest = await load('manifest');
  imported = await idb('readonly', (s) => s.get('own')).catch(() => null);
  const options = (list) => list.map((x) => el('option', { value: x.id, textContent: x.title || x.name }));
  $('book').append(...options(manifest.books));
  $('commentary').append(...options(manifest.commentaries));
  $('work').append(...options(manifest.library));
  $('scope').append(el('option', { value: 'bible', textContent: 'Bible' }),
    ...options([...manifest.commentaries.filter((c) => c.id !== 'luther'), ...manifest.library]));
  $('commentary').value = state.commentary;
  $('work').value = state.work;
  $('licences').append(...[
    { title: 'World English Bible, British Edition', licence: 'Public domain (eBible.org).' },
    ...manifest.commentaries, ...manifest.library,
  ].map((r) => el('li', { textContent: `${r.title}: ${r.licence}` })));
  fillVersions();
  wire();
  go({ book: state.book, chapter: state.chapter, verse: state.verse });
}

start().catch((err) => {
  $('reader').replaceChildren(el('p', { textContent: `Could not load the library: ${err.message}. Run scripts/build_content.py first.` }));
});
