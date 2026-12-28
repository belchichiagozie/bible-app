#!/usr/bin/env python3
"""Download the freely licensed source texts into content-raw/.

Files already present are kept, so it is safe to re-run.
"""
import pathlib
import urllib.request

RAW = pathlib.Path(__file__).resolve().parent.parent / "content-raw"
HELLOAO = "https://bible.helloao.org/api/c/{}/complete.json"
PG = "https://www.gutenberg.org/cache/epub/{0}/pg{0}.txt"
CREEDS = "https://raw.githubusercontent.com/NonlinearFruit/Creeds.json/master/creeds/{}.json"

SOURCES = {
    "webbe_usfm.zip": "https://ebible.org/Scriptures/eng-webbe_usfm.zip",
    "kjv_usfm.zip": "https://ebible.org/Scriptures/eng-kjv2006_usfm.zip",
    "tyndale.json": HELLOAO.format("tyndale"),
    "matthew-henry.json": HELLOAO.format("matthew-henry"),
    "john-calvin.json": HELLOAO.format("john-calvin"),
    "jfb.json": HELLOAO.format("jamieson-fausset-brown"),
    "geneva.json": HELLOAO.format("geneva"),
    "gill.json": HELLOAO.format("john-gill"),
    "keil-delitzsch.json": HELLOAO.format("keil-delitzsch"),
    "tsk.json": HELLOAO.format("tsk"),
    "knox-history.txt": PG.format(48250),
    "luther-galatians.txt": PG.format(1549),
    "institutes-1.txt": PG.format(45001),
    "institutes-2.txt": PG.format(64392),
    "westminster-confession.json": CREEDS.format("westminster_confession_of_faith"),
    "westminster-larger.json": CREEDS.format("westminster_larger_catechism"),
    "westminster-shorter.json": CREEDS.format("westminster_shorter_catechism"),
    "baptist-1689.json": CREEDS.format("london_baptist_1689"),
    "schaff-creeds-3.xml": "https://ccel.org/ccel/s/schaff/creeds3.xml",
    "articles-1863.html": "https://en.wikisource.org/wiki/Book_of_Common_Prayer_(1863)/Articles_of_Religion",
}


def main():
    RAW.mkdir(exist_ok=True)
    for name, url in SOURCES.items():
        dest = RAW / name
        if dest.exists():
            print(f"have  {name}")
            continue
        print(f"fetch {name}  <- {url}")
        req = urllib.request.Request(url, headers={"User-Agent": "study-bible-fetch/1.0"})
        part = dest.with_name(name + ".part")
        with urllib.request.urlopen(req, timeout=300) as resp:
            part.write_bytes(resp.read())
        part.rename(dest)
        print(f"      {dest.stat().st_size:,} bytes")


if __name__ == "__main__":
    main()
