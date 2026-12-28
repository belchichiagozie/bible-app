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
  { book: 'JHN', chapter: 1, verse: 0, version: 'web', second: '', commentary: 'tyndale', work: '', section: 0, places: {} },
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

// ---------------------------------------------------------- translations

const BUILT_IN = {
  kjv: { label: 'KJV', folder: 'kjv', notice: 'King James Version.' },
  web: { label: 'WEB British', folder: 'bible', notice: 'World English Bible, British Edition. Public domain.' },
};
let files = []; // XML translations on this device
const opened = new Map(); // file name -> parsed translation
const laidOut = new WeakMap();

const versionLabel = (version) => BUILT_IN[version]?.label || Translations.label(version);
const versionNotice = async (version) => (BUILT_IN[version] || await translation(version)).notice;

function translation(name) {
  if (!opened.has(name)) {
    const p = Translations.read(name).then((text) => Translations.parse(text, manifest.books.map((b) => b.id)));
    p.catch(() => opened.delete(name));
    opened.set(name, p);
  }
  return opened.get(name);
}

// Break a verse-only chapter into paragraphs and poetry lines where the WEB does.
function layOut(chapter, guide) {
  const starts = new Map();
  for (const para of guide?.p || []) {
    if (para.k === 'h') continue;
    for (const [i, [verse]] of para.r.entries()) {
      if ((i === 0 || para.k === 'q') && !starts.has(verse)) starts.set(verse, para);
    }
  }
  const out = { n: chapter.n, p: [] };
  for (const para of chapter.p) {
    if (para.k === 'h') { out.p.push(para); continue; }
    let current = null;
    for (const run of para.r) {
      const start = starts.get(run[0]);
      if (!current || start) out.p.push(current = { k: start?.k || 'p', l: start?.l || 0, r: [] });
      current.r.push(run);
    }
  }
  return out;
}

