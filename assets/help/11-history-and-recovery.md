# History & recovery

Grimoire never lets go of your words. There are several nets under them.

## Autosave

Every scene is saved two seconds after you stop typing, and never waits longer than twenty. Each save goes through a temporary file, so a crash can't tear a scene in half. Closing the terminal window, or the computer shutting down, saves first too.

If the power goes out in the middle of a save, open the book again. Words that didn't make it into the scene come back as a copy right beside it in the outline, with the time in its name. Compare the two and keep what you want.

## History

Every scene keeps dated copies of itself as you work: at most one every five minutes, plus how it was before today's first change and before anything drastic (a replace across the book, restoring an old version, another program taking words out of the file).

- `H` in the outline (or *Scene history* in `Ctrl-K`) shows the scene's history, newest first. `↑` `↓` or a click choose a version, and the page beside it shows what's different: words that are **gone since** are struck through, words that are **new since** are underlined.
- `PgUp` `PgDn` or `Space` read on in a long one. It opens at the first change, and `PgUp` goes back from there to the beginning.
- `Enter` brings that version back. The words you have now go into the history first, so nothing is lost if you change your mind.

The copies live in `.grimoire/history/`, as plain Markdown.

## Recovery

If a save fails (a full disk, a file another program has locked), another program empties a scene's file, or Grimoire stops unexpectedly, Grimoire tries to keep your words in `.grimoire/recovery/`. Next time the book opens, Grimoire offers them back:

- **Put them back**: they go into their scenes. What the scenes say now is kept in their history first.
- **Keep the saved versions**: your scenes stay as they are, and the recovered words go to the Trash, not away.
- **Decide later**: Grimoire asks again next time. Write on meanwhile, the words wait for you.

Choose with `↑` `↓` and `Enter`, or click one. No letter decides, so a stray keystroke at launch can't lose anything.

If the scene some of those words belonged to has gone since (deleted, or renamed on another computer), they're still offered. Putting them back then means a file in the Trash marked *recovered*, to read, copy from, or bring back with `u`. Of two drafts of one scene, the newer goes back into the scene and the older one goes to the Trash.

If your words can't be kept anywhere, the desk stays open. Copy your text to another file, or make some room and save again.

## When the book's folder goes away

A USB stick pulled out, a network drive that drops, a folder moved while the book is open: the book stays on your desk, and you can keep writing. The bottom row says the folder isn't there, and what you write is kept on this computer meanwhile. Once the folder is back, everything is saved where it belongs.

Quit before it's back, and Grimoire tells you where your words are. It offers them when you open the book again, even if the stick has another name by then.

## The Trash

Deleting moves things to the **Trash** section at the bottom of the outline, and `Ctrl-Z` brings them back to where they were. Only deleting something that is already in the Trash, or emptying the Trash, removes it for good, and Grimoire asks first.

On a phone, a local draft keeps your latest typing. The editor saves before switching scenes and when the app goes into the background. If saving fails, the scene stays open. Tap Retry save or copy your text. If a desktop version changes while you compare it, read the updated version before choosing Keep mine.

If another writer saves during the final file change, their version stays beside the scene as a conflict copy. Both drafts survive. That goes for a network drive or a USB stick too.

Restore brings back the title, export setting and text together. Undo returns all three. Restoring an old version, and replacing across the book, only start once every scene they change is safe in its history. If that can't be done, nothing changes and the desk says why.

If the desk closes after a terminal error or a crash, the terminal message tells you whether it kept every unsaved draft in recovery.

Ordinary saves never wait for the history. If a version can't be kept (a full disk, a folder Grimoire may not write in), your words are saved all the same, and the desk tells you once that there's no going back to earlier versions just now. It keeps trying, and the text from before today's first change goes in as soon as there's room. Two desks that keep versions in the same second get separate history entries.
