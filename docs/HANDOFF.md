# Handoff, 2026-12-28

## Next: five jobs the user has approved

The user chose these from a ranked list on 2026-12-28. Nothing here has been started. They are in
a suggested order, not one the user set.

### 1. Fix search (`search()` in `ui/app.js`)

- **Results stop at 200, in Bible order**, so common words never reach the New Testament. In the
  KJV "love" matches 546 verses and the 200th is Song of Solomon 5:10. Show the true total and a
  way to reach the rest (counts per book, or "Show more"). The same limit applies to commentaries.
- **Apostrophes.** `God's` finds nothing in the KJV, `God’s` finds 25. The KJV, WEB and the user's
  NKJV use curly apostrophes; their ESV, NIV and NLT use straight ones, and the NASB nearly all
  straight. Normalise both the query and the text.
- **Matches inside words.** "art" finds "heart". Matching from the start of a word would fix that
  and still let "love" find "loved".
- Never searched at present: commentary introductions, library section titles, and footnotes or
  proof texts.

### 2. Verse ranges and phrases (`parseRef()` and `search()`)

- `Philippians 4:6-7` and `Ps 23:1-3` are not recognised, so they run as a text search and find
  nothing. Accept a hyphen or an en dash. `state.verse` holds one verse, so going to the first is
  enough.
- Also not recognised: `jn 3 16`, `1st John 1:9`, `Revelations 3:20`.
- Text in quotation marks should match as a phrase. Today the quotes are searched for literally.
- `linkify()` calls `parseRef()` too, so check that links in prose still work.

### 3. Link the references in the *Institutes* (`scripts/build_content.py`)

- About 3,600 references, all in the footnotes and none in the text, look like `Ephes. ii. 12.`
  `linkify()` only knows `Eph 2:12`, so none are links.
- Converting them at build time suits the pattern already there: see `schaff_ref()` and `roman()`.
- The same notes cite Plato, Cicero and others (`Cic. lib. 1`), so convert only known Bible
  abbreviations. The abbreviations are old ones, and the two volumes come from different files.

### 4. Open a search result at the match

- A library result opens at the top of its section (`openWork()` sets `scrollTop` to 0). The
  longest *Institutes* section is about 174,000 characters. Scroll to the match and mark it.
- `openWork()` is also used by the shelf, which should keep opening at the top.
- Build any highlighting from text nodes with `el()`, never HTML.

### 5. Show which confessions cite a verse

- Tapping Romans 8:28 should show where the confessions cite it, with links that open the place.
- Proof texts exist only for the Westminster Confession, Larger Catechism and Belgic Confession, in
  each section's `notes`. The Canons of Dort have some references in their text. The Heidelberg,
  Shorter Catechism, Thirty-Nine Articles and 1689 came without linked proofs, so say which works
  are covered rather than implying the others are silent.
- An index made by `build_content.py`, one file per Bible book, would avoid loading every
  confession on each tap. Expand ranges: `Romans 1:19–20` should be found from verse 20.
- Where to show it is open. Beneath the note in the Commentary tab is one option.

## Tell the user about these, but do not build them unasked

They were offered with the list and the user did not choose them:

- **Notes can be lost or misplaced.** Restore replaces newer notes with older ones without warning
  (`Object.assign(marks, …)`). Esc or Cancel in the note box discards the text. While a chapter is
  loading, `state` already names the new passage, so a tap on the old text saves the note under the
  new one (reproduced: a note on John 3:16 saved as `ROM.8.16`). Until this is fixed, the user
  should export before using Restore.
- **There is no automatic backup.** Notes are only in the webview's `localStorage`.

The rest of the list is in [ROADMAP.md](ROADMAP.md).

## Where things stand

The app works on macOS. It has the KJV and WEB, nine commentaries, twelve library works (the
*Institutes*, Luther on Galatians, Knox's *History*, Tyndale's people and places, and eight
confessions and catechisms), search, highlights, notes and backup.

Added on 2026-12-28, after commit `302d1a1`: the Back button, side-by-side translations, a study
panel that hides and resizes, the confessions, and a Library shelf with grouped menus.

This work is committed locally on the branch `feat/reader-library-confessions` and **not pushed**:
the user asked for a commit only. `main` here and on GitHub (`belchichiagozie/bible-app`, private)
is still at `302d1a1`, so a GitHub build would make the old app. Ask before merging or pushing.

The user's own ESV, NASB, NIV, NLT and NKJV XML files are in the macOS translations folder. They
are not in the repository or the app.

## Not verified

- **The Mac window by eye.** macOS has not granted Claude screen access. Back, side by side (ESV
  with KJV) and the panel were run in a self-testing copy of the Mac app with its own identifier,
  which wrote its results to a file. The confessions, the shelf and dragging the divider were only
  tested in the browser.
- **Back, with the user.** They reported it as not working; it had been greyed out after page
  turns, which was changed. They have not said whether that was the problem.
- **Drag-and-drop import and notes export** in the real app.
- **Linux and Android**, including Android's Back gesture. The GitHub workflow had not been run
  when this was written. The APK is signed with a fresh debug key each run, so updating means
  uninstalling, which deletes notes.

## Known limits

- Luther on Galatians is left out of the search scope list as a commentary (it is searchable as a
  library work).
- Some cross-reference lines mixed with commentary stay as plain text.
- The downloaded Tyndale and Geneva notes have nothing on Judges; Geneva also lacks Jonah and
  Philemon, and Matthew Henry the Song of Solomon.
- Dort lacks the Rejection of Errors.
- CCEL, the source of the Heidelberg, Belgic and Dort, asks to be contacted before its editions
  are republished. That matters if the app is ever shared publicly.
- The `feat/knox-gill-kd-tsk` branch is merged and can be deleted.

## Working with this user

- They use the app for personal study and want plain, non-technical explanations: at one point a
  GitHub token instruction needed rewriting as simple numbered steps.
- They wanted ESVUK. No legal copy was available, so they supply their own XML translations, and
  the ESVUK web link was removed at their request.
- They want to import their own commentaries and study Bibles, a mix of EPUB and PDF, but asked to
  leave that for later.
- Ask before downloading new source texts, naming the file, source and size.
