# Changelog

## 0.10.1 · Only what you threw away

Four small repairs, for books that live on more than one computer and for
copies you open again. Thank you to the person who found the first two and
wrote them down so well.

- **Emptying the Trash** takes only what was in it when you were asked. If
  something landed there while the question was still open, from your other
  computer for example, it used to go too. Now it stays, and the desk tells
  you.
- **A copy of a book** whose folder is called *manuscript* opened one folder
  too high, with its notes and settings out of place. Now it opens as the
  book it was.
- **If your other computer deletes the scene you have open**, the desk could
  take the next empty scene for it and put the words you hadn't saved there.
  Now the page closes, and your words are kept and offered the next time you
  open the book.
- **If your other computer renames an act**, the desk stays with the scene you
  have open, also in a new book where many scenes are still empty.

## 0.10.0 · The easy one

Every screen was tried as three people: somebody who has never opened a
terminal, somebody with a finished Word draft, and somebody who writes a
little every day. Wherever one of them stopped and wondered, something
changed. Then came a long hunt for bugs, about 140 of them, starting with
the ones that could cost you words.

Your books open just as they were, and the keys you know still work.

### Getting started

- **A quiet welcome page** instead of a full desk. Start a new book, bring
  in a draft, look at an example, or open a book you already have. Nothing
  is made on your disk until you choose.
- **Start a new book** is one box: its name, its shape, and whether the big
  pieces are acts, parts or books, with a picture of the outline you'll get.
  It opens on the first scene, ready to type.
- **Bring in a draft** finds the file for you. The box lists the Word,
  Markdown and text files in Documents, Desktop, Downloads and your synced
  folders, newest first. Type a few letters, click one, or drop a file on
  the window. *Open another book…* works the same way.
- **An example book** to look around in: all of *Alice's Adventures in
  Wonderland*, with a notebook and a short list of things to try. It's under
  *Esc › Help* whenever you want it.

### The desk

- **One menu.** `Esc` opens a box with eight groups and a search that knows
  the words you'd use: *word count*, *backup*, *dark mode*. Every row says
  what it does. Right-click the outline and the menu opens on it.
- **A bottom row you can read**: the book's words, today's words, *saved*,
  and the three keys that lead to everything else. A message steps aside
  once you've had time to read it, and `F10` brings the last one back.
- **Clicks work** in nearly every list and box, the way back is always in the
  same corner, and it all fits a small window.
- **Goals can have a date.** Write *March 1* or *12 weeks* and Grimoire works
  out how many words a day that takes. The progress page shows your weeks,
  your pace and how long each chapter is.
- **The corkboard** has room for more of what happens on each card, and
  `Ctrl-Z` takes back whatever you did on it.
- **How your exports look** is set inside the app, all of it: the paperback's
  type and chapter openings and the ebook's description join the manuscript's
  look and your author details. No file to edit.
- **Writing sessions** can bring back a single scene, even one that was
  renamed, moved or deleted since.
- **F8** finds the misspelt word you've just written past, and pressing it
  again goes on to the next one. It used to offer the same word forever.
- Setting up YouTube Music keeps its download in a folder of your own, where
  nobody else on the same computer can swap it for something else.

### Your words are safer

- If the drive with your book goes away while you write, your words stay on
  the page and are saved as soon as they can be. Saving used to fail on many
  USB sticks and network drives. It works there now.
- If another program empties a scene or writes over it while your book is
  open, the words you had are in the scene's history. A scene that is still
  empty the next time gets them offered back.
- An export never replaces a file you've worked in. The Word document with
  your editor's comments stays beside the new one, with the day in its name.
- On Windows a paste arrives whole, curly quotes and all. It used to come in
  letter by letter, and a Tab in it could turn the rest into keys.
- Undo goes back much further in a long scene, and redo no longer loses the
  newest words. Undoing a rename puts every link back as it was.
- A dragged row lands where you drop it, and a title keeps its question
  mark, its colon and its number.

### Drafts in, books out

- A Word draft brings its comments along as notes, and no longer loses text
  boxes, drop caps, numbered headings or line breaks. One broken footnote
  doesn't turn the whole file away.
- Poems and letters keep their lines, with a gap between the verses, in the
  Word document, the paperback and the ebook.
- Find knows that `'` and `’` are the same, and a replacement gets the quotes
  your draft uses.
- Reading aloud reads the story and leaves your notes out. If the voice
  stops working, Grimoire says so.
- In a very long book, finding your characters' names across all the scenes
  takes a tenth of a second instead of three.

### New names

The menu uses plainer words now. The old names still find their rows when
you type them.

- *Compile to Markdown* is **One Markdown file**
- *Update the project map* is **One-page map of the book**
- *Notes & TKs* is **Notes to yourself…**
- *Echo words* is **Show repeated words**
- *Find in this scene* is **Find & replace…**
- *Typewriter scrolling* is **Keep the line in the middle**
- The *Pomodoro* is just **the timer**

A new book is split into acts unless you pick something else. Books you
already have keep their own word.

## 0.9.3 · Find your books and keep your place

