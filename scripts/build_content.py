#!/usr/bin/env python3
"""Convert the sources in content-raw/ into the JSON the app reads (ui/data/)."""
import html
import json
import pathlib
import re
import shutil
import xml.etree.ElementTree as ET
import zipfile

ROOT = pathlib.Path(__file__).resolve().parent.parent
RAW = ROOT / "content-raw"
OUT = ROOT / "ui" / "data"

CODES = """GEN EXO LEV NUM DEU JOS JDG RUT 1SA 2SA 1KI 2KI 1CH 2CH EZR NEH EST JOB PSA PRO
ECC SNG ISA JER LAM EZK DAN HOS JOL AMO OBA JON MIC NAM HAB ZEP HAG ZEC MAL MAT MRK LUK JHN
ACT ROM 1CO 2CO GAL EPH PHP COL 1TH 2TH 1TI 2TI TIT PHM HEB JAS 1PE 2PE 1JN 2JN 3JN JUD REV""".split()

COMMENTARIES = [
    ("tyndale", "Study notes", "Tyndale Open Study Notes", "tyndale.json",
     "Tyndale Open Study Notes © Tyndale House Publishers. CC BY-SA 4.0. "
     "Converted to JSON by the Free Use Bible API and reformatted for this app."),
    ("henry", "Commentaries", "Matthew Henry", "matthew-henry.json", "Public domain."),
    ("calvin", "Commentaries", "Calvin's Commentaries", "john-calvin.json", "Public domain (Calvin Translation Society)."),
    ("jfb", "Commentaries", "Jamieson, Fausset & Brown", "jfb.json", "Public domain."),
    ("geneva", "Study notes", "Geneva Bible Notes", "geneva.json", "Public domain."),
    ("gill", "Commentaries", "John Gill", "gill.json", "Public domain."),
    ("kd", "Commentaries", "Keil & Delitzsch (Old Testament)", "keil-delitzsch.json", "Public domain."),
    ("tsk", "Cross-references", "Treasury of Scripture Knowledge (cross-references)", "tsk.json", "Public domain."),
]


def dump(path, obj):
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(obj, ensure_ascii=False, separators=(",", ":")), encoding="utf-8")


# ---------------------------------------------------------------- Bible (USFM)

def clean_inline(s, notes, ref):
    def footnote(m):
        body = re.sub(r"\\fr\s+\S+", "", m.group(1))
        body = re.sub(r"\\\+?[a-z]+\d*\*?", "", body)
        notes.append([ref, " ".join(body.split())])
        return ""

    s = re.sub(r"\\f\s+\S\s(.*?)\\f\*", footnote, s)
    s = re.sub(r"\\x\s.*?\\x\*", "", s)
    s = re.sub(r"\\\+?w\s+([^|\\]*)(?:\|[^\\]*)?\\\+?w\*", r"\1", s)
    s = re.sub(r"\\\+?[a-z]+\d*(\*|\s)", "", s)
    return re.sub(r"[ \t]+", " ", s)


def parse_usfm(text):
    name, chapters, chapter, para, verse = "", {}, None, None, 0
    style = ("p", 0)

    def new_para(kind, level=0):
        nonlocal para
        para = {"k": kind, "l": level, "r": []}
        chapter["p"].append(para)

    def add(s):
        s = clean_inline(s, chapter["n"], verse)
        if not s.strip():
            return
        if para is None:
            new_para(*style)
        if para["r"] and para["r"][-1][0] == verse:
            para["r"][-1][1] += " " + s.strip()
        else:
            para["r"].append([verse, s.strip()])

    # A footnote may wrap over lines; join continuation lines to their marker.
    lines = []
    for line in text.splitlines():
        if line.startswith("\\") or not lines:
            lines.append(line)
        else:
            lines[-1] += " " + line

    for line in lines:
        m = re.match(r"\\([a-z]+)(\d*)\s?(.*)", line)
        if not m:
            continue
        tag, num, rest = m.groups()
        if tag == "h":
            name = rest.strip()
        elif tag == "c":
            verse, para, style = 0, None, ("p", 0)
            chapter = chapters[rest.strip()] = {"p": [], "n": []}
        elif chapter is None:
            continue
        elif tag == "v":
            vm = re.match(r"(\d+)\S*\s?(.*)", rest)
            verse = int(vm.group(1))
            add(vm.group(2))
        elif tag in ("p", "m", "pi", "mi", "nb", "pc", "pmo", "q", "qr", "qc", "li"):
            style = ("q" if tag.startswith("q") else "p", int(num or (1 if tag in ("q", "pi", "li") else 0)))
            para = None
            if rest.strip():
                add(rest)
        elif tag in ("s", "ms", "sp", "d", "qa"):
            title = clean_inline(rest, chapter["n"], verse).strip()
            if title:
                chapter["p"].append({"k": "h", "l": 0, "r": [[0, title]]})
            para = None
        elif tag == "b":
            para = None
        else:  # inline marker at the start of a line, e.g. \wj or \w
            add(line)
    return name, chapters


