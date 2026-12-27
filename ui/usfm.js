// Parsers for a user-supplied translation. Output matches ui/data/bible/<BOOK>.json.
'use strict';

const Importer = (() => {
  const strip = (s) => s
    .replace(/\\f\s+\S\s.*?\\f\*/g, '')
    .replace(/\\x\s.*?\\x\*/g, '')
    .replace(/\\\+?w\s+([^|\\]*)(?:\|[^\\]*)?\\\+?w\*/g, '$1')
    .replace(/\\\+?[a-z]+\d*(\*|\s|$)/g, '')
    .replace(/\s+/g, ' ')
    .trim();

  function usfm(text) {
    let code = null, chapter = null, para = null, verse = 0, style = ['p', 0];
    const chapters = {};
    const add = (raw) => {
      const s = strip(raw);
      if (!s || !chapter) return;
      if (!para) chapter.p.push(para = { k: style[0], l: style[1], r: [] });
      const last = para.r[para.r.length - 1];
      if (last && last[0] === verse) last[1] += ' ' + s;
      else para.r.push([verse, s]);
    };
    for (const line of text.replace(/\r/g, '').split('\n')) {
      const m = line.match(/^\\([a-z]+)(\d*)\s?(.*)$/);
      if (!m) { add(line); continue; }
      const [, tag, num, rest] = m;
      if (tag === 'id') code = rest.slice(0, 3).toUpperCase();
      else if (tag === 'c') {
        verse = 0; para = null; style = ['p', 0];
        chapter = chapters[parseInt(rest, 10)] = { p: [], n: [] };
      } else if (tag === 'v') {
        const v = rest.match(/^(\d+)\S*\s?(.*)$/);
        if (v) { verse = +v[1]; add(v[2]); }
      } else if (['p', 'm', 'pi', 'mi', 'nb', 'pc', 'q', 'qr', 'qc', 'li'].includes(tag)) {
        style = [tag[0] === 'q' ? 'q' : 'p', +num || 0];
        para = null; add(rest);
      } else if (['s', 'ms', 'sp', 'd'].includes(tag)) {
        if (chapter && strip(rest)) chapter.p.push({ k: 'h', l: 0, r: [[0, strip(rest)]] });
        para = null;
      } else if (tag === 'b') para = null;
      else if (!['h', 'toc', 'mt', 'ide', 'rem', 'sts'].includes(tag)) add(line);
    }
    return code && Object.keys(chapters).length ? { [code]: chapters } : {};
  }

  // One verse per line: "John 3:16 For God so loved..."
  function lines(text, findBook) {
    const books = {};
    for (const line of text.split(/\r?\n/)) {
      const m = line.match(/^\s*((?:[1-3]\s*)?[A-Za-z][A-Za-z .]*?)\s+(\d+):(\d+)\s+(.+)$/);
      const code = m && findBook(m[1]);
      if (!code) continue;
      const ch = ((books[code] ||= {})[+m[2]] ||= { p: [], n: [] });
      if (!ch.p.length) ch.p.push({ k: 'p', l: 0, r: [] });
      ch.p[0].r.push([+m[3], m[4].trim()]);
    }
    return books;
  }

  return { usfm, lines };
})();