- If a book cannot open after a move, Grimoire tries to put it back. If that fails too, the desk pauses writing and shows both folders. Press `O` to see the moved book or `Enter` to try again.
- The shelf lists books you copied into your books folder. You can change a book's title without moving its files.
- Paste a draft's full path, even when it is longer than the box. Drafts you import from the terminal now land in your books folder too.
- Restore one scene from a deleted chapter and the outline shows where it landed. If its old chapter is gone, look at the top of its section.
- Links follow a note when you rename it. If two notes share a name, Grimoire keeps the link as written and tells you which file to check. Scene titles keep their quotation marks.
- Long searches keep the text you are editing in view. You can open help from Find anything and return to the same results. Highlighted text stays readable as Rainbow changes colour.
- If the Windows reading voice stops, you can retry the interrupted sentence. If a Jellyfin or Plex track is still downloading, Play/Pause cancels it.

## 0.9.2 · Safer drafts, backups and exports

- If a scene and its recovery folder both refuse a save, the desk stays open so you can copy your words. Press `F10` to read the full message.
- If a scene changes while you compare two versions, Grimoire shows you the new words before you choose. Undoing a restore brings back the scene's text, title and export setting together.
- A backup keeps recovery drafts and empty chapters. If a scene is still waiting to download, Grimoire asks you to download it before making the ZIP.
- Sample exports get their own filenames. Your full manuscript stays where you put it. If a chapter can't be read, the export tells you which one needs attention.
- Bringing in a Word draft keeps its footnotes and endnotes. A new book appears on the shelf once the import finishes.
- Finding a word in a long paragraph and editing a long scene use less memory. An unchanged novel needs less work between keystrokes.

## 0.9.1 · A first book in the right place

- **The very first start** on a computer now makes *My First Book* in
  `Documents/Grimoire Books`, where every later book goes. If that folder
  already has books in it (copied over from another computer, say), Grimoire
  opens the one you worked on most recently and makes nothing. A book made
  by an older version in `Documents/Grimoire` still opens where it is.
- `grimoire new` with no folder named starts *New Book* in your books
  folder.
- **The help caught up.** Eleven topics now cover what the last few versions
  added: where a book is kept and saving a copy, the caret in boxes, clicks
  in the menu and right-click in the outline, read aloud speed, taking a
  taught word back, one scene out of a deleted chapter, and every row of the
  menu.

## 0.9.0 · Where's my book?

A book is a folder of plain text files. That's what keeps it safe to sync
and readable anywhere, but a folder is easier to lose track of than a file.
Now Grimoire keeps track for you, and hands you one file when you want one.

- **One books folder.** A book you start by name goes in
  `Documents/Grimoire Books`, whatever was open at the time. (It used to
  land beside the book you had open, wherever that was.) A draft you bring
  in goes there too. A path still puts a book anywhere you like.
- **Where this book is kept.** *Esc › This book › Where this book is kept…*
  shows the folder, how many files it is, whether it's synced or only on
  this computer, and when you last saved a copy. `o` opens the folder, and
  `m` moves a book that's somewhere odd in with the others. From a terminal:
  `grimoire where`.
- **Save a copy: the whole book as one file.** *Esc › This book › Save a
  copy* (or `grimoire copy`) makes one `.zip` named for the book and the
  day, in `Documents/Grimoire Books/Copies`. Keep it somewhere safe or send
  it. It never replaces an earlier one.
- **Open a copy.** On any computer: *Open another book… › A book in another
  folder…* and give it the `.zip`, or `grimoire "My Novel 2026-11-16.zip"`.
  It opens as a book of its own in your books folder. The copy stays as it
  was, and nothing already there is touched.

Books you already have stay where they are, and open as they always did.

## 0.8.3 · The cursor stays put

- **No more cursor flashing along the top.** In Rainbow most of all, where
  the colours never stop moving, the cursor could be seen darting up to the
  title line and back many times a second. Each frame is now painted out of
  sight and handed to the terminal whole, in every theme.

## 0.8.2 · The one that reached the download page

0.8.0 and 0.8.1 were finished but never built for download: the machine
that makes the Apple silicon build had been retired. Nothing in Grimoire
itself changes here. This release is both of them, for everyone, so the two
lists below are what's new since 0.7.5.

## 0.8.1 · Three loose ends

- **Template Sheets do something.** Highlight a sheet in the outline and
  press `f`: you name the new note, and it opens in Characters or Places as
  a copy of the form, ready to fill in. The sheet stays blank for next time.
- **Take a taught word back.** *Esc › Settings › Words spellcheck was
  taught…* lists every word you told it to always ignore, this book's and
  your own. `d` on one and it's underlined again.
- **A chapter from the corkboard.** `c` adds a chapter at the end of the
  part and asks for its first scene, then you're back on the board with the
  new card. A chapter with no scenes yet still shows its heading there.

## 0.8.0 · A careful pass

Every part of Grimoire was read through again, start to finish. Nothing you
know has moved. A lot of small things are now right, and a few are new.

**New**