def build_bible(archive, edition, folder):
    books = {}
    with zipfile.ZipFile(RAW / archive) as z:
        for member in z.namelist():
            m = re.match(rf"\d+-([0-9A-Z]{{3}}){edition}\.usfm$", member)
            if m and m.group(1) in CODES:
                code = m.group(1)
                # The KJV marks its paragraphs with a pilcrow as well as with USFM.
                name, chapters = parse_usfm(z.read(member).decode("utf-8-sig").replace("¶ ", ""))
                dump(OUT / folder / f"{code}.json", chapters)
                books[code] = {"id": code, "name": name, "chapters": len(chapters)}
    missing = [c for c in CODES if c not in books]
    assert not missing, f"missing books: {missing}"
    return [books[c] for c in CODES]


# ---------------------------------------------------------------- Commentaries

def flat(node):
    """All text inside a Free Use Bible API content node."""
    if node is None:
        return ""
    if isinstance(node, str):
        return node
    if isinstance(node, list):
        return "\n".join(t for t in (flat(n) for n in node) if t)
    return flat(node.get("text") or node.get("content") or node.get("heading"))


def tidy(text):
    """Drop footnote markers whose footnotes the source does not supply."""
    return re.sub(r" ?(?:\{[a-z]{1,2}\}|\[\d+\])", "", text).strip()


def build_commentaries():
    resources, profiles = [], []
    for rid, group, title, filename, licence in COMMENTARIES:
        data = json.loads((RAW / filename).read_text(encoding="utf-8"))
        present = []
        for book in data["books"]:
            if book["id"] not in CODES:
                continue
            chapters = {}
            for item in book["chapters"]:
                ch = item["chapter"]
                chapters[str(ch["number"])] = {
                    "i": tidy(flat(ch.get("introduction"))),
                    "v": [[c.get("number", 0), tidy(flat(c))] for c in ch["content"] if flat(c)],
                }
            dump(OUT / "comm" / rid / f"{book['id']}.json",
                 {"i": tidy(flat(book.get("introduction"))), "c": chapters})
            present.append(book["id"])
        resources.append({"id": rid, "group": group, "title": title, "licence": licence, "books": present})
        if rid == "tyndale":
            for p in data.get("profiles") or []:
                text = flat(p["content"]).removeprefix(p["subject"]).strip()
                profiles.append({"title": p["subject"], "text": text})
    return resources, profiles


# ---------------------------------------------------------------- Books

def gutenberg_body(filename):
    text = (RAW / filename).read_text(encoding="utf-8-sig").replace("\r\n", "\n")
    start = re.search(r"^\*\*\* START OF.*$", text, re.M)
    end = re.search(r"^\*\*\* END OF.*$", text, re.M)
    return text[start.end():end.start()]


def reflow(block):
    """Undo hard wrapping: blank lines separate paragraphs."""
    return "\n\n".join(" ".join(p.split()) for p in re.split(r"\n\s*\n", block) if p.strip())


def build_luther():
    body = gutenberg_body("luther-galatians.txt")
    heads = list(re.finditer(r"^CHAPTER ([1-6])\s*$", body, re.M))
    assert len(heads) == 6, "Galatians should have six chapters"
    preface = reflow(body[body.index("PREFACE"):heads[0].start()])
    sections = [{"title": "Preface", "text": preface}]
    chapters = {}
    for i, head in enumerate(heads):
        n = head.group(1)
        chunk = body[head.end():heads[i + 1].start() if i + 1 < len(heads) else len(body)]
        sections.append({"title": f"Galatians {n}", "text": reflow(chunk), "ref": ["GAL", int(n)]})
        verses = list(re.finditer(r"^  VERSE (\d+)", chunk, re.M))
        grouped = {}
        for j, v in enumerate(verses):
            end = verses[j + 1].start() if j + 1 < len(verses) else len(chunk)
            num = int(v.group(1))
            grouped[num] = "\n\n".join(filter(None, [grouped.get(num), reflow(chunk[v.start():end])]))
        chapters[n] = {"i": "", "v": sorted(grouped.items())}
    dump(OUT / "comm" / "luther" / "GAL.json", {"i": preface, "c": chapters})
    dump(OUT / "books" / "luther.json", {"sections": sections})


ROMAN = {"I": 1, "V": 5, "X": 10, "L": 50, "C": 100}


def roman(s):
    total = 0
    for i, c in enumerate(s):
        v = ROMAN[c]
        total += -v if i + 1 < len(s) and ROMAN[s[i + 1]] > v else v
    return total


def title_case(s):
    small = {"a", "an", "and", "as", "at", "be", "by", "for", "from", "in", "is", "it",
             "of", "on", "or", "the", "to", "with"}
    words = s.lower().split()
    return " ".join(w if i and w in small else w[:1].upper() + w[1:] for i, w in enumerate(words))


def institutes_volume_1():
    body = gutenberg_body("institutes-1.txt")
    main, _, notes = body.partition("\nFOOTNOTES\n")
    footnotes = {}
    parts = re.split(r"^ {1,6}(\d+) (?=\S)", notes, flags=re.M)
    for num, text in zip(parts[1::2], parts[2::2]):
        footnotes[num] = " ".join(text.split())

    heads = list(re.finditer(r"^(?:BOOK ([IVX]+)\..*|Chapter ([IVXL]+)\. .*)$", main, re.M))
    out, book = [], 0
    for i, h in enumerate(heads):
        if h.group(1):
            book = roman(h.group(1))
            continue
        chunk = main[h.start():heads[i + 1].start() if i + 1 < len(heads) else len(main)]
        heading, _, rest = chunk.partition("\n\n")
        heading = " ".join(heading.split()).split(". ", 1)[1].rstrip(".")
        used = [f"({n}) {footnotes[n]}" for n in re.findall(r"\((\d+)\)", rest) if n in footnotes]
        out.append((book, roman(h.group(2)), heading, reflow(rest), used))
    return out