async function bibleBook(code, version = state.version) {
  if (BUILT_IN[version]) return load(`${BUILT_IN[version].folder}/${code}`);
  const book = (await translation(version)).books[code] || {};
  if (!laidOut.has(book)) {
    const guide = await load(`bible/${code}`);
    laidOut.set(book, Object.fromEntries(Object.entries(book)
      .map(([n, chapter]) => [n, layOut(chapter, guide[n])])));
  }
  return laidOut.get(book);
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

// The Treasury of Scripture Knowledge abbreviates books its own way, and lets
// later references in a line inherit the book: "Pr 8:22-24; 16:4; Mr 13:19".
const TSK_BOOKS = Object.fromEntries(('Ge Ex Le Nu De Jos Jud Ru 1Sa 2Sa 1Ki 2Ki 1Ch 2Ch Ezr Ne Es Job Ps Pr Ec So '
  + 'Isa Jer La Eze Da Ho Joe Am Ob Jon Mic Na Hab Zep Hag Zec Mal Mt Mr Lu Joh Ac Ro 1Co 2Co Ga Eph Php Col 1Th 2Th '
  + '1Ti 2Ti Tit Phm Heb Jas 1Pe 2Pe 1Jo 2Jo 3Jo Jude Re').split(' ').map((abbr, i) => [abbr, i]));
TSK_BOOKS.Mk = TSK_BOOKS.Mr;
const TSK_SEGMENT = /^(\s*)((?:[1-3])?[A-Z][a-z]+ )?(\d+)(?::(\d+))?([-,\d:]*)(\s*)$/;

function tskLine(line) {
  const parts = line.split(';');
  const segments = parts.map((s) => s.match(TSK_SEGMENT));
  // Margin labels and trailing separators may sit among the references; prose may not.
  const isRef = (m, i) => (m ? !m[2] || m[2].trim() in TSK_BOOKS : /^\s*(\*marg:)?\s*$/.test(parts[i]));
  if (!segments.every(isRef)) return [line];
  let book = state.book;
  return segments.flatMap((m, i) => {
    if (!m) return [i ? ';' : '', parts[i]];
    const [, before, abbr, first, second, rest, after] = m;
    if (abbr) book = manifest.books[TSK_BOOKS[abbr.trim()]].id;
    // A bare number is a verse: of this chapter, or of a one-chapter book.
    const chapter = second ? +first : book === state.book ? state.chapter : 1;
    const ref = { book, chapter, verse: +(second || first) };
    const label = `${abbr || ''}${first}${second ? ':' + second : ''}${rest}`;
    const valid = chapter >= 1 && chapter <= bookById(book).chapters;
    return [i ? ';' : '', before, valid ? el('a', { className: 'ref', textContent: label, onclick: () => go(ref) }) : label, after];
  });
}

const tskProse = (text) => [el('p', {}, ...text.split('\n').flatMap((line, i) => [i ? '\n' : '', ...tskLine(line)]))];

const prose = (text) => text.split(/\n\n+/).map((p) => el('p', {}, ...linkify(p)));

// ---------------------------------------------------------- reader

const refName = (book, chapter, verse) => `${bookById(book).name} ${chapter}${verse ? ':' + verse : ''}`;
let renderToken = 0;

function paragraphs(paras) {
  const seen = new Set();
  return paras.map((para) => {
    if (para.k === 'h') return el('h2', { textContent: para.r[0][1] });
    const p = el('p', { className: para.k === 'q' ? `q l${para.l}` : '' });
    for (const [verse, text] of para.r) {
      const span = el('span', { className: 'v' });
      span.dataset.v = verse;
      if (verse && !seen.has(verse)) { span.append(el('sup', { textContent: verse })); seen.add(verse); }
      span.append(text);
      p.append(span, ' ');
    }
    return p;
  });
}

// Split a chapter into verse -> paragraphs. A heading goes with the verse after it,
// or the one before when it closes the chapter (the KJV's notes on where a letter was written).
function byVerse(chapter) {
  const verses = new Map();
  let headings = [];
  for (const para of chapter.p) {
    if (para.k === 'h') { headings.push(para); continue; }
    for (const run of para.r) {
      if (!verses.has(run[0])) verses.set(run[0], []);
      const parts = verses.get(run[0]);
      parts.push(...headings, { ...para, r: [run] });
      headings = [];
    }
  }
  if (verses.size) [...verses.values()].pop().push(...headings);
  return verses;
}

function comparison(versions, chapters) {
  const columns = chapters.map((chapter) => (chapter ? byVerse(chapter) : new Map()));
  const verses = [...new Set(columns.flatMap((c) => [...c.keys()]))].sort((a, b) => a - b);
  const cell = (version, parts) => {
    const div = el('div', {}, ...(parts ? paragraphs(parts)
      : [el('p', { className: 'muted', textContent: 'Not in this translation' })]));
    Object.assign(div.dataset, { version, label: versionLabel(version) });
    return div;
  };
  return [
    el('div', { className: 'pair labels' }, ...versions.map((v) => el('div', { textContent: versionLabel(v) }))),
    ...verses.map((verse) => el('div', { className: 'pair' },
      ...versions.map((version, i) => cell(version, columns[i].get(verse))))),
  ];
}

async function renderReader() {
  const token = ++renderToken;
  const versions = [state.version, state.second].filter(Boolean);
  const books = await Promise.all(versions.map((v) => bibleBook(state.book, v)));
  const notices = await Promise.all(versions.map(versionNotice));
  if (token !== renderToken) return;
  const chapters = books.map((book) => book[state.chapter]);
  const reader = $('reader');
  const comparing = versions.length > 1;
  reader.classList.toggle('compare', comparing);
  reader.replaceChildren(el('h1', { textContent: refName(state.book, state.chapter) }));
  if (!chapters.some(Boolean)) {
    reader.append(el('p', { className: 'muted', textContent: comparing
      ? 'Neither translation includes this chapter.' : 'This translation does not include this chapter.' }));
    return;
  }
  reader.append(...(comparing ? comparison(versions, chapters) : paragraphs(chapters[0].p)));
  versions.forEach((version, i) => {
    const notes = chapters[i]?.n || [];
    if (!notes.length) return;
    reader.append(el('div', { className: 'footnotes' },
      comparing ? el('strong', { textContent: versionLabel(version) }) : null,
      ...notes.map(([v, t]) => el('div', { textContent: `${v ? v + ' ' : ''}${t}` }))));
  });
  reader.append(el('div', { className: 'footnotes' }, ...notices.map((textContent) => el('div', { textContent }))));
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
      el('h4', { textContent: label }), ...(resource.id === 'tsk' ? tskProse : prose)(text)));
  }
  if (!entries.length) out.append(el('p', { className: 'muted', textContent: 'No notes on this chapter.' }));
  out.append(el('p', { className: 'muted', textContent: resource.licence }));
  body.replaceChildren(out);
  const hit = body.querySelector('.entry.active');
  if (hit) hit.scrollIntoView({ block: 'start' });
  else $('study').scrollTop = 0;
}