- **A caret in every one-line box.** Names, the synopsis, POV, author
  details, find and replace, and book paths: `←` `→` `Home` `End` and
  `Delete` work in them, so a typo in the middle is mended in the middle.
- **Empty the Trash.** `d` on the Trash itself, after one question.
- **One scene back out of a deleted chapter.** `u` on it in the Trash.
- **Change one match at a time across the book.** In the whole-book search,
  `Enter` in the replace box changes the highlighted match and moves on.
  `Ctrl-R` is still all of them, after asking. Going to a match keeps the
  search: `Ctrl-F` twice (or `/` in the outline) comes back to the same row.
- **Read aloud, slower or faster.** `-` and `+` while it reads. It's
  remembered.
- **The menu takes clicks**, and a right-click in the outline opens *This
  book* for the row under the pointer.
- `o` on a finished export opens its folder.
- `grimoire help` works, and `--help` lists `--pdf`, `--chapters` and
  `--words`.

**Your words, safer**

- A paste can no longer run as keystrokes over a list. (Pasted over the
  corkboard, the wrong word could send a scene to the Trash.)
- Leaving the corkboard gives the page back to you, not to the outline.
- `Ctrl-Z` and `Ctrl-X` leave the page alone while a box is up in front of it.
- Renaming a note or a chapter keeps every `[[link]]` to it.
- A scene saved with Windows line endings keeps its front matter.
- *Update the project map* never writes over a `project.md` it can't read.
- Recovered words whose scene has since gone are still offered, and kept in
  the Trash.
- Quotes in a synopsis come back exactly as typed, however often it's saved.
- Chapter 100 comes after chapter 99.
- A Git signing setup no longer stops a writing session being kept.
- Opening another book brings its own dictionary with it.
- A fix from *Check names* is one step to undo.

**Exports and bringing in a draft**

- A part with a loose scene beside its chapters keeps all of its chapters.
  They used to drop out of every export.
- An Interlude, a Coda or a Prelude no longer breaks the EPUB.
- A quote after a dash closes when it should: `"I never--" she said`.
- Loose scenes side by side get a scene break in Word and Markdown.
- Compiled Markdown keeps its paragraphs apart.
- The paperback PDF has the same margins on every page.
- Book, part and chapter titles get curly quotes like the prose.
- Taking a TK out leaves the quotes and brackets round it.
- A title page never says "about 0 words".
- A draft in an older Windows encoding, or in UTF-16, comes in as written.
  Chapters are found in a file with a paragraph on each line, hard-wrapped
  paragraphs are joined back up, and only real front matter is taken as
  front matter.

**Easier on the eyes and ears**

- Words on a highlighted row read in all nineteen themes. The quiet grey all
  but vanished on the selection in Tokyo Night, Nord, Rosé Pine and five more.
- The mouse wheel looks down the outline without it snapping back.
- The help's lists of keys are complete: moving by word, selecting with
  `Shift`, double-click.
- Read aloud tidies up after itself, says so when there are no speakers, and
  the arrows move the highlight while it's paused.
- Music: a long track has time to arrive, and `music.toml` is private to you.
- Spelling accepts "goin'" and "th-they".
- `Ctrl-I` on a bold italic word takes off only the italics, and a paste
  turns a tab into a space.

## 0.7.5 · Colour, not color (if you like)

- **Spelling in American, British, Canadian or Australian English.**
  *Esc › Settings › Spelling* steps through them, and it's remembered.
- **Now truly nothing is only in `Ctrl-K`.** *Writing tools* adds *Next TK
  or note*, *Look up the name here* (`Ctrl-O`) and the Pomodoro timer; *This
  book* adds *Save this session now*, *Compile to Markdown* and *Update the
  project map*. A test now keeps it that way.
- *Goals…*: `Esc` leaves them as they were (it used to save, and wouldn't
  close with an empty box); `Enter` saves.

## 0.7.4 · The page behaves like a page

- **Select with the keyboard.** `Shift` with the arrows, `Home`, `End`,
  `PgUp` and `PgDn` selects as it goes.