def institutes_volume_2():
    body = gutenberg_body("institutes-2.txt")
    main = body[:body.index("END OF THE INSTITUTES.")]
    footnotes = {}
    for m in re.finditer(r"^Footnote (\d+):\n\n(.*?)(?=^Footnote \d+:|^ {20,}(?:CHAPTER|BOOK) |^ +INDEX|\Z)",
                         body, re.M | re.S):
        footnotes[m.group(1)] = " ".join(m.group(2).split())
    main = re.sub(r"^Footnote \d+:\n\n(?:  .*\n|\n(?=  ))+", "", main, flags=re.M)

    heads = list(re.finditer(r"^ {20,}(?:BOOK ([IVX]+)\.|CHAPTER ([IVXL]+)\.)\s*$", main, re.M))
    out, book = [], 3
    for i, h in enumerate(heads):
        if h.group(1):
            book = roman(h.group(1))
            continue
        chunk = main[h.end():heads[i + 1].start() if i + 1 < len(heads) else len(main)]
        heading, _, rest = chunk.lstrip("\n").partition("\n\n")
        heading = title_case(" ".join(heading.split()).rstrip("."))
        used = [f"[{n}] {footnotes[n]}" for n in re.findall(r"\[(\d+)\]", rest) if n in footnotes]
        out.append((book, roman(h.group(2)), heading, reflow(rest), used))
    return out


# The abbreviations in the Institutes' footnotes, which also cite Plato, Cicero, the Fathers and the Apocrypha.
OLD_BOOKS = dict(zip(CODES, """Gen,Genesis|Exod,Ex,Exodus|Lev,Levit|Numb,Num|Deut|Josh,Joshua|Judg,Judges|Ruth|1 Sam|2 Sam|
    1 Kings|2 Kings|1 Chron|2 Chron|Ezra|Neh|Esther|Job|Psalm,Ps|Prov|Eccles,Eccl|Cant|Isaiah,Isa,Is|Jer,Jerem,Jeremiah|
    Lam|Ezek,Ezekiel|Dan,Daniel|Hos,Hosea|Joel|Amos|Obad|Jonah|Micah,Mic|Nah|Hab|Zeph|Hag,Haggai|Zech|Mal|Matt|Mark|
    Luke|John|Acts|Rom|1 Cor|2 Cor|Gal|Ephes,Eph|Phil,Philip|Col|1 Thess,1 Thes|2 Thess,2 Thes|1 Tim|2 Tim|Titus,Tit|
    Philem|Heb,Hebrews|James|1 Peter,1 Pet|2 Peter,2 Pet|1 John|2 John|3 John|Jude|Rev""".replace("\n    ", "").split("|")))
OLD_NAMES = {abbr: code for code, abbrs in OLD_BOOKS.items() for abbr in abbrs.split(",")}
OLD_PLACE = r"([ivxlc]+)[.,:]? ?(\d+(?:(?:, ?|[-‐])\d+)*)"
OLD_REF = re.compile(rf"(?<!\w)({'|'.join(sorted(OLD_NAMES, key=len, reverse=True))})[.,]? "
                     rf"{OLD_PLACE}(?:[;,.] {OLD_PLACE})*(?!\w)")


def modern_refs(text, names, verses):
    """"Ephes. ii. 12; iv. 3" -> "Ephesians 2:12; 4:3", if the KJV has every verse named."""
    def convert(m):
        code = OLD_NAMES[m.group(1)]
        places = [(roman(c.upper()), v) for c, v in re.findall(OLD_PLACE, m.group(0)[m.end(1) - m.start():])]
        if any(int(v) not in verses[code].get(c, ()) for c, listed in places for v in re.findall(r"\d+", listed)):
            return m.group(0)
        return f"{names[code]} " + "; ".join(f"{c}:{v}" for c, v in places)
    return OLD_REF.sub(convert, text)


def kjv_verses():
    """{"GEN": {1: {1, 2, ...}}}"""
    found = {}
    for code in CODES:
        chapters = json.loads((OUT / "kjv" / f"{code}.json").read_text(encoding="utf-8"))
        found[code] = {int(n): {v for p in c["p"] for v, _ in p["r"] if v} for n, c in chapters.items()}
    return found


def build_institutes(verses):
    names = dict(zip(CODES, OSIS.values()))
    chapters = [(*c, [modern_refs(n, names, verses) for n in notes])
                for *c, notes in institutes_volume_1() + institutes_volume_2()]
    counts = {b: [c for bk, c, *_ in chapters if bk == b] for b in (1, 2, 3, 4)}
    for b, total in {1: 18, 2: 17, 3: 25, 4: 20}.items():
        assert counts[b] == list(range(1, total + 1)), f"Book {b}: got chapters {counts[b]}"
    sections = [{"title": f"{b}.{c} {title}", "group": f"Book {b}", "text": text, "notes": notes}
                for b, c, title, text, notes in chapters]
    dump(OUT / "books" / "institutes.json", {"sections": sections})


