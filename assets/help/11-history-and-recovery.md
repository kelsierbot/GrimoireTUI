# History & recovery

Grimoire never lets go of your words. There are several nets under them.

## Autosave

Every scene is saved two seconds after you stop typing, and never waits longer than twenty. Each save goes through a temporary file, so a crash can't tear a scene in half. Closing the terminal window, or the computer shutting down, saves first too.

If the power goes out in the middle of a save, open the book again. Words that didn't make it into the scene come back as a copy right beside it in the outline, with the time in its name. Compare the two and keep what you want.

## History

Every scene keeps dated copies of itself as you work: at most one every five minutes, plus how it was before today's first change and before anything drastic (a replace across the book, restoring an old version).

- `H` in the outline (or *Scene history* in `Ctrl-K`) shows the scene's history, newest first. `↑` `↓` or a click choose a version, and the page beside it shows what's different: words that are **gone since** are struck through, words that are **new since** are underlined.
- `PgUp` `PgDn`, or the wheel, read on in a long one.
- `PgUp` `PgDn` or `Space` scroll the differences.
- `Enter` brings that version back. The words you have now go into the history first, so nothing is lost if you change your mind.

The copies live in `.grimoire/history/`, as plain Markdown.

## Recovery

If a save fails (a full disk, a file another program has locked) or Grimoire stops unexpectedly, Grimoire tries to keep your words in `.grimoire/recovery/`. Next time the book opens, Grimoire offers them back:

- **Restore them**: the saved versions go into each scene's history first.
- **Keep the saved versions**: the recovered words go to the Trash, not away.

If the scene some of those words belonged to has gone since (deleted, or renamed on another computer), they're still offered. Restoring keeps them in the Trash as a file marked *recovered*, to read, copy from, or bring back with `u`.
- **Decide later**: asked again next time.

Choose with `↑` `↓` and press `Enter`; no other key decides, so a stray keystroke at launch can't lose anything.

## The Trash

Deleting moves things to the **Trash** section at the bottom of the outline, and `Ctrl-Z` brings them back to where they were. Only deleting something that is already in the Trash removes it for good, and Grimoire asks first.

If the scene and its recovery folder both refuse a write, the desk stays open. Copy your text to another file. You can also free space or restore folder access and save again. A tree refresh keeps your open draft until its missing scene has a recovery copy.

On a phone, a local draft keeps your latest typing. The editor saves before switching scenes and when the app goes into the background. If saving fails, the scene stays open. Tap Retry save or copy your text. If a desktop version changes while you compare it, read the updated version before choosing Keep mine.

If another writer saves during the final file change, their version stays beside the scene as a conflict copy. Both drafts survive. That goes for a network drive or a USB stick too.

Restore brings back the title, export setting and text together. Undo returns all three. If the desk cannot keep the first history copy, it holds your edits and tells you how to retry.

If the desk closes after a terminal error or a crash, the terminal message tells you whether it kept every unsaved draft in recovery.

If a later history copy fails, the scene save waits too. Retry Save after storage is available. Two desks that keep versions in the same second get separate history entries.