- **A word at a time.** `Ctrl-←` `Ctrl-→` (or `Alt`, or a Mac's `Option`)
  move by word, `Ctrl-↑` `Ctrl-↓` by paragraph, and `Ctrl-Home` `Ctrl-End` go
  to the top and end of the scene. `Ctrl-Backspace` and `Ctrl-Delete` delete
  a word.
- **Double-click** picks a word; a third click, the paragraph.
- **Details.** `i` in the outline (or *Esc › Writing tools › Scene details…*)
  sets a scene's status, POV, synopsis and word target, and whether it goes
  in exports. On a notebook note it sets the other names it's known by.
- On a Mac, `Option-←` no longer types a "b" into the prose, and no `Alt`
  shortcut types its letter by accident.
- On Windows, characters made with `AltGr` (`@`, `€`, `ł` on many keyboards)
  are typed again instead of ignored.
- A click or the mouse wheel over a box (the menu, the corkboard, `Ctrl-K`)
  no longer reaches the panes underneath; the wheel moves through the list.
- `Delete` in the outline sends the highlighted item to the Trash, like `d`.

## 0.7.3 · Paste, select all, italics, and a way back out of the Trash

- **`Ctrl-V` pastes**, from the computer's clipboard, into the page or into
  any box you're typing in. `Ctrl-A` selects the whole scene.
- **Italics and bold.** `Ctrl-I` and `Ctrl-B` put them on the selected words
  or the word at the cursor, and take them off again. Both are in
  *Esc › Writing tools* too, for terminals that send `Ctrl-I` as `Tab`.
- **Restore from the Trash.** `u` on something in the Trash puts it back in
  its old folder under its old name (making the folder again if it's gone).
  Also *Esc › This book › Restore from the Trash* and `Ctrl-K`. The outline's
  hints say so whenever you're in the Trash.

## 0.7.2 · A corkboard you can change, and nothing hidden

- **The corkboard does more.** `n` adds a card (a new scene) to the
  highlighted card's chapter, `r` renames one, `d` sends one to the Trash
  (asking first), and `<` `>` move a card earlier or later. The board comes
  back after each, on the right card. Its help page now says what a
  corkboard is for.
- **Nothing is only in `Ctrl-K` any more.** *Esc › This book* now has the
  corkboard, moving up and down, scene history, searching the whole book and
  writing sessions. *Esc › Writing tools* has find & replace and the name
  check. The page's key hints add `Ctrl-F` find and `Ctrl-T` notes.
- The corkboard says "other parts" (or acts, or books) in the book's own word.

## 0.7.1 · Find the corkboard

- The outline's key hints now include `b corkboard`, and *Esc › This book*
  has a *Corkboard…* row. It was only in `Ctrl-K` before.

## 0.7.0 · Hear it, shape it, set your goals

- **Read aloud.** *Esc › Writing tools › Read aloud* reads the scene out loud
  from the sentence you're on and highlights each sentence as it goes.
  `Space` pauses, `←` `→` go back or forward a sentence, `Esc` stops with the
  cursor where you stopped. Notes are never read out. It uses a natural Piper
  voice if one is installed, or the computer's own (the Mac and Windows
  voices, Speech Dispatcher or eSpeak on Linux), and nothing leaves your
  computer. *Settings › Reading voice…* picks another.
- **Book shapes.** *Start a new book…* now starts a **novel**, a **short
  story** (three chapters: a beginning, a middle and an end) or a **blank**
  book; `Tab` picks. From a terminal: `grimoire new --short-story <dir>`. The
  classroom lessons now start with a short story, so there's nothing to
  delete on Day 2.
- **Goals.** *Esc › This book › Goals…* sets the book's word goal and a
  day's, by typing or from a preset: a month of drafting (50,000 words, 1,667
  a day), a short story, or a novel. `g` on the Progress page gets there too.
- WAV files now play in the music player (Jellyfin and Plex).
- A draft brought in that's already past 80,000 words aims for the next ten
  thousand.

## 0.6.0 · Bring your draft, see your progress

- **Bring in a draft you already have.** A Word file, Markdown or plain text
  comes in as a new book, split into chapters at its headings and scenes at
  its scene breaks, with italics and bold kept. A title page or anything else
  before the first chapter goes into Notes, and every word comes across.
  *Esc › Open another book… › Bring in a draft…*, a draft's path typed into
  *Start a new book…*, or `grimoire import draft.docx` from a terminal.
- **Progress.** Click the word count at the bottom left, or *Esc › Writing
  tools › Progress…*: your words each week for the last eight weeks, your pace
  lately, and roughly when you'll reach your goal at that pace. It cheers you
  on and never nags: no streaks, no days in a row. Grimoire keeps the record
  from now on, one line a day in the book's hidden `.grimoire` folder.
- **Packages for Debian, Ubuntu and Fedora.** Each release now comes with a
  `.deb` and an `.rpm` for x86-64 and ARM, handy for school labs. On Windows,
  `grimoire.exe` no longer needs the Visual C++ runtime.
- A twenty-second demo at the top of the README and the website, drawn by
  Grimoire itself.

## 0.5.9 · New books on macOS and Windows

- A new book started from the menu now says it's ready on macOS and Windows
  too, and the new-book box keeps a long folder path inside its edges.

## 0.5.8 · A calmer menu, and new books from inside

- **The menu is short now.** `Esc` opens nine rows instead of two dozen. The
  rest sits one step down in small groups (*This book*, *Writing tools*,
  *Settings*, *Help & about*), and `←` or `Esc` comes back out.
- **Every row says what it does.** Whichever row is highlighted gets a line
  of plain explanation underneath, and `?` opens the help page for it. So
  *Turn echo words on* now tells you it lights up a word you've used again
  too soon.
- **Start a new book from inside Grimoire.** *Esc › Start a new book…* asks
  for a name, shows where it'll live, saves and puts away the book you're
  in, and opens the new one. No terminal needed.
- **Switch books.** *Esc › Open another book…* lists the books you've had
  open, newest first, or opens one from its folder. Each is in `Ctrl-K` by
  name too. Music, the Pomodoro and your theme carry across.