// ---------------------------------------------------------- library

// Items by their manifest group, in the order the groups first appear.
function byGroup(items) {
  const groups = new Map();
  for (const item of items) groups.set(item.group, [...(groups.get(item.group) || []), item]);
  return [...groups];
}

const option = (item) => el('option', { value: item.id, textContent: item.title });
const optgroups = (items) => byGroup(items).map(([label, list]) => el('optgroup', { label }, ...list.map(option)));

function openWork(id, section = state.places[id] || 0) { // carries on where you left off
  Object.assign(state, { work: id, section });
  save();
  return renderLibrary().then(() => { $('study').scrollTop = 0; });
}

function renderShelf() {
  const words = $('findwork').value.toLowerCase().split(/\s+/).filter(Boolean);
  const found = manifest.library.filter((w) => {
    const text = `${w.title} ${w.author} ${w.group}`.toLowerCase();
    return words.every((word) => text.includes(word));
  });
  $('shelfbody').replaceChildren(...(found.length
    ? byGroup(found).flatMap(([group, works]) => [el('h3', { textContent: group }),
        ...works.map((w) => el('button', { className: 'card', onclick: () => openWork(w.id) },
          el('b', { textContent: w.title }),
          el('small', { textContent: [w.author, w.year].filter(Boolean).join(', ') })))])
    : [el('p', { className: 'muted', textContent: 'No book matches that.' })]));
}

