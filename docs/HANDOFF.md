# Handoff, 2026-12-28

## Just done: the five approved jobs

The user chose these from a ranked list on 2026-12-28. All five are built and tested in the
browser at both widths, and committed locally but **not pushed**: ask first.

1. **Search** shows the true total, with results folded by book when there are more than 60. It
   treats curly and straight apostrophes alike and matches from the start of a word, so "love" no
   longer finds "beloved" (442 verses in the KJV, not 546). It now covers commentary introductions,
   library section titles, footnotes and proof texts, but not the Bible's own footnotes.
2. **References**: ranges, lists, `jn 3 16`, `1st John`, `I Cor` and `Revelations` are understood.
   Words in quotation marks match as a phrase of whole words.
3. **The *Institutes***: footnote references are links. About a dozen notes keep some old-style
   references as text: the Apocrypha, misprints and a few odd forms.
4. **Search results open at the match**, marked, in the library and the commentaries.
5. **Cited in the confessions**: a folded line at the top of the chosen verse's note in the
   Commentary tab. It names the works covered and those without references.

Nothing else is approved. Ask the user what comes next.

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