def knox_sections(group, chunk, heading):
    """Split one part of Knox at its headings; footnotes are set apart."""
    sections = []
    title, paras, notes = group, [], []

    def flush():
        if paras:
            sections.append({"title": title, "group": group, "text": "\n\n".join(paras), "notes": list(notes)})
            paras.clear()
            notes.clear()

    for block in re.split(r"\n\s*\n", chunk):
        flat_block = " ".join(block.split()).replace("_", "")
        if not flat_block:
            continue
        found = re.match(heading, flat_block)
        if found:
            flush()
            title = re.sub(r"\[\d+\]", "", found.group(1)).replace(".--", ", ").strip(" .")
        elif re.match(r"\s+\[\d+\]", block.strip("\n")):
            notes.append(flat_block)
        else:
            paras.append(flat_block)
    flush()
    return sections


def build_knox():
    body = gutenberg_body("knox-history.txt")
    marks = [("Book First: 1422-1558", r"^BOOK FIRST\."), ("Book Second: 1558-1559", r"^BOOK SECOND\."),
             ("Book Third: 1559-1561", r"^BOOK THIRD\."), ("Book Fourth: 1561-1564", r"^BOOK FOURTH\."),
             ("Knox's Confession", r"^KNOX'S CONFESSION\.\["), ("The Book of Discipline", r"^THE BOOK OF DISCIPLINE\.\["),
             ("Glossary", r"^GLOSSARY$"), ("", r"^INDEX\.$")]
    starts = [re.search(pattern, body, re.M) for _, pattern in marks]
    missing = [pattern for (_, pattern), m in zip(marks, starts) if not m]
    assert not missing, f"Knox headings not found: {missing}"
    sections = []
    for i, (group, _) in enumerate(marks[:-1]):
        chunk = body[starts[i].end():starts[i + 1].start()]
        if group == "Glossary":
            text = "\n".join(" ".join(line.split()) for line in chunk.split("\n"))
            text = re.sub(r"\n{3,}", "\n\n", text).strip()
            sections.append({"title": "Glossary of Scots words", "group": group, "text": text, "notes": []})
            continue
        # Drop what is left of the part's own heading line.
        chunk = chunk.partition("\n")[2]
        heading = r"\[Sidenote: (.*)\]$" if group.startswith("Book ") else r"((?:[IVXL]+\.|The Preface)[^.]{0,90}\.)(?:\[\d+\])?$"
        if group == "Knox's Confession":
            # Its headings read "Of God.--Cap. I."
            heading = r"((?:The Preface|.{3,160}--Cap\. [IVXL]+)\.)(?:\[\d+\])?$"
        sections += knox_sections(group, chunk, heading)
    dump(OUT / "books" / "knox.json", {"sections": sections})
    return len(sections)


# ---------------------------------------------------------------- Confessions

OSIS = dict(zip("""Gen Exod Lev Num Deut Josh Judg Ruth 1Sam 2Sam 1Kgs 2Kgs 1Chr 2Chr Ezra Neh Esth Job Ps Prov
    Eccl Song Isa Jer Lam Ezek Dan Hos Joel Amos Obad Jonah Mic Nah Hab Zeph Hag Zech Mal Matt Mark Luke John
    Acts Rom 1Cor 2Cor Gal Eph Phil Col 1Thess 2Thess 1Tim 2Tim Titus Phlm Heb Jas 1Pet 2Pet 1John 2John 3John
    Jude Rev""".split(), """Genesis,Exodus,Leviticus,Numbers,Deuteronomy,Joshua,Judges,Ruth,1 Samuel,2 Samuel,
    1 Kings,2 Kings,1 Chronicles,2 Chronicles,Ezra,Nehemiah,Esther,Job,Psalm,Proverbs,Ecclesiastes,Song,Isaiah,
    Jeremiah,Lamentations,Ezekiel,Daniel,Hosea,Joel,Amos,Obadiah,Jonah,Micah,Nahum,Habakkuk,Zephaniah,Haggai,
    Zechariah,Malachi,Matthew,Mark,Luke,John,Acts,Romans,1 Corinthians,2 Corinthians,Galatians,Ephesians,
    Philippians,Colossians,1 Thessalonians,2 Thessalonians,1 Timothy,2 Timothy,Titus,Philemon,Hebrews,James,
    1 Peter,2 Peter,1 John,2 John,3 John,Jude,Revelation""".replace("\n    ", "").split(",")))
assert len(OSIS) == 66


# Plain misprints in the digital copies. Old spellings are left alone.
MISPRINTS = {
    "heidelberg": {"great commandmen;": "great commandment;", "thon": "thou", "unto ns": "unto us",
                   "teach ns": "teach us", "maintain arid promote": "maintain and promote",
                   "idolatry].)": "idolatry]."},
    "belgic": {"by Mm": "by him", "npon": "upon", "tbeir": "their", "sonls": "souls", "Jesns": "Jesus",
               "theii": "their", "Prov. viii. 12, 22": "Proverbs 8:12, 22", "Act. xiv. 16,. 17": "Acts 14:16, 17",
               "Eph. ii. 8, 9, 10": "Ephesians 2:8, 9, 10", "Jud. 8 et 10": "Jude 1:8, 10"},
    "larger": {"comesthbut": "cometh but"},
    "baptist": {"Phillippians": "Philippians", "decreeto": "decree to", "Righteousnnss": "Righteousness",
                "justication": "justification", "New Tement": "New Testament", "Consciencey": "Conscience"},
}


