# Handoff, 2026-12-28

## Where things stand

The app works and was last built on macOS from commit `1c97d25`, which is on `main` here and on
GitHub (`belchichiagozie/bible-app`, private). These docs were written afterwards; check
`git status` to see whether they have been committed.

It has the KJV and WEB, nine commentaries (Tyndale, Matthew Henry, Calvin, JFB, Geneva, Gill,
Keil & Delitzsch, Treasury of Scripture Knowledge, Luther on Galatians), the *Institutes*, Luther,
Knox's *History*, Tyndale's people and places, search, highlights, notes and backup.

The user's own ESV, NASB, NIV, NLT and NKJV XML files are in the macOS translations folder. They
are not in the repository or the app. The agent copied in all but the NASB, which appeared later,
so the user's own way of adding a file seems to work.

## Not verified

- **The Mac window.** Screen access was not granted, so everything visual was tested in the
  browser. In particular, nobody has confirmed in the real app that the translations list and
  read correctly, that drag-and-drop works, or that notes export works.
- **Linux and Android.** The GitHub workflow had not been run when this was written. The APK
  is signed with a fresh debug key each run, so updating means uninstalling: export notes first.

## Known limits

- Luther on Galatians is left out of the search scope list (it is searchable as a library work).
- Some cross-reference lines mixed with commentary stay as plain text.
- The `feat/knox-gill-kd-tsk` branch is merged and can be deleted.

## Next

The user asked what to do next and was offered [ROADMAP.md](ROADMAP.md), with "back button and
side-by-side translations" as the suggested start. They have not said yes. Ask them.

## Working with this user

- They use the app for personal study and want plain, non-technical explanations: at one point a
  GitHub token instruction needed rewriting as simple numbered steps.
- They wanted ESVUK. No legal copy was available, so they supply their own XML translations, and
  the ESVUK web link was removed at their request.
