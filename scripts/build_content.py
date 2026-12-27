#!/usr/bin/env python3
"""Convert the sources in content-raw/ into the JSON the app reads (ui/data/)."""
import json
import pathlib
import re
import shutil
import zipfile

ROOT = pathlib.Path(__file__).resolve().parent.parent
RAW = ROOT / "content-raw"
OUT = ROOT / "ui" / "data"

CODES = """GEN EXO LEV NUM DEU JOS JDG RUT 1SA 2SA 1KI 2KI 1CH 2CH EZR NEH EST JOB PSA PRO
ECC SNG ISA JER LAM EZK DAN HOS JOL AMO OBA JON MIC NAM HAB ZEP HAG ZEC MAL MAT MRK LUK JHN
ACT ROM 1CO 2CO GAL EPH PHP COL 1TH 2TH 1TI 2TI TIT PHM HEB JAS 1PE 2PE 1JN 2JN 3JN JUD REV""".split()

COMMENTARIES = [
    ("tyndale", "Tyndale Open Study Notes", "tyndale.json",
     "Tyndale Open Study Notes © Tyndale House Publishers. CC BY-SA 4.0. "
     "Converted to JSON by the Free Use Bible API and reformatted for this app."),
    ("henry", "Matthew Henry", "matthew-henry.json", "Public domain."),
    ("calvin", "Calvin's Commentaries", "john-calvin.json", "Public domain (Calvin Translation Society)."),
    ("jfb", "Jamieson, Fausset & Brown", "jfb.json", "Public domain."),
    ("geneva", "Geneva Bible Notes", "geneva.json", "Public domain."),
    ("gill", "John Gill", "gill.json", "Public domain."),
    ("kd", "Keil & Delitzsch (Old Testament)", "keil-delitzsch.json", "Public domain."),
    ("tsk", "Treasury of Scripture Knowledge (cross-references)", "tsk.json", "Public domain."),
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
    for rid, title, filename, licence in COMMENTARIES:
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
        resources.append({"id": rid, "title": title, "licence": licence, "books": present})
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


ROMAN = {"I": 1, "V": 5, "X": 10, "L": 50}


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


def build_institutes():
    chapters = institutes_volume_1() + institutes_volume_2()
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


def main():
    shutil.rmtree(OUT, ignore_errors=True)
    # "bible" is the WEB, whose book names and paragraph layout the app also relies on.
    books = build_bible("webbe_usfm.zip", "eng-webbe", "bible")
    build_bible("kjv_usfm.zip", "eng-kjv2006", "kjv")
    commentaries, profiles = build_commentaries()
    build_luther()
    commentaries.append({"id": "luther", "title": "Luther on Galatians",
                         "licence": "Public domain. Tr. Theodore Graebner. Source: Project Gutenberg.",
                         "books": ["GAL"]})
    build_institutes()
    print(f"Knox: {build_knox()} sections")
    dump(OUT / "books" / "profiles.json", {"sections": sorted(profiles, key=lambda p: p["title"])})
    library = [
        {"id": "institutes", "title": "Institutes of the Christian Religion",
         "licence": "John Calvin, tr. John Allen. Public domain. Source: Project Gutenberg."},
        {"id": "luther", "title": "Luther: Commentary on Galatians",
         "licence": "Tr. Theodore Graebner. Public domain. Source: Project Gutenberg."},
        {"id": "knox", "title": "Knox: History of the Reformation in Scotland",
         "licence": "John Knox, ed. Cuthbert Lennox, with the Confession and Book of Discipline. "
                    "Public domain in the USA. Source: Project Gutenberg."},
        {"id": "profiles", "title": "Tyndale: People and Places",
         "licence": "Tyndale Open Study Notes © Tyndale House Publishers. CC BY-SA 4.0."},
    ]
    dump(OUT / "manifest.json", {"books": books, "commentaries": commentaries, "library": library})
    size = sum(p.stat().st_size for p in OUT.rglob("*.json"))
    print(f"built {len(books)} Bible books, {len(commentaries)} commentaries, "
          f"{len(library)} library works, {size / 1e6:.0f} MB")


if __name__ == "__main__":
    main()
