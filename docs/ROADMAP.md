# Roadmap

Proposed to the user on 2026-12-28. **None of this is approved yet:** confirm before building.

## First

Run the GitHub build and try the app on Android and Linux. Neither has been built. Fix what
breaks before adding features.

## Features, in suggested order

1. **Back button and history.** A tapped cross-reference gives no quick way back. All jumps go
   through `go()`.
2. **Side-by-side translations.** For example ESV beside KJV. `bibleBook()` currently reads the
   single `state.version`, so it would need to take a version argument.
3. **Reading plans** (M'Cheyne, Bible in a year) with progress.
4. **Word study.** Tap a word to see the Greek or Hebrew. The KJV USFM carries Strong's numbers,
   which `clean_inline` currently discards; a free lexicon would be needed. XML translations have
   none.
5. **Confessions and catechisms:** Westminster, Heidelberg, Thirty-Nine Articles.
6. **Easier note syncing.** Today it is manual export and restore.

Smaller: bookmarks, note tags, searching your own notes.

1 and 2 were suggested as the best next pair.

## Discussed, not added

Cranmer (only an uncorrected scan on the Internet Archive was checked), Church of England
Homilies, Knox's *First Blast* and Laing's *Works*, Adam Clarke, Barnes, Scofield, Catena Aurea,
Spurgeon's *Treasury of David*, Augustine's *Confessions*.
