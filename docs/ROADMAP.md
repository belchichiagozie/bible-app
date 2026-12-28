# Roadmap

The user has approved five jobs, set out in [HANDOFF.md](HANDOFF.md): search fixes, verse ranges
and phrases, links in the *Institutes*, opening results at the match, and showing which confessions
cite a verse. **Nothing below is approved:** confirm before building.

The order comes from tests, a code review by a second agent and five simulated user interviews on
2026-12-28. The interviews were invented personas, not evidence from real people.

Effort: S small, M medium, L large.

## Suggested next

1. **Make notes safe** (S). Restore, Cancel and slow chapter loads can lose or misplace notes; see
   the handoff.
2. **Back up notes automatically** (M), for example to a file written through Rust.
3. **Search your own notes, and add bookmarks** (S).
4. **Try the app on Android and Linux** (M). Needs the work pushed, and a permanent signing key so
   that updates keep notes.

## Later

5. **Reading plans** (M): M'Cheyne, Bible in a year, with progress.
6. **Notes, highlights and copying for a passage** (M), not one verse at a time.
7. **Larger text everywhere and keyboard access** (M). The text size does not change menus, buttons
   or search results, and verses cannot be reached by keyboard.
8. **Word study** (L). Tap a word to see the Greek or Hebrew. The KJV USFM carries Strong's numbers,
   which `clean_inline` currently discards; a free lexicon would be needed. XML translations have
   none.
9. **The user's own commentaries and study Bibles** (L). They expect a mix of EPUB and PDF and asked
   to leave this for later. Matching notes to verses is the hard part, worst in PDFs.

Advised against: cloud accounts (a backup file in a folder that already syncs does most of the job)
and more commentaries for now.

## Discussed, not added

Cranmer (only an uncorrected scan on the Internet Archive was checked), Church of England
Homilies, Knox's *First Blast* and Laing's *Works*, Adam Clarke, Barnes, Scofield, Catena Aurea,
Spurgeon's *Treasury of David*, Augustine's *Confessions*.