async function renderLibrary() {
  const work = state.work;
  $('shelf').hidden = !!work;
  $('work').hidden = !work;
  if (!work) return renderShelf();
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
  state.places[work] = state.section;
  save();
  const about = manifest.library.find((w) => w.id === work);
  const s = data.sections[state.section];
  const turn = (step, label) => el('button', {
    textContent: label, disabled: !data.sections[state.section + step],
    onclick: () => { state.section += step; save(); renderLibrary().then(() => { $('study').scrollTop = 0; }); },
  });
  $('workbody').replaceChildren(el('div', { className: 'prose' },
    el('p', { className: 'muted', textContent: [about.title, about.author].filter(Boolean).join(', ') }),
    el('h2', { textContent: s.title }),
    s.ref ? el('button', { textContent: 'Open passage', onclick: () => go({ book: s.ref[0], chapter: s.ref[1], verse: 0 }) }) : null,
    ...prose(s.text),
    s.notes?.length ? el('details', {}, el('summary', { textContent: data.notesTitle || 'Footnotes' }), ...s.notes.flatMap(prose)) : null,
    el('div', { className: 'row' }, turn(-1, '‹ Previous'), turn(1, 'Next ›')),
    el('p', { className: 'muted', textContent: about.licence })));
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
  showPanel(true);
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
            go({ book: id, chapter: +c, verse: v, commentary: scope });
            showTab('comm'); // after go(), which switches phones to the Bible pane
          });
        }
      }
    }
  } else {
    const data = await load(`books/${scope}`);
    data.sections.forEach((s, i) => {
      if (matches(s.text)) hit(s.title, snippet(s.text), () => {
        openWork(scope, i);
        showTab('library');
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
  // Keep commentaries that say nothing on this book out of the way.
  const covers = (c) => c.books.includes(state.book);
  const others = manifest.commentaries.filter((c) => !covers(c));
  $('commentary').replaceChildren(...optgroups(manifest.commentaries.filter(covers)),
    ...(others.length ? [el('optgroup', { label: `Nothing on ${bookById(state.book).name}` }, ...others.map(option))] : []));
  $('commentary').value = state.commentary;
}

function showTab(name) {
  for (const b of document.querySelectorAll('.tabs button')) b.classList.toggle('on', b.dataset.tab === name);
  for (const s of document.querySelectorAll('#study section')) s.hidden = s.id !== name;
  document.body.dataset.pane = 'study';
  if (name === 'notes') renderNotes();
  return name === 'library' ? renderLibrary() : null;
}

// Back uses the browser's own history, so Android's Back gesture can follow it too.
// Each history entry holds {depth, from, place, turning}; its place is filled in on leaving it.
let visit = 0;
let ignorePop = false;

const herePlace = () => ({
  book: state.book, chapter: state.chapter, verse: state.verse,
  commentary: state.commentary, work: state.work, section: state.section,
  pane: document.body.dataset.pane,
  tab: document.querySelector('.tabs button.on').dataset.tab,
  readerTop: $('reader').scrollTop, studyTop: $('study').scrollTop,
});

function syncBack() {
  const { depth = 0, from } = history.state || {};
  $('back').disabled = !depth;
  $('back').title = depth ? `Back to ${from}` : 'Back';
  $('back').setAttribute('aria-label', $('back').title);
}

function show({ book, chapter, verse, commentary }) {
  visit++;
  Object.assign(state, { book, chapter, verse, commentary });
  save();
  syncPickers();
  hideBar();
  return Promise.all([renderReader(), renderCommentary()]);
}

// Every move is a step for Back, except that a run of page turns counts as one.
function go({ book, chapter, verse = 0, commentary = state.commentary }, turning = false) {
  const moved = book !== state.book || chapter !== state.chapter || verse !== state.verse;
  if (moved && !(turning && history.state?.turning)) {
    const depth = history.state?.depth || 0;
    history.replaceState({ ...history.state, depth, place: herePlace() }, '');
    history.pushState({ depth: depth + 1, from: refName(state.book, state.chapter, state.verse), turning }, '');
  }
  syncBack();
  document.body.dataset.pane = 'read';
  show({ book, chapter, verse, commentary });
}

async function onPop() {
  if (ignorePop) { ignorePop = false; return; }
  // Moving away under an open dialog could save a note on the wrong verse.
  if (document.querySelector('dialog[open]')) {
    $('setdlg').close();
    ignorePop = true;
    history.forward();
    return;
  }
  history.replaceState({ ...history.state, turning: false }, ''); // the next page turn is a new run
  syncBack();
  const place = history.state.place;
  if (!place) return;
  if (place.tab === 'library') {
    Object.assign(state, { work: place.work, section: place.section });
  }
  const shown = show(place);
  const current = visit;
  await Promise.all([shown, showTab(place.tab)]);
  if (current !== visit) return;
  document.body.dataset.pane = place.pane;
  $('reader').scrollTop = place.readerTop;
  $('study').scrollTop = place.studyTop;
}

function step(delta) {
  let i = manifest.books.findIndex((b) => b.id === state.book);
  let chapter = state.chapter + delta;
  if (chapter < 1) { if (!i) return; chapter = manifest.books[--i].chapters; }
  else if (chapter > manifest.books[i].chapters) { if (i === manifest.books.length - 1) return; i++; chapter = 1; }
  go({ book: manifest.books[i].id, chapter }, true);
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

// ---------------------------------------------------------- study panel

const PANEL_WIDTH = 46; // per cent of the window

// Changing the reader's width reflows it, so hold the verse at the top still.
function holdPlace() {
  const reader = $('reader');
  const top = reader.getBoundingClientRect().top;
  const verse = reader.scrollTop > 0
    && [...reader.querySelectorAll('.v')].find((v) => v.getBoundingClientRect().bottom > top);
  if (!verse) return () => {};
  const offset = verse.getBoundingClientRect().top;
  return () => { reader.scrollTop += verse.getBoundingClientRect().top - offset; };
}

function applyPanel() {
  const width = settings.panelWidth || PANEL_WIDTH;
  document.body.dataset.panel = settings.panelHidden ? 'hidden' : 'shown';
  document.documentElement.style.setProperty('--study', `${width}%`);
  $('divider').setAttribute('aria-valuenow', Math.round(width));
  $('panel').textContent = settings.panelHidden ? 'Show panel' : 'Hide panel';
}

function showPanel(shown) {
  if (shown === !settings.panelHidden) return;
  const restore = holdPlace();
  settings.panelHidden = !shown;
  store.set('settings', settings);
  applyPanel();
  restore();
  // Notes could not scroll to the chosen verse while hidden.
  if (shown) $('commbody').querySelector('.entry.active')?.scrollIntoView({ block: 'start' });
}

function resizePanel(width) {
  settings.panelWidth = Math.min(75, Math.max(20, width));
  applyPanel();
}

function wirePanel() {
  const divider = $('divider');
  let restore = null;
  $('panel').onclick = () => showPanel(settings.panelHidden);
  divider.onpointerdown = (e) => {
    if (e.button) return;
    e.preventDefault(); // no text selection
    divider.setPointerCapture(e.pointerId);
    divider.classList.add('dragging');
    restore = holdPlace();
  };
  divider.onpointermove = (e) => {
    if (!restore) return;
    const { right, width } = document.querySelector('main').getBoundingClientRect();
    resizePanel(((right - e.clientX) / width) * 100);
    restore();
  };
  divider.onlostpointercapture = () => {
    restore = null;
    divider.classList.remove('dragging');
    store.set('settings', settings);
  };
  const nudge = (width) => { const hold = holdPlace(); resizePanel(width); hold(); store.set('settings', settings); };
  divider.ondblclick = () => nudge(PANEL_WIDTH);
  divider.onkeydown = (e) => {
    const by = { ArrowLeft: 2, ArrowRight: -2 }[e.key];
    if (!by || e.altKey || e.metaKey || e.ctrlKey) return;
    e.preventDefault();
    e.stopPropagation(); // the arrows turn pages elsewhere
    nudge((settings.panelWidth || PANEL_WIDTH) + by);
  };
}

// ---------------------------------------------------------- settings

function applySettings() {
  document.documentElement.style.setProperty('--size', `${settings.size}px`);
  document.documentElement.dataset.theme = settings.theme;
  $('size').value = settings.size;
  $('theme').value = settings.theme;
}

function fillVersions() {
  const versions = [...files.map((f) => [f, Translations.label(f)]),
    ...Object.entries(BUILT_IN).map(([id, v]) => [id, v.label])];
  $('version').replaceChildren(...versions.map(([value, textContent]) => el('option', { value, textContent })));
  if (!versions.some(([value]) => value === state.version)) state.version = versions[0][0];
  $('version').value = state.version;
  if (state.second === state.version || !versions.some(([value]) => value === state.second)) state.second = '';
  $('second').replaceChildren(
    el('option', { value: '', textContent: state.second ? 'Stop comparing' : 'Compare with…' }),
    ...versions.filter(([value]) => value !== state.version)
      .map(([value, label]) => el('option', { value, textContent: `+ ${label}` })));
  $('second').value = state.second;
}

function setVersions(version, second) {
  // Choosing the translation already on the right swaps the two.
  if (version === second) second = state.version;
  Object.assign(state, { version, second });
  fillVersions();
  save();
  hideBar(); // it may refer to a translation no longer shown
  renderReader();
}

async function refreshTranslations() {
  files = (await Translations.list()).sort();
  opened.clear();
  fillVersions();
  $('translations').replaceChildren(...(files.length
    ? files.map((name) => el('li', {}, `${Translations.label(name)} `, el('button', {
        textContent: 'Remove',
        onclick: async () => {
          if (!(await confirm(`Remove ${Translations.label(name)} from this device?`))) return;
          await Translations.remove(name);
          await refreshTranslations();
          save();
          renderReader();
        },
      })))
    : [el('li', { className: 'muted', textContent: 'None yet.' })]));
}

async function importTranslations(list) {
  const added = [], rejected = [];
  for (const file of list) {
    const name = file.name.replace(/\.xml$/i, '') + '.xml';
    const text = await file.text();
    const { books } = Translations.parse(text, manifest.books.map((b) => b.id));
    if (!Object.keys(books).length) { rejected.push(file.name); continue; }
    await Translations.save(name, text);
    added.push(name);
  }
  await refreshTranslations();
  setVersions(added[0] || state.version, state.second);
  const message = [added.length && `Added ${added.map(Translations.label).join(', ')}.`,
    rejected.length && `Not a Bible in the expected XML format: ${rejected.join(', ')}.`].filter(Boolean).join(' ');
  $('setmsg').textContent = message;
  if (!$('setdlg').open) $('setdlg').showModal();
}

// ---------------------------------------------------------- start

function wire() {
  wirePanel();
  $('book').onchange = (e) => go({ book: e.target.value, chapter: 1 });
  $('chapter').onchange = (e) => go({ book: state.book, chapter: +e.target.value });
  $('back').onclick = () => history.back();
  window.addEventListener('popstate', onPop);
  $('prev').onclick = () => step(-1);
  $('next').onclick = () => step(1);
  $('version').onchange = (e) => setVersions(e.target.value, state.second);
  $('second').onchange = (e) => setVersions(state.version, e.target.value);
  $('commentary').onchange = (e) => { state.commentary = e.target.value; save(); renderCommentary(); };
  $('findwork').oninput = renderShelf;
  $('allbooks').onclick = () => openWork('');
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

  let tapped = ''; // the translation the chosen verse was tapped in
  $('reader').onclick = (e) => {
    const span = e.target.closest('.v');
    if (!span || !+span.dataset.v || !getSelection().isCollapsed) return;
    state.verse = +span.dataset.v;
    tapped = span.closest('[data-version]')?.dataset.version || state.version;
    save();
    paintMarks();
    $('vref').textContent = refName(state.book, state.chapter, state.verse);
    $('versebar').hidden = false;
    renderCommentary();
  };
  for (const b of document.querySelectorAll('[data-hl]')) b.onclick = () => setMark({ hl: b.dataset.hl });
  $('closebar').onclick = hideBar;
  $('copy').onclick = async () => {
    const data = await bibleBook(state.book, tapped);
    await navigator.clipboard.writeText(
      `${verseText(data[state.chapter], state.verse)} (${refName(state.book, state.chapter, state.verse)}, ${versionLabel(tapped)})`);
    hideBar();
  };
  $('addnote').onclick = () => {
    $('notetitle').textContent = $('vref').textContent;
    $('notetext').value = marks[markKey()]?.note || '';
    $('notedlg').showModal();
  };
  $('notesave').onclick = () => { setMark({ note: $('notetext').value.trim() }); $('notedlg').close(); };
  $('notecancel').onclick = () => $('notedlg').close();

  $('settings').onclick = async () => {
    $('setmsg').textContent = '';
    $('setdlg').showModal();
    await refreshTranslations(); // picks up files copied into the folder by hand
  };
  // XML files can be dropped anywhere on the window.
  const dragsFiles = (e) => [...e.dataTransfer.types].includes('Files');
  document.addEventListener('dragover', (e) => { if (dragsFiles(e)) e.preventDefault(); });
  document.addEventListener('drop', (e) => {
    if (!dragsFiles(e)) return;
    e.preventDefault();
    importTranslations([...e.dataTransfer.files])
      .catch((err) => { $('setmsg').textContent = `Import failed: ${err}`; });
  });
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
  $('importbible').onchange = (e) => importTranslations([...e.target.files])
    .catch((err) => { $('setmsg').textContent = `Import failed: ${err}`; })
    .finally(() => { e.target.value = ''; });

  document.addEventListener('keydown', (e) => {
    if (e.target.closest('input, textarea, select, dialog')) return;
    if ((e.altKey && e.key === 'ArrowLeft') || (e.metaKey && e.key === '[')) {
      e.preventDefault();
      if (!$('back').disabled) history.back();
    }
    if ((e.metaKey || e.ctrlKey) && e.key === '\\') { e.preventDefault(); showPanel(settings.panelHidden); }
    if (e.altKey || e.metaKey || e.ctrlKey) return;
    if (e.key === 'ArrowLeft') step(-1);
    if (e.key === 'ArrowRight') step(1);
    if (e.key === 'Escape') hideBar();
  });
}

async function start() {
  applySettings();
  applyPanel();
  manifest = await load('manifest');
  const options = (list) => list.map((x) => el('option', { value: x.id, textContent: x.title || x.name }));
  $('book').append(...options(manifest.books));
  $('scope').append(el('option', { value: 'bible', textContent: 'Bible' }),
    ...optgroups([...manifest.commentaries.filter((c) => c.id !== 'luther'), ...manifest.library]));
  $('licences').append(...[
    ...Object.values(BUILT_IN).map((v) => ({ title: v.label, licence: v.notice })),
    ...manifest.commentaries, ...manifest.library,
  ].map((r) => el('li', { textContent: `${r.title}: ${r.licence}` })));
  const folder = await Translations.folder();
  $('folder').textContent = folder ? `You can also copy XML files into ${folder}` : '';
  await refreshTranslations().catch(() => fillVersions());
  wire();
  go({ book: state.book, chapter: state.chapter, verse: state.verse });
}

start().catch((err) => {
  $('reader').replaceChildren(el('p', { textContent: `Could not load the library: ${err.message}. Run scripts/build_content.py first.` }));
});