def dump_confession(name, book):
    for section in book["sections"]:
        for wrong, right in MISPRINTS.get(name, {}).items():
            pattern = rf"(?<!\w){re.escape(wrong)}(?!\w)"
            section["title"] = re.sub(pattern, right, section["title"])
            section["text"] = re.sub(pattern, right, section["text"])
            section["notes"] = [re.sub(pattern, right, n) for n in section.get("notes", [])]
    dump(OUT / "books" / f"{name}.json", book)


def osis_text(refs):
    """"Rom.11.36-Rom.11.38,Ps.73" -> "Romans 11:36–38; Psalm 73", which the app turns into links."""
    out = []
    for ref in refs.split(","):
        first, _, last = ref.strip().partition("-")
        book, *start = first.split(".")
        text = f"{OSIS[book]} {':'.join(start)}"
        if last:
            other, *end = last.split(".")
            assert other == book, ref
            text += "–" + (end[-1] if end[:-1] == start[:-1] else ":".join(end))
        out.append(text)
    return "; ".join(out)


def proofs(item, label):
    return [f"{label} [{p['Id']}] " + "; ".join(map(osis_text, p["References"]))
            for p in sorted(item.get("Proofs") or [], key=lambda p: p["Id"])]


def creeds_json(filename):
    return json.loads((RAW / filename).read_text(encoding="utf-8"))["Data"]


def build_chapters(filename, out, count):
    """A confession in chapters and numbered sections."""
    chapters = creeds_json(filename)
    assert [int(c["Chapter"]) for c in chapters] == list(range(1, count + 1)), filename
    sections = [{
        "title": f"{c['Chapter']}. {c['Title']}",
        "text": "\n\n".join(f"{x['Section']}. {x.get('ContentWithProofs') or x['Content']}" for x in c["Sections"]),
        "notes": [n for x in c["Sections"] for n in proofs(x, f"Section {x['Section']}")],
    } for c in chapters]
    dump_confession(out, {"notesTitle": "Scripture proofs", "sections": sections})


def build_questions(filename, out, count):
    """A catechism, ten questions to a page."""
    items = creeds_json(filename)
    assert [q["Number"] for q in items] == list(range(1, count + 1)), filename
    sections = []
    for i in range(0, count, 10):
        page = items[i:i + 10]
        sections.append({
            "title": f"Questions {page[0]['Number']}–{page[-1]['Number']}",
            "text": "\n\n".join(f"Q. {q['Number']}. {q['Question']}\n\nA. {q.get('AnswerWithProofs') or q['Answer']}"
                                for q in page),
            "notes": [n for q in page for n in proofs(q, f"Q. {q['Number']}")],
        })
    dump_confession(out, {"notesTitle": "Scripture proofs", "sections": sections})


def schaff_part(div_id):
    """One confession from CCEL's edition of Schaff, as XML."""
    source = (RAW / "schaff-creeds-3.xml").read_text(encoding="utf-8")
    start = source.rindex("<div2", 0, source.index(f'id="{div_id}">'))
    return ET.fromstring(source[start:source.index("</div2>", start) + len("</div2>")])


def schaff_ref(node):
    """"Rom. iii. 19" -> "Romans 3:19". The tag gives the book; its chapter is not always right."""
    printed = " ".join("".join(node.itertext()).split())

    def verses(text):
        return re.sub(r"\s*,\s*", ", ", text).strip(", ")

    target = re.match(r"Bible:(\w+)\.(\d+)", node.get("osisRef") or "")
    if not target or target.group(1) not in OSIS:
        return printed
    book, chapter = OSIS[target.group(1)], target.group(2)
    full = re.search(r"(?:^|\s)([ivxlc]+)[.,:]? (\d[\d, –-]*)$", printed.rstrip(". "))
    if full:
        return f"{book} {roman(full.group(1).upper())}:{verses(full.group(2))}"
    verse = re.match(r"(?:vers?|Jude?)\. (\d[\d, –-]*)$", printed.rstrip(". "))
    if verse:
        return f"{book} {chapter}:{verses(verse.group(1))}"
    whole = re.search(r"\s([ivxl]+)$", printed.rstrip(". "))
    return f"{book} {roman(whole.group(1).upper())}" if whole else printed


def schaff_text(node, notes=None):
    """Text of a node. Footnotes go into `notes`, leaving a number, or are dropped."""
    def walk(n):
        parts = [n.text or ""]
        for child in n:
            if child.tag == "note":
                if notes is not None:
                    notes.append(schaff_text(child))
                    parts.append(f" [{len(notes)}]")
            elif child.tag == "scripRef":
                parts.append(schaff_ref(child))
            else:
                parts.append(walk(child))
            parts.append(child.tail or "")
        return "".join(parts)
    return re.sub(r" ([;,.:?])", r"\1", " ".join(walk(node).replace("\u00ad", "").split()))


