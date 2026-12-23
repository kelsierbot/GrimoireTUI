# Your books

Every book lives in a folder of its own, and you can have as many as you like. Starting one, or hopping between them, is a couple of keys.

## Where your book is kept

A book isn't one file. It's a **folder of plain text files**: every scene and every note is its own small file, which is why any editor can read your book, why it syncs safely, and why each scene keeps its own history. The price is that a folder is easier to lose track of than a file. So Grimoire keeps track for you.

**Your books folder** is `Documents/Grimoire Books`. Every book you start by name goes in there, in a folder with the book's name.

*Esc › Books › Where this book is kept…* shows:

- the folder this book is, how many files it is, and how much room it takes;
- which sync folder it's in, if Grimoire knows one. Whether everything has been uploaded, only the sync app itself can say;
- when you last saved a copy of it.

Under that are the things you can do. Pick one with `↑` `↓` and press `Enter`, click it, or press its letter:

- `o` **opens the folder** in your file manager.
- `s` **saves a copy**: see below.
- `c` shows the folder your copies are in.
- `m` **moves the book into your books folder**, if it's somewhere else. Nothing in the book changes, and you carry on writing in it.

From a terminal, `grimoire where` says the same without opening anything.

## A copy: the whole book as one file

When you want *a file* (to back the book up, put it on a stick, or send it to someone), *Esc › Books › Save a copy* makes one. So does `grimoire copy` from a terminal.

A copy is a single `.zip` named for the book and the day, like `The Long Night 2026-11-16.zip`. It goes in `Documents/Grimoire Books/Copies`, and holds everything: the manuscript, your notes, the settings and each scene's history. Saving another on the same day never replaces the first.

**To open a copy**, on this computer or any other: *Esc › Books › Open another book… › A book in another folder…* and type or drop in the `.zip`, or run `grimoire "The Long Night 2026-11-16.zip"`. It's unpacked into your books folder as a book of its own and opened. The copy itself stays as it was, and nothing already in your books folder is touched: a second book of the same name gets a number.

If a folder in your book is a link to a folder somewhere else, its chapters and notes are in the copy too.

A copy is an ordinary zip, too. Unpack it by hand and the book's folder is inside, readable without Grimoire.

## Starting a new book

*Esc › Books › Start a new book…*.

Type a name and press `Enter`. That's all: you're in the first scene, and what you type next is its first line. No name yet? Leave it empty. It's *Untitled* until you know, and *Esc › Books › Rename this book…* changes it any time.

Beside the name, the box draws the outline you'll start with. Two rows change it. `Tab` or `↓` goes down to them, and `←` `→` or a click picks:

- **Shape**. A *novel* is three acts of nine chapters, three scenes in each, aiming for 80,000 words. A *short story* is three chapters (a beginning, a middle and an end), three scenes in each, aiming for 5,000. *Blank* is one chapter with one empty scene, to build your own way.
- **Split into**. What a novel's big pieces are called: acts, parts or books. Grimoire uses your word everywhere.

Whichever you pick, you can add, rename, move and delete anything later. The book you had open is saved and put away first. At the top of the new outline, *How this book works* is a short tour of what's in there.

A plain name goes in your books folder: *The Long Night* becomes *~/Documents/Grimoire Books/The Long Night*. The box shows exactly where before you press `Enter`, and a path (like `~/Writing/The Long Night`) puts it anywhere you like. Marks a folder can't have, like the question mark in *Who Goes There?*, stay in the title and are left out of the folder's name.

If there's already a book by that name, `Enter` opens it instead of making a second one. A folder that already has other things in it is left alone, so try another name.

From a terminal, `grimoire new <folder>` starts one too, with `--short-story` or `--blank` for those shapes.

Got a draft already? See *Bringing in a draft*, just below.

## Bringing in a draft

Already have a draft somewhere else? Bring it in and it becomes a Grimoire book, split up and ready to work on. Grimoire reads a **Word file** (`.docx`), **Markdown** (`.md`) or **plain text** (`.txt`). From Google Docs, *File › Download › Microsoft Word* first.

*Esc › Books › Bring in a draft…*, or type a draft's path into *Start a new book…*. You can type the path, or drag the file into the terminal window. From a terminal it's `grimoire import <file>`.

You can paste the full path even if it is longer than the box. The text scrolls as you type.

Here's how it's split up:

- **Chapters** start at headings. In Word that's the *Heading 1* (or *Heading 2*) style; in Markdown it's `#` or `##`. With no headings at all, a line on its own like *Chapter Three* or *Prologue* counts, and so do plain numbers: *1*, *2*, *3*. A name on the line right under the number joins it, so *Chapter Three* with *The Door* under it becomes *Chapter Three: The Door*.
- **Parts** are headings that start with *Part*, *Book*, *Act* or *Volume* and a number, like *Part Two* or *Book the Third*. Headings one step above the chapters are parts too, whatever you called them. The new book keeps your word for them.
- **Scenes** start at a scene break: `***`, `* * *`, `#`, `~` or an ornament on a line of its own, or a line drawn across the page. A heading one level below the chapters starts a titled scene.
- *Italics* and **bold** come across. Underlined words come in as italics, which is what an underline means to an editor.
- **Comments** in a Word file turn into notes in the text, `%% like this %%`, right after the words they're about. You see them, your readers don't (see *Notes & TKs*).
- **Suggested edits** in Word come in as if you'd said yes to all of them. Footnotes land under their paragraph. Pictures stay behind in the draft.
- Anything before the first chapter, like a title page or a list of the chapters, is kept in **Notes**, so it doesn't turn into chapters.
- An *END* on its own at the very end is left off, since Grimoire's export adds its own.

The draft itself is never changed. The new book goes in your books folder, named after the draft. The desk opens it straight away. The terminal prints the command to open it. Give `grimoire import` a second path to choose another destination. It tells you how many chapters, scenes and words came across, and every word lands somewhere.

## Switching books

*Esc › Books › Open another book…* lists your recent books first, then any others found in your books folder. The folder beside each title distinguishes books with the same name. Pick one and press `Enter`: the book you're in is saved and closed, and the other opens right where you left off.

- *A book in another folder…* opens one that isn't on the list yet. Type its folder, or a copy of a book (a `.zip`).
- In `Ctrl-K`, type part of a book's name. Every book on the list is there as *Open the book …*.

Your music keeps playing, the Pomodoro keeps counting, and the theme stays just as it is.

## Which book opens when Grimoire starts

`grimoire` on its own opens the book in the folder you're in, if you're in one. Otherwise it opens the last book you had open, so after a switch that's the one you switched to.

The very first time on a computer, there's no last book. If your books folder already has books in it (copied over from another computer, say), Grimoire opens the one you worked on most recently. If not, a welcome page asks how you'd like to begin: with a new book, a draft you bring in, or a book you already have somewhere else (see *Getting started*). Nothing is made until you choose.

If your last book isn't where it was (it's on a drive that isn't plugged in, say), Grimoire tells you, and opens another book from your books folder or the welcome page. Nothing has happened to the one that's away. Plug the drive in, start Grimoire again, and pick it under *Esc › Books › Open another book…*.

On a phone, moving a shelf between storage volumes copies each book. The original stays on its old volume so a late sync cannot erase words. Choose a destination outside your books. A name already in use or a linked research folder stops the transfer and tells you where to look.

Copies include recovery drafts and empty chapters. Download online-only scenes first. Keep the backup folder outside the book. A copy can hold up to 4 GiB before compression. The last-copy date counts verified archives made from this book folder. Older archives still open.

Word footnotes and endnotes follow their paragraph with a label and number. A missing note stops the import and names the note. The new book appears in its destination after all its files are ready.

On the phone, New book is on every shelf. Titles appear as plain text. Pick up only offers scenes in that book’s outline. It remembers the scene relative to the book, so the bookmark also works on a computer with a different shelf path.

When a shelf transfer resumes, the phone checks the saved origin and every file in a completed copy. A different or incomplete book stops the transfer.

New, import and copy print an open command with the full path quoted for your shell (PowerShell on Windows).

On the phone, Pick up opens the saved paragraph and column. Leaving the scene or putting the phone app in the background remembers your place even if you only read. A book title can include a slash. Its folder stays directly on the shelf. Shelf totals count the manuscript once and list conflict copies separately.

If the file manager or browser doesn't open, a message at the bottom gives you the path or the address instead.

The browser demo has two sample books. Open Notes on the Ferryman on its shelf to read The Ledger.

If a moved book cannot reopen, the desk tries to return it to its old folder. If that fails too, it shows both locations and pauses writing. Press O to open the moved location, Enter to retry, or Q to close.