- Two new help pages: *Your books*, and *The menu, row by row*, which goes
  through every row.

## 0.5.7 · Say hello to Catfinity

- *About Grimoire…* now mentions the studio's other work: Catfinity Studios
  makes **Catfinity**, an idle cat RPG for iPhone and Android. `c` (or a
  click on its line) opens its page. `grimoire --version` mentions it too.

## 0.5.6: grimoiretui.com

- Grimoire has its own home now: **grimoiretui.com**. *About Grimoire…*
  and the installers point there, and the old address forwards to it.

## 0.5.5: The license, in plain words

- **License** is a new help topic: Grimoire is MIT, so commercial use is
  welcome, credit is required (keep the copyright notice and license with
  it), your books are entirely yours, and a donation is appreciated but never
  required. `l` in *About Grimoire…* opens it, and so does `Ctrl-K` ›
  *License*.
- *About Grimoire…* says the same in two lines.

## 0.5.4: Help, About and Donate

- **Help inside the app**: 24 topics explaining every feature, from getting
  started to compiling and sync. `F1` opens it anywhere, `?` wherever you
  aren't typing, or *Help…* in the menu and `Ctrl-K`. It opens on the topic
  for where you are, and typing searches every topic.
- `F1` now opens Help; `Esc` is the menu.
- **About Grimoire…** says which version you're running and that it's made by
  Catfinity Studios, with a link to catfinity.com. `grimoire --version` says
  the same.
- **Donate…**: Grimoire is free and a donation is never required, but it's
  appreciated and goes toward Grimoire's development. The box opens the
  Ko-fi page.
- Writing sessions: `l` opens a session's changes, like `→`; `h` no longer
  does.

## 0.5.3

- **The Rainbow theme's colours flow**: the spectrum across its borders, titles
  and progress bar glides round the wheel every twelve seconds (it used to
  drift so slowly it looked still).
- Fixed on a Mac: a scene with an accented name listed each saved version
  twice in its history.

## 0.5.2: a paperback and a proper ebook

- **Paperback** (Export ▸ Paperback, or `grimoire export --paperback --trim
  6x9`): a print-ready interior: a DOCX for Word, and a PDF when LibreOffice
  is installed. Trim 5×8, 5.25×8, 5.5×8.5 or 6×9, mirrored margins with KDP's
  gutter for the page count, author and title running heads, every chapter on
  a right-hand page with a small-caps lead-in (or a drop cap), justified and
  hyphenated text, an ornament between scenes, a title and copyright page.
  `[paperback]` in `novel.toml` sets the font, size, ornament and drop caps.
- **EPUB**: a cover (`cover.jpg` in the book), a contents page, `[ebook]`
  metadata (language, ISBN, publisher, description, subjects, series) and back
  matter. EPUBCheck-clean.
- **Back Matter**: a new section for Acknowledgements, About the Author and
  Also By, per edition like Front Matter.
- The paperback and the ebook are compiled exactly like the manuscript: no
  empty chapters, curly quotes and real dashes, TKs kept and warned about, a
  Prologue's own heading, samples.

## 0.5.1: compiled for submission

