<img src="assets/readme/banner.svg" alt="grimoire: a terminal writing desk for novels" width="100%">

**[grimoiretui.com](https://grimoiretui.com)** · [free classroom curriculum](https://grimoiretui.com/learn/) · Rust + [Ratatui](https://ratatui.rs) · MIT · macOS, Linux and Windows · made by [Catfinity Studios](https://catfinity.com), makers of [Catfinity](https://catfinity.com/catfinity/)

<a href="https://ko-fi.com/F2F21E0DK0"><img height="36" style="border:0px;height:36px;" src="https://storage.ko-fi.com/cdn/kofi6.png?v=6" alt="Buy Me a Coffee at ko-fi.com"></a>

Grimoire is a cozy little writing desk for your novel, and it lives right in
your terminal. It understands how a book comes together, from parts and
chapters down to scenes and word goals, and it keeps every word you write in
plain files you can open with anything, even `cat`.

<p align="center"><img src="assets/readme/demo.webp" alt="Half a minute with Grimoire: the welcome page, an example book opening, a sentence being written, the Esc menu where each row explains itself, the corkboard, the themes changing live, and the Progress page's weekly bars" width="100%"></p>

<p align="center"><img src="assets/screenshots/themes.webp" alt="Grimoire's desk (the outline, a scene of Alice in Wonderland, the timer's little world and the music pane) changing through all nineteen themes, from Rainbow to GitHub Dark" width="100%"></p>

<p align="center"><b>Nineteen themes. Press <code>F9</code> on the desk to choose one.</b><br>
<a href="#themes">See every one below</a> · or <a href="https://grimoiretui.com/#themes">try them on the website</a>, which switches too.</p>

<img src="assets/readme/rule.svg" width="100%" alt="">

## Why it exists

Most novel apps make you pick. Some tuck your manuscript away in a database you
can't open without them. Others are lovely text editors that have no idea what
a chapter is.

Grimoire wanted both: an app that understands your book, and files that stay
yours. So **your folders are your outline.** There's no hidden index, which
means there's nothing for two computers to squabble over when your book syncs.
Moving a scene is just renaming a file, and backing up is just copying a
folder.

And if Grimoire ever disappears, your book doesn't. That promise came first,
and everything else was built around it.

## Install

**[Download Grimoire 0.10.0](https://github.com/kelsierbot/GrimoireTUI/releases/tag/v0.10.0)**

**Windows**: open PowerShell or Command Prompt and paste:

```powershell
powershell -ExecutionPolicy Bypass -c "irm https://github.com/kelsierbot/GrimoireTUI/releases/latest/download/grimoire-tui-installer.ps1 | iex"
```

**macOS and Linux**: in a terminal:

```sh
curl --proto '=https' --tlsv1.2 -LsSf https://github.com/kelsierbot/GrimoireTUI/releases/latest/download/grimoire-tui-installer.sh | sh
```

Then open a **new** terminal (on Windows, Windows Terminal is best) and run
`grimoire`. Nothing else to install: no Rust, no build tools. The installer
puts `grimoire` in `~/.cargo/bin` and adds that to your `PATH`. Builds are for
Windows x64, macOS (Apple Silicon and Intel) and Linux (x86_64 and ARM64);
every download is on the [releases page](https://github.com/kelsierbot/GrimoireTUI/releases).

**With Homebrew** (macOS or Linux):

```sh
brew tap kelsierbot/tap
brew trust kelsierbot/tap
brew install grimoire
```

`brew upgrade` then brings each new release.

**With winget** (Windows):

```powershell
winget install CatfinityStudios.Grimoire
```

`winget upgrade CatfinityStudios.Grimoire` brings each new release. New versions can take a day or so to reach winget after they come out here.

**Debian and Ubuntu**: a package, handy for a school lab or anywhere IT
installs things for everyone:

```sh
curl -LO https://github.com/kelsierbot/GrimoireTUI/releases/latest/download/grimoire_amd64.deb
sudo apt install ./grimoire_amd64.deb
```

**Fedora** (and other RPM systems):

```sh
sudo dnf install https://github.com/kelsierbot/GrimoireTUI/releases/latest/download/grimoire.x86_64.rpm
```

On ARM it's `grimoire_arm64.deb` and `grimoire.aarch64.rpm`. The same commands
again bring you up to date.

Settings live in `~/.config/grimoire` (`%USERPROFILE%\.config\grimoire` on
Windows) and your books go in `Documents/Grimoire Books`, starting with *My
First Book* the first time you run it.

**Linux needs two things every desktop distro already has:** glibc 2.35 or
newer (Ubuntu 22.04, Debian 12, Fedora 36 and later), and ALSA's audio library.
Minimal installs, servers, containers and WSL can be missing the library, and
then `grimoire` stops with `libasound.so.2: cannot open shared object file`.
Install it and run `grimoire` again:

```sh
sudo apt install libasound2t64   # Ubuntu 24.04+, Debian 13+ (older: libasound2)
sudo dnf install alsa-lib        # Fedora
sudo pacman -S alsa-lib          # Arch
```

### From source

Requires Rust 1.85 or newer.

```sh
git clone https://github.com/kelsierbot/GrimoireTUI
cd GrimoireTUI
cargo install --path .
```

The crate is `grimoire-tui`; the binary it installs is `grimoire`. On Windows,
install Rust with [rustup](https://rustup.rs) and let it add the Visual Studio
C++ build tools.

```sh
grimoire                          open your manuscript
grimoire ~/novels/the-archive     open a specific one
grimoire new ~/novels/next-one    start one (add --short-story or --blank)
grimoire import draft.docx        bring in a draft you already have
grimoire where                    say where your book is kept
grimoire copy                     the whole book as one .zip, to keep or send
grimoire "My Novel 2026-11-16.zip"   open a copy as a book of its own
grimoire help                     the commands and flags, in short
grimoire music-setup              install + connect YouTube Music
```

With no arguments it opens the current directory if it's a manuscript,
otherwise the last one you had open. The very first time on a computer it
opens the newest book in `~/Documents/Grimoire Books` (so books copied over
from another machine are found). When there's no book yet, a welcome page asks
how you'd like to begin: a new book, a draft you bring in, an example to look
around in (*Alice in Wonderland*, all of it), or a book you already have.
Nothing is made until you choose.

<p align="center"><img src="assets/screenshots/welcome.png" alt="The welcome page: a tower on night hills over the word GRIMOIRE, and four ways to begin: start a new book, bring in a draft, look at an example book, or open a book you already have" width="100%"></p>

Already inside Grimoire? *Esc › Books › Start a new book…* asks for a name, draws
the outline you'll start with, and opens it on its first scene, ready to type.
A new book is a **novel** (three acts of nine chapters), a **short story** (three
chapters: a beginning, a middle and an end) or **blank**, and a novel can be split
into acts, parts or books. *Esc › Books › Open another book…* lists your recent
books first, then the others it finds on this computer. Each title shows its
folder, so you can tell two copies apart.

<p align="center"><img src="assets/screenshots/new-book.png" alt="Start a new book, in One Dark: a name, a shape and what the big pieces are called, beside a small drawing of the outline it makes" width="100%"></p>

**Got a draft already?** Grimoire brings in a Word file (`.docx`), Markdown or
plain text and splits it into chapters and scenes for you: chapters at its
headings, scenes at its scene breaks (`***`, `#`), with italics and bold kept.
Anything before the first chapter, like a title page, lands in Notes, and every
word comes across. From Google Docs, download it as Word first. In the app it's
*Esc › Books › Bring in a draft…*. It shows the drafts it finds in Documents,
Desktop, Downloads and your synced folders, so pick yours, or drop the file on
the window. From a terminal it's `grimoire import <file>`, with a second path to
put the book somewhere else than your books folder.

<p align="center"><img src="assets/screenshots/files.png" alt="Bring in a draft, in Nord: the drafts Grimoire found in Documents, Desktop and Downloads, the newest first, with the folder and the day beside each" width="100%"></p>

## On disk

**Where's my book?** A book is a folder of plain text files, not one file,
and Grimoire keeps track of it for you. Every book you start by name goes in
`Documents/Grimoire Books`. *Esc › Books › Where this book is kept…* shows
the folder and the latest local backup. It identifies recognized sync folders.
Check your sync app to see whether a transfer has finished.
*Rename this book…* changes the title on the shelf and in exports. The folder keeps its name.
If a book cannot open after a move and cannot return to its old folder, the desk
pauses writing and shows both locations. Press `O` to open the moved folder or
`Enter` to retry.

**Want one file?** *Save a copy* (same menu, or `grimoire copy`) makes the
whole book one `.zip`, named for the book and the day, in
`Documents/Grimoire Books/Copies`. The ZIP includes recovery drafts and empty chapters. Download any online-only scenes first. Grimoire
on any computer opens it again as a book of its own (*Open another book…*, or
`grimoire that-file.zip`), and it's an ordinary zip, so the book is readable
without Grimoire too.

Folders are containers, at any depth. Files are scenes. Order comes from the
name: a leading `01-` sorts the file and is stripped for display.

```
the-archive/
├─ novel.toml                    title, author, word targets, part_label
├─ Novel-Format.md               How this book works: a short tour
├─ manuscript/
│  ├─ 01-Act-One/
│  │  ├─ 01-Chapter-One/
│  │  │  ├─ 01-Scene-One.md      a scene
│  │  │  ├─ 02-Scene-Two.md
│  │  │  └─ 03-Scene-Three.md
│  │  └─ 02-Chapter-Two/ …
│  ├─ 02-Act-Two/ …
│  └─ 03-Act-Three/ …
├─ characters/                   the notebook: names here teach the
├─ places/                         spellchecker and the codex
├─ front-matter/
│  ├─ 01-Manuscript-Format/      title page for a Word submission
│  ├─ 02-Paperback/              title, copyright, dedication
│  └─ 03-Ebook/                  title, copyright, dedication
├─ back-matter/                  acknowledgements, about the author, also by
├─ notes/
├─ research/
│  └─ 01-Sample-Output/
├─ template-sheets/              Character Sketch, Setting Sketch (f copies one)
└─ .grimoire/                    session state, gitignored
   └─ trash/                     what you delete, still shown in the outline
```

The outline shows each of those as a section (How this book works, Manuscript,
Characters, Places, Front Matter, Notes, Research, Template Sheets, Trash),
and every section and folder folds. A symbol beside each row is off to begin
with; *Esc › Settings › Outline icons* turns them on. The pane is headed
with the book's title and, when the window is tall enough to spare the rows,
an open spellbook with light rising from its spine.

**A new book arrives with its shape already standing:** three acts of nine
chapters, three scenes in each: twenty-seven chapters, eighty-one scenes, all
of them empty. The structure is a suggestion you rearrange; the writing is
never presumed. You pick what the largest pieces are called when you start:
acts, parts or books. It's `part_label` in `novel.toml`, any word will do, and
the app says your word back everywhere it names one.

**Front matter goes by edition.** Pages in `Manuscript Format` go into the Word
export, pages in `Ebook` into the EPUB, and pages loose in `front-matter/` into
both. The starter pages are left out until you've written them: press `i` on one
and choose *goes in* (`compile: false` in the file).

**Books from earlier versions are brought into this shape once, when they
open:** Characters, Places and Research move out of `notes/` into sections of
their own, missing sections are added, and `[[links]]` follow every move. Nothing
is deleted. A big book opens folded down to the first scene, so launching
shows you the shape rather than a hundred rows.

Scene metadata lives in YAML frontmatter:

```yaml
---
title: Gravel
pov: Wren
status: draft
synopsis: Confronts the caretaker in the lot.
target: 1200
---
```

Frontmatter is **round-tripped verbatim**. Grimoire reads a few keys and never
rewrites the block, so Obsidian and anything else can own fields it has never
heard of.

## Keys

Everything is one `Esc` away, in eight small groups: *Write*, *Revise*,
*Outline*, *Goals & progress*, *Export*, *Books*, *Settings* and *Help*. What a
group holds shows beside it before you go in. Whatever row you're on says what
it does, in plain words, and `?` opens the help page for it. Or just type:
the menu looks for whatever comes to mind.

<p align="center"><img src="assets/screenshots/menu.png" alt="The Esc menu in Tokyo Night: the groups at the left, what Revise holds at the right, with Show repeated words picked and explained underneath" width="100%"></p>

And every feature is explained inside: `F1` (or `?` outside the page) opens the
help on the topic for where you are, whether that's the outline, the page, the
timer or the export box. Type to search every topic. *The menu, row by
row* goes through every row, and *Every key* lists every key. *About Grimoire…*
(in *Help*) says which version you're running, and who made it
(`grimoire --version` from a terminal). On the desk, `F10` shows you the last message again, whole.

<p align="center"><img src="assets/screenshots/help.png" alt="The help in Catppuccin Mocha, opened with F1 from the page: the topics on the left, Writing open on the right" width="100%"></p>

| Key | |
|---|---|
| `Esc` | **the menu**, from anywhere: everything Grimoire can do, in eight groups, with *Find anything…* at the top and *Quit Grimoire* at the bottom. `Esc` again closes it; with a note or a scene open beside, the first `Esc` closes that |
| `F1` · `?` | **the help**: every feature explained, opened on the topic for where you are. `?` works wherever you aren't typing; on the page it's a question mark |
| `Ctrl-K` | **find anything**: every action, scene, note and theme by name, with its key |
| `Tab` / `Shift-Tab` | the next pane, or the one before: the outline, the page, the note beside it, the timer, music |
| `↑ ↓` · `j k` | move in the outline; `PgUp` `PgDn` a screenful, `Home` `End` to the first and last row |
| `Enter` · `Space` | fold or unfold a section or folder · open a scene |
| `→` `l` / `←` `h` | expand / collapse, or jump to parent |
| `n` | new scene: at the end of the selected chapter (a selected part's last chapter); in another section, a character, place, note, document or sheet there |
| `c` | new chapter: named for you ("Chapter Two"), at the end of the part you're in |
| `p` | new act (or part, or book): named for you ("Act Two"), at the end of the manuscript |
| `N` | new folder beside the selected one: outside the manuscript; in it, a chapter or part |
| `r` | rename what's selected: the file is renamed to match and keeps its place |
| `d` · `Delete` | delete what's selected: asks first, then moves it to `.grimoire/trash`. On the Trash itself, `d` empties it for good, after one question |
| `u` *(in the Trash)* | restore the selected item and show its destination. A top-level item gets its old folder back if needed. A single scene from a deleted chapter goes to the top of its section if its old folder is gone |
| `i` *(in the outline)* | details: a scene's status, POV, synopsis and word target, and whether it goes in exports; on a note, the other names it's known by (*Esc › Outline › Scene details…* too) |
| `Ctrl-Z` `Ctrl-Y` *(in the outline and on the corkboard)* | undo · redo a delete, rename, move, new item or changed details: a delete comes back from the trash to where it was |
| `Alt-↑` `Alt-↓` · `K` `J` | move what's selected up or down: a scene or folder crosses chapters and parts at the ends, a section changes places with its neighbour. With the mouse, drag a row and it lands where you drop it |
| `H` | the scene's history: every kept version, what changed, restore any |
| `b` | the corkboard |
| `/` | find in the whole book |
| `Ctrl-F` | find in the scene (`Ctrl-F` again: the whole book) · `Tab` to replace · `Enter` there changes this match and moves on · `Ctrl-R` replaces all (in the whole book it asks first) |
| `Ctrl-F` `Ctrl-F` *(after going to a match)* | back to the same book-wide list, on the same row (`/` in the outline does it too) |
| `Ctrl-W` · `Ctrl-E` *(in find)* | tick or untick *whole words only* · *same capitals* (`Alt-W` / `Alt-C` too) |
| `Ctrl-Z` `Ctrl-Y` | undo · redo (`Ctrl-Shift-Z` too, where the terminal can send it) |
| `Ctrl-X` `Ctrl-C` | cut · copy the selection |
| `Ctrl-V` `Ctrl-A` | paste, into the page or any box you're typing in (one step to undo) · select the whole scene |
| `Ctrl-I` `Ctrl-B` | italics · bold on the selected words, or the word at the cursor; again takes it off (*Esc › Write* has both, for terminals that send `Ctrl-I` as `Tab`) |
| `Ctrl-←` `Ctrl-→` | move by word (`Alt` works too, and `Option` on a Mac) · `Ctrl-↑` `Ctrl-↓` by paragraph |
| `Ctrl-Home` `Ctrl-End` | the top · the end of the scene |
| `Shift` with a move key | select as you go: the arrows, `Home`, `End`, `PgUp`, `PgDn` |
| `Ctrl-Backspace` `Ctrl-Delete` | delete the word before · after the cursor |
| `←` `→` `Home` `End` `Delete` *(in a text field)* | edit names, the synopsis, POV, author details, book paths, the header keyword or a search in Find anything or Find and replace |
| `Ctrl-O` | open the link or name under the cursor beside the scene. Use a path from the book folder when two notes share a name. Press again to put the note away |
| `v` *(in the outline)* | show the selected scene beside, read-only: `Esc` closes it, `Enter` writes in it |
| `Ctrl-D` | focus mode: just the prose; again to leave |
| `Ctrl-T` | notes to yourself: every `%% note %%` and TK in the book; type to filter, `Enter` to go there |
| `F8` | spelling suggestions for this word, or the next misspelling |
| `Ctrl-S` | save now: autosave already does, two seconds after you stop typing |
| `Ctrl-Q` · `q` in the outline | quit, saving everything first |
| `F2` `F3` | start or pause the timer · reset |
| `F9` *(on the desk)* · `t` *(in the outline)* | themes |
| `←` `→` | in the timer's pane: switch between the timer and the visualizer |
| `F4` `F5` `F6` | previous · play-pause · next (with music on) |
| *(music pane)* | the player's keys: `[` `]` track · `space` pause · `←` `→` seek · `r` repeat · `s` shuffle · `+` `-` volume · `l` like · `Enter` the player |
| `F7` | the music player: queue, your playlists, search, and every control (also in the menu, or `Enter` on the music pane) |

## Writing

- **Focus mode** (`Ctrl-D`) hides everything but the prose: centred, no
  frame, one quiet row at the bottom. `Esc` still opens the menu.
- **A readable line.** Prose wraps at 72 columns, centred in the pane.
  *Line width* in the menu's Settings cycles 60 / 72 / 80 / 100 / full. In
  focus mode the line you're writing stays mid-screen (*Keep the line in the
  middle*, or typewriter scrolling); elsewhere you're never drafting on the
  bottom row.
- **Notes that never reach the book.** `%% like this %%` (Obsidian's comment
  syntax, across lines if you like) and `TK` are dimmed as you write, left out
  of every word count, compile and export, and kept on disk exactly as typed.
  `Ctrl-T` lists them all.
- **Sprints and targets.** *Start a sprint…* sets a word goal and minutes and
  starts the timer; the bottom row counts `sprint 212/500 · 14:32`. A scene's
  `target:` shows as progress in the editor's title.
- **Read aloud.** *Esc › Write › Read aloud* reads the scene out loud
  from where you are, highlighting each sentence, because hearing prose catches
  what the eye skips. `Space` pauses, `←` `→` skip, `Esc` stops. It uses a
  natural [Piper](https://github.com/OHF-Voice/piper1-gpl) voice if you have
  one, or your computer's own (the Mac and Windows voices, Speech Dispatcher or
  eSpeak on Linux). `-` and `+` make it slower or faster while it reads, and
  it remembers. Nothing leaves your computer.
- **Goals.** *Esc › Goals & progress › Goals…* sets how long the book should be, a day
  to be done by if there is one ("March 1", "12 weeks"), and what that makes a
  day. Or start from a novel, a short story, or a month of drafting.
- **Progress.** Click the word count at the bottom left (or *Esc › Goals &
  progress › Progress…*) for your words each week, how long each chapter is, your
  pace lately, and roughly when you'll reach your goal. It's there to cheer you
  on: no streaks, no days in a row, and a quiet week is just a short bar.
- **Revision passes.** *Next scene still in draft* walks the book by status;
  *Show repeated words* lights a word used again within forty words.
- **Details.** `i` on a scene in the outline sets its status, POV, synopsis
  and word target, and whether it goes in exports. On a note it sets the other
  names it's known by. It's all kept in the scene's frontmatter, the same lines
  you could write by hand.
- **Moving, selecting, italics.** `Ctrl-←` `Ctrl-→` go a word at a time,
  `Ctrl-↑` `Ctrl-↓` a paragraph, `Ctrl-Home` `Ctrl-End` to the top or end of
  the scene, and `Shift` with any move key selects as it goes. Double-click
  picks a word and a third click the paragraph. `Ctrl-I` and `Ctrl-B` put on
  italics and bold.
- **Edit a search in place.** In Find anything or Find and replace, use
  `←` and `→` to fix a word. Long searches scroll to keep the caret in view.
- **A scene beside** (`v` in the outline): another scene, read-only, next to the
  one you're writing, for continuity.

<p align="center"><img src="assets/screenshots/progress.png" alt="The Progress page in Dracula: words today and this week, the pace lately, the day it all adds up to, each week as a bar and how long each chapter is" width="100%"></p>

<p align="center"><img src="assets/screenshots/focus.png" alt="Focus mode in Kanagawa: just the prose, centred" width="100%"></p>

## Nothing is lost

- **Changes made elsewhere are never overwritten.** Grimoire looks at the book
  on disk every couple of seconds. An edit from Obsidian, a sync app or the
  phone is taken in; if you had unsaved words in that scene too, they're kept
  beside it as *Scene (from this-computer, date)* (a parked copy), and neither
  version is lost. Scenes added, moved or deleted elsewhere show up by
  themselves. A file that isn't UTF-8 opens read-only and is never rewritten.

- **Autosave.** Grimoire tries to save two seconds after you stop typing,
  or after twenty seconds of continuous writing. Every write goes through a temporary
  file, so a crash mid-save can't tear a scene in half. Closing the terminal
  window, logging out or `kill` saves first; so does quitting.
- **Recovery.** If a save fails (a full disk, a file another program has
  locked), Grimoire tries to keep your draft in `.grimoire/recovery/`. The
  next launch offers recovered drafts beside the saved version. If the book's
  folder goes away while you write (a USB stick, a network drive), your words
  are kept on this computer until it's back. If they can't be kept anywhere,
  Quit keeps the desk open so you can copy them.
- **Undo.** A word at a time, per scene, kept when you switch scenes. Typing
  over a selection replaces it; a paste is one step; a replace across the
  whole book is one step too.
- **The Trash.** Deleting asks first and moves things to the Trash section.
  `u` puts one back where it was, and `d` on the Trash itself empties it, after
  one question.
- **Moves can't strand anything.** A move that can't finish (a locked folder,
  a sync app holding a file) puts everything back, and anything a crash left
  mid-move reappears when the book opens.
- **History.** Every scene keeps dated copies as you work (at most every five
  minutes, plus how it was before today's first change and before anything
  drastic), in `.grimoire/history/`, as plain Markdown. `H` lists them with a
  word diff against now and restores any version (itself undoable).

<p align="center"><img src="assets/screenshots/history.png" alt="A scene and its history in Night Owl: the kept versions with their times at the left, and at the right what is new since the picked one" width="100%"></p>

## Finding and shaping

- **Find and replace** in a scene or across the book, grouped by part and
  chapter, with a preview before anything is replaced across scenes (each
  scene's previous version goes to its history first). Whole words with the
  same capitals unless you untick a box (`Ctrl-W`, `Ctrl-E`). In the whole-book
  search, `Enter` in the replace box changes only the highlighted match and
  moves on, and `Ctrl-R` replaces all of them, after asking. Going to a match
  keeps the search: `Ctrl-F` twice (or `/` in the outline) comes back to the
  same list and row.
- **Name drift** (*Esc › Revise › Check names…*): spellings one or two letters away
  from a name in your notebook (*Kaelan* where the Characters note says
  *Kaelen*), with where they are, fixed in one go.
- **Spellcheck** underlines misspellings from a bundled dictionary in
  American, British, Canadian or Australian English (*Esc › Settings ›
  Spelling* steps through them, and it's remembered) and never flags your
  notebook's names. Click an underlined word, or right-click
  it, for suggestions right there, or to ignore it: until you close Grimoire,
  always in this book, or always in every book
  (`~/.config/grimoire/dictionary.txt`). Words you add go in `dictionary.txt` at
  the book's root. *Esc › Settings › Check spelling* turns it off. Taught it a word by
  mistake? *Esc › Settings › Words spellcheck was taught…* lists them all,
  and `d` takes one back.
- **Moving** a scene or folder renames only the files whose number changes,
  and updates links that point to those files. When you rename a note,
  links by path or unique name follow it. If a name matches two notes,
  Grimoire keeps the link as written and tells you which file to check.
- **Template Sheets** are blank forms (a character sketch, a setting sketch).
  `f` on one in the outline starts a new note in Characters or Places as a
  copy of it, ready to fill in.
- **The corkboard** (`b`) shows a part, or the whole book, as index cards
  chapter by chapter: what happens, how far along it is, words against target,
  and whose point of view (each character in their own colour). `p` lights one
  person's scenes; `s`, `e` and `v` write on the card, changing only that line
  of the scene's frontmatter. `n` adds a card, `r` renames one, `d` sends one
  to the Trash, and `<` `>` move a card to try a scene somewhere else. `c` adds
  a chapter and its first scene without leaving the board. `Ctrl-Z` takes any
  of it back, one step at a time.

<p align="center"><img src="assets/screenshots/board.png" alt="The corkboard in Everforest: the scenes of an act as cards, chapter by chapter, each with what happens in it, how far along it is and who sees it" width="100%"></p>

<p align="center"><img src="assets/screenshots/spelling.png" alt="Clicking a misspelt word in Rosé Pine: fixes under the word, and three ways to ignore it" width="100%"></p>

## The notebook and the prose

Names from your notebook (note titles, their `aliases:`, the distinctive
words of a longer title) show in the accent colour as you write. `Ctrl-O` on
one opens that note beside the scene, with **Appears in**: every scene that
mentions it. Nothing extra is stored; it's all read from the files.

## Readers, and other computers

- **Export** (*Esc › Export › Export for readers…*): a Word document in standard manuscript
  format, the same pages as a PDF, a print-ready paperback, an EPUB for
  phones and e-readers, and Markdown: the whole book, chosen parts, or the
  sample an agent asked for (the first N chapters, chapters X–Y, or the first
  N words), into `exports/`. Also `grimoire export [--docx] [--pdf]
  [--paperback [--trim 6x9]] [--epub] [--md] [--parts 1,3]
  [--chapters 1-3 | --words 10000]`. When an export finishes, `o` opens its
  folder. Sample files have their own names. An unreadable chapter stops the export.

<p align="center"><img src="assets/screenshots/export.png" alt="The export box: what to make (a Word document, a PDF, a paperback, an ebook, Markdown), what goes in, and how it looks" width="100%"></p>

### Compiling for submission

Export compiles a submission manuscript in William Shunn's modern standard
manuscript format by default:

<p align="center"><img src="assets/screenshots/manuscript.png" alt="The first three pages of a compiled manuscript: a title page with the contact block and word count, Part One and Chapter One on the opening page, and a page with a centred # scene break" width="100%"></p>

- **The title page**: your contact block top left, single-spaced (legal name,
  address, phone, email, and an agent if you have one: *Author details…* in
  the export box, or in *Esc › Export*), "about 82,000 words" top right
  (rounded to the nearest 100 for a story, 500 for a novella, 1,000 for a
  novel), the title halfway down as you typed it, and your byline under it.
- **Every page after it**: Times New Roman 12, double-spaced, one-inch
  margins, half-inch first-line indents, no space between paragraphs, ragged
  right, and `Surname / KEYWORD / page` top right, numbered from 1 on the
  first page of text.
- **Chapters** open on a new page a third of the way down; a part shares its
  first chapter's page (the part a third down, the chapter halfway). A
  Prologue, Epilogue or Interlude keeps its own heading and takes no number.
  Scene breaks are a centred `#`, and the manuscript ends with END.
- **Book typography** is done for you: curly quotes and apostrophes (’tis,
  ’90s), `--` to an em dash, `...` to an ellipsis, in every format, never
  on disk.
- **Nothing half-finished goes out quietly**: empty scenes and chapters are
  left out (no blank pages from a template), `%% notes %%` are removed, and a
  `TK` stays visible: export lists every one before it writes anything.
- **Files** are named the way agents ask: `Surname_Title_Manuscript.docx`,
  plus the sample (`…_Chapters-1-3`).

*Manuscript look…* changes the rest, saved in `novel.toml` under
`[manuscript]`: Modern (Times New Roman) or Classic (Courier, with
underlines for italics and typewriter quotes: "Shunn Classic"), US Letter or
A4 (UK and European agents), double or 1.5 spacing, chapter headings
(*Chapter One*, *CHAPTER ONE*, *Chapter 1*, *1*, or the chapter's title),
first paragraphs indented or flush, END / THE END / nothing, the header's
keyword, and whether a spaced hyphen becomes an em dash (US) or a spaced en
dash (UK). Always follow an agent's own guidelines where they differ.

**PDF** comes from LibreOffice (free), which converts the Word file page for
page. Grimoire finds it on your PATH, in the usual install places, or as the
Flatpak (`flatpak install flathub org.libreoffice.LibreOffice`). Without it,
the export box says so and writes everything else. If you request a PDF on the command line, a failed conversion returns an error status and keeps the Word file.

### The reader editions

Every edition is compiled the same way as the manuscript (empty chapters
left out, the same typography, TKs kept and warned about, a Prologue under
its own name) and laid out for its readers:

- **Paperback** (*Paperback* in the export box, `←` `→` for the page size, or
  `grimoire export --paperback --trim 6x9`): a print-ready interior, a DOCX
  for Word plus a PDF when LibreOffice is installed. Trim 5×8, 5.25×8,
  5.5×8.5 or 6×9, mirrored margins with KDP's gutter for the page count,
  running heads (author on the left page, title on the right, none on chapter
  openers), each chapter on a right-hand page a third of the way down with a
  small-caps lead-in or a drop cap, justified and hyphenated text, a centred
  ornament between scenes. *Paperback look…* sets the page size, font, text
  size, ornament and drop caps, kept in `[paperback]` in `novel.toml`; its
  front matter comes from `front-matter/Paperback`
  (or a title and copyright page are made for it).
- **EPUB**: *Ebook details…* takes the cover (type where the picture is, or drop
  it on the window; a `cover.jpg` in the book's folder does too) and what a shop
  asks about the book: description, subjects, series and number, publisher,
  ISBN, publication date, rights and language, kept in `[ebook]` in
  `novel.toml`. A contents page follows the front matter, as the Kindle store
  asks. It passes EPUBCheck.
- **Back matter** (Acknowledgements, About the Author, Also By) lives in its
  own section and goes after the story, by edition like the front matter:
  pages in `back-matter/Paperback` only in the paperback, in `back-matter/Ebook`
  only in the EPUB, and loose ones in both. New books start with the three,
  left out until they're written (`i` on a page puts it in).
- **Resume.** `.grimoire/resume.md` remembers the scene and paragraph you were
  at, so opening the book on any computer the folder reaches lands you there.
- **Writing sessions** (*Esc › Goals & progress › Writing sessions…*): turn on
  history for the book and each session is kept as a snapshot labelled like a diary line: *Tuesday evening ·
  Act Two · 1,240 words*, with what changed that session, and any scene can be
  brought back the way it was then. It's Git, kept on
  this machine outside the book folder (so a sync service can't damage it);
  connect a remote and sessions back themselves up in the background. Needs
  Git installed.

Vertical movement in the editor is **visual, not logical**: Down moves one
screen row inside a wrapped paragraph rather than jumping the whole paragraph,
which is the only behaviour that feels right for prose.

Grimoire accepts `Ctrl` or `Cmd`, and the bottom row labels whichever your
terminal can actually deliver. Cmd only reaches a terminal application through
the Kitty keyboard protocol: Ghostty, Kitty, WezTerm and foot support it,
Apple Terminal cannot send it at all. Ctrl always works.

<p align="center"><img src="assets/screenshots/paperback.png" alt="A spread from the 6×9 paperback: a left-hand page with the author's running head facing the Chapter Two opener with its small-caps lead-in" width="100%"></p>

## Keeping a book in Dropbox, Google Drive, pCloud or Box

A book is a folder, so any sync service carries it (OneDrive and iCloud
Drive too). What Grimoire does about the ways syncing goes wrong:

- **Two devices change one scene.** Nothing is written over. Grimoire checks
  the file before every save; if it changed elsewhere, the other version stays
  the scene and this one is kept beside it as a *parked copy*. The copies a
  sync service makes itself are recognised too: they're parked, never
  counted or exported twice, and *Settle conflicts…* shows the two side by
  side to keep one, the other or both.

<p align="center"><img src="assets/screenshots/conflicts.png" alt="Settling a Dropbox conflict copy: the scene on the left, the copy on the right, and the choice to take the copy, keep the scene, or keep both" width="100%"></p>
- **A file isn't here yet** (online-only, still downloading, offline). It
  shows as offline and is never saved over; Grimoire tries again later.
- **A file blinks** while a service replaces it. A scene that vanishes for a
  moment isn't treated as deleted.
- **Names.** Everything Grimoire names is safe on every service and system:
  no `? : * " < > |`, no names Windows reserves, nothing too long, and never
  two names that differ only in capitals or accents (`Wren.md` and `wren.md`
  are one file on a Mac, on Windows and in Box). Two such files already in a
  folder are both shown, marked *name clash*, for you to rename.
- **Writing-session history** stays on each machine, outside the book. An
  older book with `.git` inside a synced folder is told once, and *Move
  writing history out…* moves it.

Advice: keep the book folder available offline ("Always keep on this
device" / "Make available offline"); don't put one book in two sync services
at once; and let a service finish syncing before opening the book on another
device.

What each service calls its conflict copies (Grimoire recognises them all):

| Service | Conflict copy |
|---|---|
| Dropbox | `Scene (Ann's conflicted copy 2026-09-25).md` |
| Google Drive | `Scene (1).md`: only a copy when `Scene.md` is beside it |
| pCloud | `Scene (conflicted).md`, `Scene [conflicted].md` |
| Box | `Scene (1).md`, `Scene (ann@example.com).md` |
| OneDrive | `Scene-LAPTOP.md` |
| iCloud Drive | `Scene 2.md` |
| Grimoire itself | `Scene (from laptop, 2026-09-25 14-02).md` |

## Themes

`F9` with the desk in focus, or `t` from the outline. Nineteen presets: Grimoire, Gruvbox
Dark, Nord, Dracula, Solarized Dark, Catppuccin Mocha, Tokyo Night,
Everforest, **Lost Forest**, Rosé Pine, One Dark, Monokai, Kanagawa, Ayu
Mirage, Night Owl, Material Palenight, Synthwave '84, GitHub Dark and
**Rainbow**, each row showing a strip of its colours, and `j`/`k` **previews
each one live** as you move, so you pick by looking rather than by name.
`Enter` keeps it, `Esc` puts back what you had. Grimoire draws on your
terminal's own background and asks what colour that is, so every theme reads
on a white window as well as a black one.

**Pick one to see the whole desk in it**, or switch
[the website](https://grimoiretui.com/#themes) itself, with `t`:

<details><summary><img src="assets/readme/swatches/grimoire.svg" height="14" alt=""> <b>Grimoire</b></summary>
<p><img src="site/public/shots/themes/grimoire.webp" alt="The desk in Grimoire" width="100%"></p>
</details>
<details><summary><img src="assets/readme/swatches/gruvbox-dark.svg" height="14" alt=""> <b>Gruvbox Dark</b></summary>
<p><img src="site/public/shots/themes/gruvbox-dark.webp" alt="The desk in Gruvbox Dark" width="100%"></p>
</details>
<details><summary><img src="assets/readme/swatches/nord.svg" height="14" alt=""> <b>Nord</b></summary>
<p><img src="site/public/shots/themes/nord.webp" alt="The desk in Nord" width="100%"></p>
</details>
<details><summary><img src="assets/readme/swatches/dracula.svg" height="14" alt=""> <b>Dracula</b></summary>
<p><img src="site/public/shots/themes/dracula.webp" alt="The desk in Dracula" width="100%"></p>
</details>
<details><summary><img src="assets/readme/swatches/solarized-dark.svg" height="14" alt=""> <b>Solarized Dark</b></summary>
<p><img src="site/public/shots/themes/solarized-dark.webp" alt="The desk in Solarized Dark" width="100%"></p>
</details>
<details><summary><img src="assets/readme/swatches/catppuccin-mocha.svg" height="14" alt=""> <b>Catppuccin Mocha</b></summary>
<p><img src="site/public/shots/themes/catppuccin-mocha.webp" alt="The desk in Catppuccin Mocha" width="100%"></p>
</details>
<details><summary><img src="assets/readme/swatches/tokyo-night.svg" height="14" alt=""> <b>Tokyo Night</b></summary>
<p><img src="site/public/shots/themes/tokyo-night.webp" alt="The desk in Tokyo Night" width="100%"></p>
</details>
<details><summary><img src="assets/readme/swatches/everforest.svg" height="14" alt=""> <b>Everforest</b></summary>
<p><img src="site/public/shots/themes/everforest.webp" alt="The desk in Everforest" width="100%"></p>
</details>
<details><summary><img src="assets/readme/swatches/lost-forest.svg" height="14" alt=""> <b>Lost Forest</b></summary>
<p><img src="site/public/shots/themes/lost-forest.webp" alt="The desk in Lost Forest" width="100%"></p>
</details>
<details><summary><img src="assets/readme/swatches/rose-pine.svg" height="14" alt=""> <b>Rosé Pine</b></summary>
<p><img src="site/public/shots/themes/rose-pine.webp" alt="The desk in Rosé Pine" width="100%"></p>
</details>
<details><summary><img src="assets/readme/swatches/one-dark.svg" height="14" alt=""> <b>One Dark</b></summary>
<p><img src="site/public/shots/themes/one-dark.webp" alt="The desk in One Dark" width="100%"></p>
</details>
<details><summary><img src="assets/readme/swatches/monokai.svg" height="14" alt=""> <b>Monokai</b></summary>
<p><img src="site/public/shots/themes/monokai.webp" alt="The desk in Monokai" width="100%"></p>
</details>
<details><summary><img src="assets/readme/swatches/kanagawa.svg" height="14" alt=""> <b>Kanagawa</b></summary>
<p><img src="site/public/shots/themes/kanagawa.webp" alt="The desk in Kanagawa" width="100%"></p>
</details>
<details><summary><img src="assets/readme/swatches/ayu-mirage.svg" height="14" alt=""> <b>Ayu Mirage</b></summary>
<p><img src="site/public/shots/themes/ayu-mirage.webp" alt="The desk in Ayu Mirage" width="100%"></p>
</details>
<details><summary><img src="assets/readme/swatches/night-owl.svg" height="14" alt=""> <b>Night Owl</b></summary>
<p><img src="site/public/shots/themes/night-owl.webp" alt="The desk in Night Owl" width="100%"></p>
</details>
<details><summary><img src="assets/readme/swatches/material-palenight.svg" height="14" alt=""> <b>Material Palenight</b></summary>
<p><img src="site/public/shots/themes/material-palenight.webp" alt="The desk in Material Palenight" width="100%"></p>
</details>
<details><summary><img src="assets/readme/swatches/synthwave-84.svg" height="14" alt=""> <b>Synthwave '84</b></summary>
<p><img src="site/public/shots/themes/synthwave-84.webp" alt="The desk in Synthwave '84" width="100%"></p>
</details>
<details><summary><img src="assets/readme/swatches/github-dark.svg" height="14" alt=""> <b>GitHub Dark</b></summary>
<p><img src="site/public/shots/themes/github-dark.webp" alt="The desk in GitHub Dark" width="100%"></p>
</details>
<details><summary><img src="assets/readme/swatches/rainbow.svg" height="14" alt=""> <b>Rainbow</b></summary>
<p><img src="site/public/shots/themes/rainbow.webp" alt="The desk in Rainbow" width="100%"></p>
</details>

<p align="center"><img src="assets/screenshots/rainbow.png" alt="The Rainbow theme: every accent a drifting spectrum, and a rainbow over the timer's hills" width="100%"></p>

**Rainbow** isn't a flat palette. Everything the others draw in their accent
(the focused border, titles, the progress bar, the word count) is painted as a
diagonal sweep of the spectrum that flows round the wheel once every
twelve seconds; the visualizer's bars climb from red to violet; and its timer is a
rainbow over the hills.

Lost Forest is the one written for this app rather than borrowed. It is
green-led on purpose: `accent` drives focused borders, pane titles, the
open-scene marker and the progress bar, so a cyan accent would make the whole
interface read cyan. Cyan is kept for the two places it stays rare: the
break-time moon and the flowers, with a warm rust for warnings, since an
all-green palette otherwise hides its own alerts.

The last entry is **Custom…**, which opens a swatch editor: twelve named roles
(accent, text, dim, border, selection, warning, then the six the forest uses),
each showing its colour block and hex. Type six hex digits and it applies the
moment the sixth lands. It starts from whichever theme you were previewing, so
you can pick the closest preset and adjust from there.

Below the swatches, **Custom mixes and matches**: *timer scene* and *visualizer*
each borrow any preset's: Kanagawa's great wave with Synthwave '84's neon
grid, say, cycled with `←` `→` and previewed in the pane under the outline
as you go. Entering Custom from a preset starts from that preset's world and look.

<p align="center"><img src="assets/screenshots/custom.png" alt="Your own theme: twelve colours, each with what it is for, then Kanagawa's timer scene and Synthwave '84's visualizer" width="100%"></p>

Saved to `~/.config/grimoire/theme.toml`. Presets store only their name, so
they follow any future refinements; Custom stores every swatch.

## Mouse

It's a TUI, but the mouse works. Click a chapter to fold it, a scene to open
it, anywhere in the prose to put the caret there. Click the little world under
the outline to start the timer, or the music pane to play and pause. The wheel scrolls whichever
pane is under the pointer without stealing focus. Double-click picks a word,
a third click the paragraph. Every box takes clicks: its rows, the keys named
along its bottom edge, and the `×` in its corner. A right-click on a row in the
outline opens the menu's *Outline* group for that row.

**Drag to select.** Click and drag in the prose to select across lines;
`Ctrl-C` copies it (via `pbcopy`, `wl-copy`, `xclip` or `xsel`, whichever the
machine has). Typing over a selection replaces it, `Backspace` or `Delete` removes it, and
`Esc` lets go of it. `Ctrl-Z` takes any of that back.

Mouse capture does suppress the terminal's *own* drag-to-select. Grimoire's is
the replacement inside the prose pane; hold `Shift` while dragging if you want
the terminal's version anywhere else.

## The timer

Below the outline is a small world, and the world is the timer: a Pomodoro
timer, twenty-five minutes of writing and then five of rest.

<p align="center"><img src="assets/screenshots/pomodoros.png" alt="Every theme's timer, in the middle of a session" width="100%"></p>

The sun's **position is the clock**. `F2` starts it; it crosses the sky over a
twenty-five minute writing session, so you read the time remaining off the
light instead of watching a number count down, and the ground beneath fills
in behind it. Paused, the sun waits, dimmed. Break time is night: the moon
rises and the world's night things come out.

**Every theme has its own world.** Lost Forest's glade and its rabbits (above,
and for any custom palette); a wizard's tower for Grimoire, its windows lit at
night; an autumn farm with a turning windmill for Gruvbox; snowy peaks and the
aurora for Nord; a castle and its bats for Dracula; a lighthouse sweeping the
sea for Solarized; two cats on a fence for Catppuccin; a skyline and its night
train for Tokyo Night; a lake in the woods for Everforest; a blossom tree and a
stone lantern for Rosé Pine; a ringed planet for One Dark; the desert for
Monokai; the great wave for Kanagawa; hot-air balloons for Ayu Mirage; an owl,
asleep until dark, for Night Owl; a reef for Palenight; a neon horizon for
Synthwave '84, where the striped sun itself is the clock; a campsite for GitHub
Dark; and a rainbow of fine ribbons standing in two clouds for Rainbow. All of them move slowly, if at
all. This sits beside someone writing.

`←`/`→` switches the pane to the **visualizer**, which listens to whatever the
computer is playing: on a Mac (macOS 14.6+, once your terminal is allowed
under *Privacy & Security › Screen & System Audio Recording › System Audio
Recording Only*), and on Linux through PipeWire's `pw-record` or PulseAudio's
`parec` (set `GRIMOIRE_MONITOR=<sink>` to hear an output other than the
default). It too is drawn in each theme's own style: meter segments for
Gruvbox, pastel beads for Catppuccin, dotted frost over snowdrifts for Nord, a
neon skyline for Tokyo Night, a rolling wave for Kanagawa, a synthwave grid, a
mirrored prism for Rainbow, and it always names the song that's playing, in
its title or written along the bottom, cut to fit.

<p align="center"><img src="assets/screenshots/visualizers.png" alt="Every theme's visualizer, playing" width="100%"></p>

## Music

Music is **off until you turn it on**: *Esc › Settings › Music*. Setting a source
up turns it on too. Four sources, chosen in *Esc › Settings › Music source…*
and remembered.

| Source | How it works | Setup |
|---|---|---|
| **YouTube Music** | drives [th-ch/youtube-music](https://github.com/th-ch/youtube-music)'s API Server | `grimoire music-setup youtube-music` |
| **Spotify** | drives the desktop app: AppleScript on macOS, MPRIS on Linux (not Windows yet) | nothing to do |
| **Jellyfin** | **Grimoire plays it**: your files, your server | `grimoire music-setup jellyfin` |
| **Plex** | **Grimoire plays it**: your files, your server | `grimoire music-setup plex` |

### The player

`F7` opens it from anywhere. The top shows what's playing with a real progress
bar; below it are three tabs, switched with `Tab`:

- **Queue**: everything queued, following the playing track. `↑↓` to browse,
  `Enter` to jump to any song.
- **Playlists**: your YouTube Music library. `Enter` replaces the queue with a
  playlist and starts it; `a` queues the whole thing after the current song.
  `/` searches every public playlist on YouTube Music; `Esc` brings yours back.
- **Search**: `/`, type, `Enter`. `Enter` on a result plays it now; `a` plays
  it next. Songs and videos only.

Everywhere in the player, and on the music pane when it has focus: `space`
pause · `←` `→` seek 10 s · `[` `]` previous / next · `s` shuffle · `r` repeat ·
`+` `-` volume · `l` like · `Esc` close. The player shows repeat, shuffle,
volume and like under the progress bar, the pane shows `↻` (repeat all), `↻1`,
`⇄` and `♥` beside the time, and each key says what it did: "repeat: one",
"volume 70", or why the player refused it.

How playlists work, since the API Server has no "play playlist" call: Grimoire
reads the songs from YouTube Music's public web listing, so the playlist has
to be public or unlisted, and a private one tells you so. It then queues them in
the app one at a time, first song first so the music starts straight away.
Playlists past 300 songs are cut there. Queue browsing also works for Jellyfin
and Plex; Spotify gets the controls but doesn't share its queue.

The split matters. There is no official YouTube Music API, and anything that
extracts stream URLs both violates the terms and side-steps the subscription
you already pay for, so for YouTube Music and Spotify, Grimoire never touches
audio. It presses buttons on a player you already run.

Jellyfin and Plex are the opposite case: your own files on your own hardware,
no terms to violate and no subscription to bypass. So Grimoire plays those
itself and nothing else has to be running.

**Spotify needs no setup at all.** Its Web API would mean OAuth, a registered
application and a refresh-token dance for the privilege of pressing pause. Both
platforms already expose the running player locally, so there is nothing to
sign into and no token to store. On Linux it wants `playerctl`. Windows has
no equivalent Grimoire can use yet, so Spotify is macOS and Linux only.

**YouTube Music setup** installs the app for you on all three. On macOS and
Linux it asks whether the machine is x86 or ARM (Enter takes what it detects);
on Windows the installer picks the right build itself, so it doesn't ask.

**Jellyfin** signs in with the same username and password you use for the web
UI: no hunting through the dashboard for an API key. **Plex** needs an
`X-Plex-Token`, and the setup flow tells you where to find it.

Audio playback is a default cargo feature. On Linux it needs ALSA headers
(`libasound2-dev`); build with `--no-default-features` to drop it and keep the
remote-control sources.

## Status

Grimoire 0.10.0 includes the features described here. See the [changelog](CHANGELOG.md) for the changes in each release.

Limits: spellcheck is English only, and Spotify isn't supported on Windows.

## Development

```sh
cargo build --release
cargo test --workspace   # the book on disk, the desk frame by frame, every theme's world
cargo install --path .
```

One rule above the rest: **what the app can do, the help says.** A change a
writer can see updates `assets/help/` in the same commit, and tests hold the
line (every menu row, every `Ctrl-K` action, every key and every command
must be in the help). [`CLAUDE.md`](CLAUDE.md) has which topic covers what.

```
crates/grimoire-core/  the book on disk: project, editor, history, export, search, sync
crates/grimoire-app/   services for the phone app over the same core
apps/mobile/           the Android app (Tauri)
src/main.rs            entry, event loop, key and mouse routing
src/app.rs             state, focus, per-pane input; src/app/overlays/ one file per dialog
src/ui.rs              rendering
src/scene.rs           the timer; src/scenery.rs every theme's world
src/visualizer.rs      audio capture and the analyser; src/viz_view.rs every theme's look
src/theme.rs           presets, custom palette, load/save
src/music/             one file per music source, plus setup
site/                  the landing page
```

The pictures and the film in this README, and on the site, are drawn by
Grimoire itself, from its example book, then painted:

```sh
# The frames, and ~/shots-book: a copy of the example with a contact block.
GRIMOIRE_SHOTS=/tmp/frames.json GRIMOIRE_DEMO=/tmp/demo.json \
  GRIMOIRE_SHOTS_BOOK=~/shots-book cargo test --locked shots -- --ignored
grimoire export ~/shots-book --docx --pdf --paperback   # PDFs need LibreOffice
# Painted into a folder of their own, then put in their places.
python3 tools/screenshots.py /tmp/frames.json /tmp/painted ~/shots-book/exports
python3 tools/themes_film.py /tmp/painted /tmp/painted/themes.webp
python3 tools/demo.py /tmp/demo.json /tmp/painted/demo
python3 tools/place_pictures.py /tmp/painted
```

Pillow and fontTools paint the frames; `pdftoppm` renders the manuscript and
paperback pages.

### Releasing

Bump `version` in `Cargo.toml`, add a matching section to `CHANGELOG.md`,
commit, then tag and push the tag:

```sh
git tag vX.Y.Z && git push origin vX.Y.Z
```

The **Release** workflow ([dist](https://github.com/axodotdev/cargo-dist))
builds every platform and publishes the GitHub release with both installers;
**installer-check** then installs it with the one-liners on Windows, macOS and
Linux and runs it. Nothing is published unless every build succeeds.
**packages** builds the `.deb` and `.rpm` for x86-64 and ARM, attaches them to
the release, and installs each on a clean Debian, Ubuntu and Fedora to run it.
Then `tools/winget.py <version>` sends the release to winget.

Issues and pull requests welcome.

<img src="assets/readme/rule.svg" width="100%" alt="">

## Teaching with Grimoire

**[A Week with Grimoire](https://grimoiretui.com/learn/)** is a free, five-day
curriculum that takes a class from "what's a terminal?" to a finished short
story in a real manuscript. It comes in two parts:

- **[The teacher guide](https://grimoiretui.com/learn/teacher/)**: setup before
  the week, then a minute-by-minute plan for each day, what to say and demo,
  what tends to go wrong, ways to support and stretch, exit tickets with
  answers, and a rubric.
- **[The student workbook](https://grimoiretui.com/learn/student/)**: a handout
  for every day, a key card, a story planner, scene cards and an author's
  certificate.

Every page prints neatly as a handout. It's free to use, print, copy and adapt
for your classes, commercial use included, as long as the credit stays. You
never have to pay for it; if it helps your students, a donation is appreciated.

## Support Grimoire

Grimoire is free, and a donation is never required. It's always appreciated,
though, and it all goes toward Grimoire's development.

<a href="https://ko-fi.com/F2F21E0DK0"><img height="36" style="border:0px;height:36px;" src="https://storage.ko-fi.com/cdn/kofi6.png?v=6" alt="Buy Me a Coffee at ko-fi.com"></a>

The same is in the app: *Esc › Help › Donate…*, or `d` in *About Grimoire…*.

Another way to help: Grimoire comes from [Catfinity Studios](https://catfinity.com),
which also makes **[Catfinity](https://catfinity.com/catfinity/)**, a cozy idle
cat RPG. It's free on [iPhone](https://apps.apple.com/us/app/catfinity-idle-cat-rpg/id6793207198)
and [Android](https://play.google.com/store/apps/details?id=com.catfinity.game),
coming soon to [Steam](https://store.steampowered.com/app/5203940/),
and in the app, `c` in *About Grimoire…* takes you there.

## License

Grimoire is free and open source, under the [MIT License](LICENSE). Here's
what that means in plain words:

- **Use it for anything, commercial work included.** Write with it, sell what
  you write, use it at your day job, or build it into something you sell. All
  of that is welcome.
- **Credit is required.** If you share Grimoire, or ship something built on its
  code, keep its copyright notice and license with it, so folks can see where
  it came from.
- **Your books are yours.** Everything you write in Grimoire belongs to you,
  and it never has to mention Grimoire.
- **A donation is appreciated, never required.** If Grimoire has helped you
  and you'd like to give something back, there's [Ko-fi](https://ko-fi.com/F2F21E0DK0).
  It all goes toward Grimoire's development.

The same is in the app: `l` in *About Grimoire…*, or `Ctrl-K` › *License*.

Copyright (c) 2026 Catfinity Studios LLC.
