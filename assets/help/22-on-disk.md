# On disk

A book is an ordinary folder you can open, copy and back up without Grimoire. *Esc › Books › Where this book is kept…* shows which folder, and saves the whole book as one file when you want one (see *Your books*).

## The folder

| Path | What it is |
|---|---|
| `novel.toml` | the title, author, word targets, and export details |
| `Novel-Format.md` | *How this book works*, the short tour at the top of the outline |
| `manuscript/` | the story: parts, chapters and scenes |
| `characters/`, `places/` | the notebook |
| `notes/`, `research/` | more of the notebook |
| `front-matter/`, `back-matter/` | pages before and after the story, by edition |
| `template-sheets/` | Character and Setting sketches to copy (`f` on one in the outline) |
| `dictionary.txt` | words spellcheck accepts in this book |
| `cover.jpg` | the EPUB's cover, if you add one |
| `exports/` | what Export writes |
| `project.md` | a map of the book, if you ask for one |
| `.grimoire/` | history, recovery, the Trash, and where you left off |

Folders are containers, at any depth, and `.md` files are scenes or notes. A leading number like `01-` sets the order and is hidden in the outline.

Names without a number come after the ones that have one, in the order you'd expect: *Chapter 2* before *Chapter 10*, *apple* before *Zebra*. So a folder of scenes from another app reads in the right order as it is. The first time you move one of them, Grimoire puts numbers in front of the names in that folder.

A part's or a chapter's title is its folder's name. Some titles don't fit in one: Windows takes no colon and no question mark, and a dash stands for a space. For those, Grimoire keeps the title just as you typed it in a small hidden file, `.title`, inside the folder. Rename the folder in another app and its new name counts. If your sync leaves hidden files out, the other computer shows the folder's name.

A date or a year at the start of a name isn't a place in the order. `2024-12-24 Diary.md` keeps its date in the outline, and when you move it.

## Two files made on request

Both are in *Esc › Export*, and in `Ctrl-K`:

- *One-page map of the book* writes `project.md`: every part, chapter and scene, with word counts and a link to each file, in a marked block Grimoire rewrites each time. Anything you write above or below the block is left alone. From a terminal: `grimoire index`.
- *One Markdown file* writes the whole book as `title-manuscript.md`, beside `novel.toml`, with the same care as Export. If you wrote in the last one, it stays beside the new one, with the day in its name. From a terminal: `grimoire compile`.

## A scene's frontmatter

The lines between `---` at the top of a scene:

- `title`: its name in the outline.
- `pov`, `status`, `synopsis`: shown on the corkboard. Statuses are idea, outline, draft, revised and done.
- `target`: the scene's word target.
- `compile: false`: keep it in the outline but out of exports. In its details that's *left out*.

A note can have `aliases` too. Grimoire only changes the one field it means to, so Obsidian and anything else can keep fields of their own there. A synopsis that runs over several lines is fine, and so is a remark of yours after a `#`.

## novel.toml

`title`, `author`, `target_words`, `daily_target`, `finish_by` (a day to be done by, like `"2027-03-01"`, if you set one), and `part_label` (what the book's big pieces are called: Act, Part, Book, or a word of your own). Below them, tables Grimoire writes for you: `[contact]` (author details), `[manuscript]` (the manuscript's look), `[paperback]` (the paperback's look) and `[ebook]` (ebook details).

You can write in this file yourself. When you change something in a box, Grimoire changes that one line: your own comments, and lines it doesn't know, stay as you left them. If there's a mistake in the file, Grimoire leaves it alone and tells you which line it's in.

## Your settings

Kept in `~/.config/grimoire/`: `settings.toml`, `theme.toml`, `music.toml`, your every-book spelling list, `dictionary.txt`, and `state.toml`, which only remembers the books you had open.

Words you write while a book's folder is away (a stick pulled out, a network drive that dropped) wait in a `recovery` folder in Grimoire's data folder: `~/.local/share/grimoire` on Linux, `~/Library/Application Support/grimoire` on a Mac, `%APPDATA%\grimoire` on Windows. They're plain files too, and they go once they're back in the book.

Move the phone's shelf to other storage and every book is copied there whole; the old copies stay, so nothing gets lost on the way. A shared folder that a book links to stays where it was.

A scene keeps its file permissions when it's saved. If you made it private, its history and its recovery copies are private too. A version displaced during the final save stays beside the scene so you can compare both texts.

Book ZIPs include empty folders and recovery drafts. Store them outside the book.

EPUB and Markdown samples have the scope in their names inside exports. They can sit beside the whole book.

Ordinary prose between two Markdown rules stays on the page. Grimoire reads the opening block as metadata when it holds fields. Reordering sections also works with a sections list spread over several lines in novel.toml.

On a shared computer, replacing a scene keeps its file access rules. If the desk cannot preserve those rules, the save stops.

Rename book changes the title in novel.toml. The folder keeps its name.

Desk and terminal imports both go to your books folder unless you give the terminal a destination.

On the phone, a new book's folder gets a name that every drive takes. The title itself stays just as you typed it.

After a failed move, read the locations on screen. If the book could not return, the moved folder remains the location to reopen.