- **Export compiles a submission manuscript in standard manuscript format**
  (William Shunn's modern standard): a title page with your contact block,
  byline and rounded word count; "Surname / KEYWORD / page" on every page
  after it; parts and chapters a third of the way down, a part sharing its
  first chapter's page; `#` between scenes; END.
- **Manuscript look…**: Modern (Times) or Classic (Courier, underlined
  italics, straight quotes), Letter or A4, double or 1.5 spacing, five
  chapter-heading styles, flush or indented first paragraphs, END / THE END /
  none, and the header keyword.
- **Author details…**: legal name, byline, address, phone, email and agent,
  for the title page.
- **Samples for agents**: chapters X–Y, the first N chapters, or whole scenes
  up to N words. The title page still gives the whole book's count.
- **PDF**, through LibreOffice when it's installed.
- **Typography in every export**: curly quotes and apostrophes, real dashes and
  ellipses. Your files are left as you typed them.
- **Nothing blank**: empty scenes, chapters and parts are left out, and `#`
  only ever sits between two written scenes.
- **TKs stay visible** (they were dropped mid-sentence), and export lists
  where they are first.
- **A Prologue or Epilogue keeps its own heading.**
- Fixed: reordering sections could reduce an unreadable `novel.toml` to one
  line.

## 0.5.0: safe in every sync service

A complete pass over how a book behaves in pCloud, Google Drive, Dropbox and
Box (and OneDrive, iCloud Drive, Syncthing), checked against each service's
documented behaviour and tested on a real pCloud Drive.

- **Conflict copies from every sync service are recognised**: Dropbox's
  "conflicted copy", pCloud's "(conflicted)", Box's "(1)", OneDrive's device
  suffix, iCloud's "2", Syncthing's "sync-conflict", Google Drive's variants,
  and Grimoire's own, named in the tree ("Dropbox copy"), never counted or
  exported twice, and moved with their scene. `⚠ N conflicts` shows in the
  status bar until you settle them.
- **Settle conflicts…** puts both versions side by side: take the copy, keep
  the scene, or keep both. One `Ctrl-Z` undoes it; nothing is ever deleted.
- **A file your sync service hasn't downloaded, or can't deliver offline,
  never stops a book opening.** It's shown as *offline*, never saved over, and
  read once it arrives. An online-only placeholder (empty, or iCloud's stub) is
  never taken for a scene cut to nothing or deleted.
- **A file that blinks** while a service replaces it, or that is still
  arriving, is no longer sent to the trash or taken in half-written.
- **Saves never write a file in place**: a temp name every service ignores,
  retried while another program holds the file, and the words kept in
  recovery until it succeeds.
- **Every name Grimoire makes is safe on every service and system**: no
  characters Windows forbids, no reserved names, nothing too long, never two
  names that differ only by capitals or accents. Pairs like that already on
  disk are marked *name clash*.
- **Writing-session history lives on each machine, outside the book**, where
  no sync service can damage it; an older book's history can be moved out.
- **The phone never saves over words** that arrive just after its own save,
  and moving its shelf never loses a file that changes mid-move.
- Grimoire says which sync service a book is in.
- Fixed: an unreadable `novel.toml` could be replaced by a one-line file at
  launch; a scene that became unreadable could spawn a conflict copy every two
  seconds.

## 0.4.7

- **Custom themes mix and match**: under the swatches, choose any theme's
  Pomodoro world and any theme's Visualizer (`←` `→`), previewed live in the
  pane: Kanagawa's great wave with Synthwave '84's neon grid, say.
- **Rainbow's Pomodoro is redrawn**: five fine ribbons curving in braille,
  standing in two soft clouds, a light running slowly along the outer band by
  day, instead of chunky blocks.
- **Tokyo Night's Visualizer is a neon city**: night-blue towers with warm and
  cool windows set into them, a neon roofline on each, a mast with a slow red
  light on the tallest, neon smeared on the wet street.
- The spelling popup is wide enough for its own hint.
- **The README has screenshots**, drawn by Grimoire itself.

## 0.4.6

- **The garden is gone.** The pane under the tree has two views, the
  **Pomodoro** and the **Visualizer**; `←` `→` switches between them.
- **Every theme has its own Pomodoro world**: a wizard's tower for Grimoire, a
  castle and bats for Dracula, snowy peaks and the aurora for Nord, cats on a
  fence for Catppuccin, the great wave for Kanagawa, a neon horizon for
  Synthwave '84 (its striped sun is the clock), a rainbow over the hills for
  Rainbow: nineteen in all. Lost Forest and custom themes keep the glade.
- **The ground fills in behind the sun** as a session goes, and a paused sun
  waits, dimmed.
- **The Visualizer looks different in every theme** too: meters, beads,
  dotted frost, a lit skyline, a synthwave grid, a rolling wave, a mirrored
  prism, and custom themes keep the original.
- **It always names the song**, cut to fit, in its title or written along the
  bottom and lit as the song plays.
- **Calmer**: a gentler beat, fewer stray peak marks, and a quiet resting line
  with the reason when nothing's playing.

## 0.4.5

- **Volume steps evenly**: each `+` or `-` moves it about ten (100 → 90 → 80),
  where YouTube Music used to lurch 100 → 74 → 55 because the step was taken
  on the scale it accepts rather than the one it shows.
- **Below full volume, the music pane shows the level** (`70%`) beside the time.

## 0.4.4

- **Click a misspelt word** (or right-click it) for its fixes, right under the
  word, in the word's own capitals, or tell Grimoire to stop calling it one:
  for now, always in this book, or always in every book. Typing anything else
  just carries on writing.
- A spelling fix undoes with one `Ctrl-Z`.

## 0.4.3

- **The music pane takes every one of the player's keys** when it's
  highlighted: `[` `]` change track, `←` `→` seek ten seconds, `space`, `r`
  repeat, `s` shuffle, `+` `-` volume, `l` like. Its edge names them while it
  has focus.
- **Repeat, shuffle, volume and like are on screen**: under the player's
  progress bar, and as `↻` `↻1` `⇄` `♥` beside the pane's time. Before, `r` and
  friends worked but nothing showed it, so they looked broken.
- **Every key says what it did**: "repeat: one", "shuffle on", "volume 100:
  as loud as it goes", read back from the player once it has applied the
  change, and a command the player refuses now says why instead of vanishing.

## 0.4.2

- **A spellbook heads the tree**: an open grimoire, light rising from its
  spine, sparkles twinkling above it, in your theme's colours, and in every
  colour under Rainbow. It steps aside on short windows so the outline keeps
  its rows.
- **Focus mode says where it is**: `^D focus mode` sits right after `Esc menu`
  in the status bar, and the idle timer's title reads `F2 timer · ^D focus
  mode`. The running timer now says `writing · 18:04` rather than `focus`, so
  "focus" only ever means focus mode.

## 0.4.1

- **Ten new themes**: Rosé Pine, One Dark, Monokai, Kanagawa, Ayu Mirage,
  Night Owl, Material Palenight, Synthwave '84, GitHub Dark, and **Rainbow**,
  where everything drawn in the accent (focused borders, titles, the progress
  bar, the word count) is a slowly drifting spectrum, the spectrum view's bars
  climb from red to violet, and the clearing is every colour at once.
- **The theme picker shows each theme's colours** beside its name, and scrolls
  on a short terminal.

## 0.4.0

### Keeping every word

- **Changes made elsewhere are never overwritten.** If Obsidian, a sync app or
  the phone changes a scene while Grimoire is open, Grimoire shows the new
  version; if you had unsaved words in it too, they're kept beside it as
  "Scene (from laptop, …)", marked *parked copy* in the tree. Scenes added,
  moved or deleted outside Grimoire show up by themselves; a deleted scene is
  never brought back, and any unsaved words from it go to the trash.
- **One file that isn't UTF-8 no longer stops a book opening.** It's shown
  read-only and never rewritten.
- **The recovered-words box never throws words away on a keystroke:** choose
  with ↑↓ and `Enter`. "Keep the saved versions" puts the recovered words in
  the trash rather than deleting them.
- **Moving a section right after typing** no longer loses the last few
  seconds of writing.
- **Two things with the same name deleted in the same second** both stay in
  the trash.
- **A move that can't finish** (a locked folder, a sync app holding a file)
  puts everything back, and anything a crash left mid-move reappears in the
  tree next time the book opens.
- **Undoing a move keeps its link fixes**, and a new scene no longer inherits
  a deleted scene's undo or history.
- **Find and replace match whole words in their exact case** by default:
  `Ctrl-W` for inside words, `Ctrl-E` for any case, and one `Ctrl-Z` undoes a
  replace across the whole book.

### Writing

- **Focus mode** (`Ctrl-D`): just your prose, centred, with a quiet status
  line. `Esc` still opens the menu; `Ctrl-D` again brings everything back.
- **A readable line length**: prose wraps at 72 columns, centred. *Line
  width* in Settings changes it (60 / 72 / 80 / 100 / full).
- **Typewriter scrolling**: in focus mode the line you're writing stays
  mid-screen; elsewhere you're never drafting on the bottom row.
- **Notes that never reach the book**: `%% like this %%` (Obsidian's comment
  syntax, may cross lines) and TK, dimmed in the editor, left out of every
  word count, compile and export, kept on disk exactly as typed. **`Ctrl-T`**
  lists every note and TK in the book; type to filter, `Enter` goes there.
- **Sprints**: *Start a sprint…* sets a word goal and minutes, starts the
  timer, and the status bar counts `sprint 212/500 · 14:32`. A scene's
  `target:` shows as progress in the editor's title.
- **Revision passes**: *Next scene still in draft*, and *Echo words* (the same
  word again within forty).
- **A scene beside**: `v` in the tree shows another scene, read-only, next to
  the one you're writing. `Esc` closes it; `Enter` switches to writing in it.
- **An empty scene says how to start.**

### Around the desk

- **The Esc menu has the new tools**: focus mode, a scene beside, notes &
  TKs, next scene in draft, echo words and sprints; Settings has line width
  and typewriter scrolling. Rows that can't do anything right now are hidden,
  and the menu scrolls on a short terminal. From the editor, the menu's
  New/Rename/Delete act on the scene you're writing, as `Ctrl-K`'s always did.
  Lists answer PgUp/PgDn and Home/End throughout.
- **Export… is in the menu**: Word, EPUB or Markdown from one dialog, which
  now fits an 80-column terminal. Compile and the project map are still in
  `Ctrl-K`.
- **A new book opens on its Novel Format guide**, written as plain prose.
- **New books count in parts again** (Part One, `p` new part). Older books
  keep their folders' names: a book an earlier version switched to pages
  keeps its pages, and one with its own label (Act, Book) is untouched.
- **The spectrum works on Linux**: it hears whatever the machine plays through
  PipeWire (`pw-record`) or PulseAudio (`parec`), only while the view is
  showing; with neither installed it says so instead of sitting blank.
  `GRIMOIRE_MONITOR=<sink>` listens to a different output.
- The menu leaves out *Music player* while music is off; history compares each
  version with now ("6 words shorter"); resuming an empty scene says it was
  left open; corkboard cards without a synopsis show the scene's first line; a
  character note's title names its section.

### Under the hood

- The book's logic lives in `grimoire-core`, shared with the phone app, which
  now builds from the same repository.
- Tests run on Linux, macOS and Windows for every change, with clippy and
  rustfmt enforced.

## 0.3.6

- **`Esc` closes an open character note** whichever pane you're in. 0.3.5
  promised this but only did it with the note itself focused; from the editor
  it opened the menu and left the note up. `Ctrl-O` on the same name (or on
  none) now puts the note away too.
- **The status bar leads with what `Esc` does**, so an 80-column terminal no
  longer cuts "Esc menu" off the end.

## 0.3.5

- **`Esc` opens the menu**, from any pane, with no more reaching for `F1`, which
  many keyboards only send with `Fn` held (it still works). `Esc` again closes
  it and puts you back where you were, so it no longer drops you from the
  editor into the tree; `Shift-Tab` does that. A selection in the editor, or
  an open note beside it, is closed by the first `Esc`.
- **Quit Grimoire** is in the menu, at the bottom. It saves everything first,
  like `Ctrl-Q`.

## 0.3.4

- **"today" always moves when you write.** It's the day's net change in the
  manuscript, shown below zero (`today −29`) after cutting more than you've
  written, instead of sitting at 0 until you'd written the cut words back.
  Deleting a scene or bringing it back with `Ctrl-Z` doesn't change it, cut and
  paste within the book comes out even, and it starts over at midnight even if
  Grimoire stays open.

## 0.3.3

- **Closing the terminal window really closes Grimoire.** It used to be left
  running, stuck at full CPU on the closed terminal (a crossterm reader that
  never returns), without the save-on-close ever happening. Keys are now read on
  their own thread, so closing the window saves and exits in a moment.

## 0.3.2

- **Everything in the tree moves**: drag a section, or press `K`/`J` on it, to
  reorder the sections (saved in `novel.toml`; the trash stays last). Notes
  without a number in their filename can be moved too: the folder is numbered
  on the first move. All of it undoes with `Ctrl-Z`.
- **A shorter menu**: themes, music source, music, spellcheck and tree icons
  are in `F1` → **Settings…**, which opens a menu of its own.

## 0.3.1

- **Undo in the tree**: `Ctrl-Z` outside the editor takes back a delete,
  rename, move (a whole drag at once) or new item; `Ctrl-Y` does it again. A
  deleted item comes back out of the trash to where it was. Typing is still
  undone from the editor.
- **Tree icons are optional** and start off: F1 → *Turn tree icons on*.

## 0.3.0

- **A tree in sections**: Novel Format, Manuscript, Characters, Places, Front
  Matter, Notes, Research, Template Sheets and Trash, each with its own symbol,
  every section and folder foldable, headed by the book's title.
- **Pages** are the book's largest division (they were parts): `p page`.
- **Front matter by edition** (Manuscript Format, Paperback, Ebook), with
  starter title, copyright and dedication pages, left out of exports until
  you include them. The EPUB takes the Ebook pages; Word takes the Manuscript
  Format ones.
- **Template Sheets** for a character and a setting, and a Novel Format guide.
- **Older books are upgraded once, on opening**: notebook folders move into
  their sections, parts become pages, links follow.
- Popup keys stand out in the accent colour; the clearing pane has a view
  switcher (`◂ clearing spectrum garden ▸`); the garden is titled.

## 0.2.0

Nothing written is one keystroke from gone, and a hundred scenes are easy to
find and shape.

- **Autosave**, two seconds after you stop typing, through temporary files so
  a crash can't tear a scene; closing the window or quitting saves first.
- **Recovery**: words that couldn't be saved are offered back next launch.
- **Undo and redo**, a word at a time; typing replaces a selection; paste is
  one step; Ctrl-X cuts.
- **Scene history** (`H`): dated versions with a word diff; restore any.
- **Command palette** (`Ctrl-K`): every action, scene, note and theme by name.
- **Find and replace** in a scene (`Ctrl-F`) or across the book (`/`), with a
  confirm before replacing across scenes.
- **Name drift**: near-miss spellings of notebook names, fixed in one go.
- **Spellcheck** with a bundled en_US dictionary that knows your notebook's
  names; `F8` for suggestions; words you add go in `dictionary.txt`.
- **Move scenes and chapters** (`Alt-↑/↓`, `K`/`J`, or drag in the tree),
  across chapters and acts, with `[[links]]` kept pointing at the right files.
- **The corkboard** (`b`): index cards with POV colours, status, synopsis and
  words against target; filter by POV; edit on the card.
- **The codex** (`Ctrl-O`): a notebook note beside the scene, with every scene
  that mentions it.
- **Export for readers**: Word (standard manuscript format), EPUB and Markdown,
  whole book or chosen acts; also `grimoire export`.
- **Resume** where you left off, on any computer the book reaches.
- **Writing sessions**: optional Git history labelled like a diary, with
  background backup to a remote.
- **Music is off by default**; turn it on from the menu or palette.

## 0.1.0

The first release, and the first with ready-to-run downloads, with no Rust
toolchain needed.

Built for Windows (x64), macOS (Apple Silicon and Intel) and Linux (x86_64 and
ARM64); the one-line installers are below.

**What's in it**

- A manuscript that is just folders and Markdown files: the directory tree is
  the outline. New books start as three acts of nine chapters with three scenes
  each, plus a notebook and a visible trash.
- Create, rename and delete parts, chapters and scenes from the tree; deleting
  moves things to the trash rather than destroying them.
- Word counts and daily progress, a project map, and `grimoire compile` to
  assemble the manuscript.
- Music while you write: YouTube Music, Spotify (macOS and Linux), Jellyfin and
  Plex. `grimoire music-setup youtube-music` installs and connects YouTube Music
  on all three systems.
- Themes, switched with `F9`.