def schaff_rows(div_id):
    """(original cell, English cell, is a heading, continues the paragraph before) for each table row."""
    for row in schaff_part(div_id).iter("tr"):
        cells = row.findall("td")
        if len(cells) == 2:
            style = cells[1].get("style") or ""
            yield cells[0], cells[1], "text-align:center" in style, "text-indent" not in style


LORDS_DAYS = [1, 3, 6, 9, 12, 16, 20, 24, 26, 27, 29, 31, 33, 35, 37, 40, 45, 46, 50, 53, 54, 57, 59, 62, 65, 69,
              72, 75, 78, 80, 83, 86, 88, 92, 96, 99, 101, 103, 104, 105, 108, 110, 112, 113, 116, 120, 122, 123,
              124, 125, 126, 127]


def build_heidelberg():
    questions, notes, part, number = {}, {}, None, 0
    for _, cell, heading, continues in schaff_rows("iv.vi"):
        found = []
        text = schaff_text(cell, found)
        if heading:
            q = re.match(r"\(?Question ?(\d+)\.", text)
            if q:
                number, part = int(q.group(1)), "q"
                questions[number] = {"q": [], "a": []}
            elif text.startswith("Answer"):
                part = "a"
        elif text and number:
            paras = questions[number][part]
            if continues and paras:
                paras[-1] += " " + text
            else:
                paras.append(text)
        if found and number:
            notes.setdefault(number, []).extend(found)
    assert list(questions) == list(range(1, 130)), "Heidelberg should have 129 questions"
    assert all(q["q"] and q["a"] for q in questions.values()), "Heidelberg: empty question or answer"
    assert len(LORDS_DAYS) == 52
    sections = []
    for day, (first, after) in enumerate(zip(LORDS_DAYS, LORDS_DAYS[1:] + [130]), 1):
        numbers = range(first, after)
        sections.append({
            "title": f"Lord's Day {day} (Question{'s' if len(numbers) > 1 else ''} "
                     f"{first}{f'–{after - 1}' if len(numbers) > 1 else ''})",
            "group": "Introduction" if first < 3 else "Part 1: Man's misery" if first < 12
                     else "Part 2: Man's redemption" if first < 86 else "Part 3: Thankfulness",
            "text": "\n\n".join(f"Q. {n}. {' '.join(questions[n]['q'])}\n\nA. " + "\n\n".join(questions[n]["a"])
                                for n in numbers),
            "notes": [f"Q. {n} [{i}] {note}" for n in numbers for i, note in enumerate(notes.get(n, []), 1)],
        })
    dump_confession("heidelberg", {"sections": sections})


def build_belgic():
    articles, current = [], None
    for original, cell, heading, continues in schaff_rows("iv.viii"):
        found = []
        text = schaff_text(cell, found)
        article = heading and re.match(r"Art\. ([IVXL]+)\.$", text)
        if article:
            current = {"n": roman(article.group(1)), "title": [], "paras": [], "proofs": [], "notes": []}
            articles.append(current)
        elif current and heading and not current["paras"]:
            current["title"].append(text)
        elif current and text:
            if continues and current["paras"]:
                current["paras"][-1] += " " + text
            else:
                current["paras"].append(text)
        if current:
            # The proof texts hang on the French column; keep the references, not the French remarks.
            for note in original.iter("note"):
                current["proofs"] += [schaff_ref(r) for r in note.iter("scripRef")]
            current["notes"] += found
    assert [a["n"] for a in articles] == list(range(1, 38)), "Belgic should have 37 articles"
    sections = []
    for a in articles:
        # Misprints in the source's scan.
        title = re.sub(r"\bOP\b", "OF", " ".join(a["title"])).replace(" PROM ", " FROM ").replace("CHRIST' ", "CHRIST'S ")
        assert title and a["paras"], f"Belgic article {a['n']} is empty"
        sections.append({"title": f"{a['n']}. {title_case(title.rstrip('.'))}", "text": "\n\n".join(a["paras"]),
                         "notes": list(filter(None, ["; ".join(dict.fromkeys(a["proofs"]))]))
                         + [f"[{i}] {n}" for i, n in enumerate(a["notes"], 1)]})
    dump_confession("belgic", {"notesTitle": "Scripture proofs and notes", "sections": sections})


def build_dort():
    sections, started, counts = [], False, []
    for p in schaff_part("iv.xvi").iter("p"):
        notes = sections[-1]["notes"] if sections else []
        text = schaff_text(p, notes)
        if re.search(r"HEADS? OF DOCTRINE\.$", text):
            sections.append({"title": title_case(text.rstrip(".")), "text": [], "notes": []})
            counts.append(0)
        elif not sections or not text:
            continue
        elif text == "Conclusion.":
            sections.append({"title": "Conclusion", "text": [], "notes": []})
        elif not sections[-1]["text"] and sections[-1]["title"] != "Conclusion" and text.startswith("Of "):
            sections[-1]["title"] += ": " + text.rstrip(".")
        else:
            article = re.match(r"A[re]t\. ([IVXL]+)\. ", text)
            if article:
                counts[-1] += 1
                assert roman(article.group(1)) == counts[-1], f"Dort: {text[:40]}"
                text = f"Article {counts[-1]}. {text[article.end():]}"
            sections[-1]["text"].append(text)
    assert counts == [18, 9, 17, 15], f"Dort articles: {counts}"
    for s in sections:
        s["text"] = "\n\n".join(s["text"])
        s["notes"] = [f"[{i}] {n}" for i, n in enumerate(s["notes"], 1)]
    dump_confession("dort", {"sections": sections})


def build_articles():
    page = (RAW / "articles-1863.html").read_text(encoding="utf-8")
    page = re.sub(r"<(style|script)\b.*?</\1>", "", page, flags=re.S)
    page = re.sub(r"</(?:p|li|td|tr|div|h\d|dd)>|<br[^>]*>", "\n", page)
    # Attribute values may hold markup of their own, so skip over quoted strings.
    page = html.unescape(re.sub(r"""<(?:[^>"']|"[^"]*"|'[^']*')*>""", "", page))
    lines = [" ".join(line.replace("\u200b", "").split()) for line in page.split("\n")]
    lines = [line for line in lines if line]
    begin, end = lines.index("His Majesty's Declaration."), lines.index("A Table of the Articles.")
    sections = []
    for line in lines[begin:end]:
        if line.isupper():
            line = title_case(line)
        line = re.sub(r"^[A-Z]{2,}(?=[ ,])", lambda m: m.group(0).capitalize(), line)  # drop capitals
        head = re.match(r"([IVXL]+)\. (.+?)\.?$", line)
        if head and len(line) < 130:
            title = head.group(2).replace("Unworthincss", "Unworthiness")
            sections.append({"title": f"{roman(head.group(1))}. {title}", "text": []})
        elif line in ("His Majesty's Declaration.", "The Ratification."):
            sections.append({"title": line.rstrip("."), "text": []})
        else:
            sections[-1]["text"].append(line)
    numbers = [int(s["title"].split(".")[0]) for s in sections[1:-1]]
    assert numbers == list(range(1, 40)), f"Articles found: {numbers}"
    for s in sections:
        text, previous = "", ""
        for line in s["text"]:  # keep the lists of books and homilies as lines
            text += ("" if not text else "\n" if len(line) < 80 and len(previous) < 80 else "\n\n") + line
            previous = line
        s["text"] = text
    # The transcription repeats part of Article 26 where the page turns.
    twenty_six = sections[26]
    repeated = re.search(r"diminished from such as (chief authority in the Ministration.*?diminished from such as )",
                         twenty_six["text"], re.S)
    assert twenty_six["title"].startswith("26.") and repeated, "Article 26 has changed"
    twenty_six["text"] = twenty_six["text"].replace(repeated.group(1), "", 1)
    assert twenty_six["text"].count("we may use their Ministry") == 1
    dump_confession("articles", {"sections": sections})


REF = re.compile(rf"(?<!\w)({'|'.join(sorted(OSIS.values(), key=len, reverse=True))}) "
                 r"(\d+)(?!\w)(?::(\d+(?:(?:, ?|–|-)\d+(?::\d+)?(?![\w:]))*))?")


def verses_cited(code, chapter, listed, verses):
    """Every (chapter, verse) in "19–20", "26, 27", "19–2:3" or, with nothing listed, the whole chapter."""
    if not listed and chapter not in verses[code] and len(verses[code]) == 1:  # "2 John 8"
        chapter, listed = 1, str(chapter)
    if not listed:
        return [(chapter, v) for v in sorted(verses[code].get(chapter, ()))]
    out, last = [], None
    for mark, c, v in re.findall(r"(^|, ?|–|-)(?:(\d+):)?(\d+)", listed):
        here = (int(c or (last[0] if last else chapter)), int(v))
        if mark in ("–", "-"):
            out += [(n, x) for n in range(last[0], here[0] + 1) for x in sorted(verses[code].get(n, ()))
                    if last < (n, x) <= here]
        elif here[1] in verses[code].get(here[0], ()):
            out.append(here)
        last = here
    return out


def build_citations(works, verses):
    """An index from verse to confession: cited/<BOOK>.json, {chapter: {verse: [[work, section, label,
    paragraph, text to mark]]}}. Returns the number of references found in each work."""
    codes = dict(zip(OSIS.values(), CODES))
    index, counts = {}, {}
    for work in works:
        sections = json.loads((OUT / "books" / f"{work}.json").read_text(encoding="utf-8"))["sections"]
        for i, section in enumerate(sections):
            paras = re.split(r"\n\n+", section["text"])
            found = []  # (text holding references, label, paragraph, text to mark)
            for note in section.get("notes", []):
                proof = re.match(r"(Section|Q\.) (\d+) (\[\d+\]) ", note)
                if not proof:
                    found.append((note, "", 0, ""))
                    continue
                kind, number, mark = proof.groups()
                start = next(n for n, t in enumerate(paras)
                             if t.startswith(f"{number}. " if kind == "Section" else f"Q. {number}. "))
                at = next((n for n in range(start, len(paras)) if mark in paras[n]), None)
                assert at is not None, f"{work}: no place for {note}"
                found.append((note[proof.end():], f"{kind} {number}", at, mark))
            label = ""
            for n, text in enumerate(paras):
                heading = re.match(r"Article \d+(?=\.)|Q\. \d+(?=\.)", text)
                label = heading.group(0) if heading else label
                # In running text only a chapter and verse is surely a reference.
                found += [(m.group(0), label, n, m.group(0)) for m in REF.finditer(text) if m.group(3)]
            for text, label, para, mark in found:
                for m in REF.finditer(text):
                    counts[work] = counts.get(work, 0) + 1
                    code = codes[m.group(1)]
                    cited = verses_cited(code, int(m.group(2)), m.group(3), verses)
                    if not cited:
                        print(f"{work}, {section['title']}: no such verse, {m.group(0)}")
                    for chapter, verse in cited:
                        places = index.setdefault(code, {}).setdefault(chapter, {}).setdefault(verse, [])
                        if [work, i, label, para, mark] not in places:
                            places.append([work, i, label, para, mark])
    for code in CODES:
        dump(OUT / "cited" / f"{code}.json", index.get(code, {}))
    return counts


def build_confessions(verses):
    build_articles()
    build_heidelberg()
    build_belgic()
    build_dort()
    build_chapters("westminster-confession.json", "westminster", 33)
    build_questions("westminster-larger.json", "larger", 196)
    build_questions("westminster-shorter.json", "shorter", 107)
    build_chapters("baptist-1689.json", "baptist", 32)
    group = "Confessions and catechisms"
    schaff = ("Public domain. Source: Philip Schaff, The Creeds of Christendom, vol. 3, "
              "from the Christian Classics Ethereal Library (ccel.org).")
    creeds = "Public domain. Source: Creeds.json (github.com/NonlinearFruit/Creeds.json)."
    works = [{"id": i, "group": group, "title": t, "author": a, "year": y, "licence": licence} for i, t, a, y, licence in [
        ("belgic", "Belgic Confession", "Guido de Brès", "1561", schaff),
        ("heidelberg", "Heidelberg Catechism", "Zacharias Ursinus and others", "1563", schaff),
        ("articles", "Thirty-Nine Articles", "Church of England", "1571",
         "Public domain. Text of the 1863 Book of Common Prayer, transcribed by Wikisource "
         "(en.wikisource.org), CC BY-SA 4.0, with small corrections."),
        ("dort", "Canons of Dort", "Synod of Dort", "1619",
         schaff + " This English version leaves out the Preface and the Rejection of Errors."),
        ("westminster", "Westminster Confession of Faith", "Westminster Assembly", "1647", creeds),
        ("larger", "Westminster Larger Catechism", "Westminster Assembly", "1647", creeds),
        ("shorter", "Westminster Shorter Catechism", "Westminster Assembly", "1647", creeds),
        ("baptist", "Second London Baptist Confession (1689)", "Particular Baptists", "1677, adopted 1689", creeds),
    ]]
    counts = build_citations([w["id"] for w in works], verses)
    for work in works:
        work["cites"] = counts.get(work["id"], 0)
    return works


def main():
    shutil.rmtree(OUT, ignore_errors=True)
    # "bible" is the WEB, whose book names and paragraph layout the app also relies on.
    books = build_bible("webbe_usfm.zip", "eng-webbe", "bible")
    build_bible("kjv_usfm.zip", "eng-kjv2006", "kjv")
    commentaries, profiles = build_commentaries()
    build_luther()
    commentaries.append({"id": "luther", "group": "Commentaries", "title": "Luther on Galatians",
                         "licence": "Public domain. Tr. Theodore Graebner. Source: Project Gutenberg.",
                         "books": ["GAL"]})
    verses = kjv_verses()
    build_institutes(verses)
    print(f"Knox: {build_knox()} sections")
    dump(OUT / "books" / "profiles.json", {"sections": sorted(profiles, key=lambda p: p["title"])})
    # The app shows the groups in the order they first appear here.
    library = build_confessions(verses) + [
        {"id": "institutes", "group": "Theology", "title": "Institutes of the Christian Religion",
         "author": "John Calvin", "year": "1559",
         "licence": "John Calvin, tr. John Allen. Public domain. Source: Project Gutenberg."},
        {"id": "luther", "group": "Theology", "title": "Commentary on Galatians",
         "author": "Martin Luther", "year": "1535",
         "licence": "Tr. Theodore Graebner. Public domain. Source: Project Gutenberg."},
        {"id": "knox", "group": "Church history", "title": "History of the Reformation in Scotland",
         "author": "John Knox", "year": "1559–1566",
         "licence": "John Knox, ed. Cuthbert Lennox, with the Confession and Book of Discipline. "
                    "Public domain in the USA. Source: Project Gutenberg."},
        {"id": "profiles", "group": "Reference", "title": "People and Places",
         "author": "Tyndale House", "year": "",
         "licence": "Tyndale Open Study Notes © Tyndale House Publishers. CC BY-SA 4.0."},
    ]
    dump(OUT / "manifest.json", {"books": books, "commentaries": commentaries, "library": library})
    size = sum(p.stat().st_size for p in OUT.rglob("*.json"))
    print(f"built {len(books)} Bible books, {len(commentaries)} commentaries, "
          f"{len(library)} library works, {size / 1e6:.0f} MB")


if __name__ == "__main__":
    main()
