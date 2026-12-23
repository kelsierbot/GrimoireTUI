# The notebook & names

The notebook is the book's sections for things that aren't the story: **Characters**, **Places**, **Notes** and **Research**. Each note is a Markdown file, like a scene.

## Starting from a form

**Template Sheets**, near the bottom of the outline, holds blank forms: a Character Sketch and a Setting Sketch. Highlight one and press `f`: you name the new note, and it opens in Characters or Places as a copy of the form, ready to fill in. The sheet itself stays blank for next time. Change a sheet, or add your own, and `f` copies that.

## Names light up

The title of every note in the notebook is a **name**: as you write, names appear in the accent colour. A note can have other names too, with `aliases:` in its frontmatter:

`aliases: [Kae, the Ferryman]`

## Opening a name's note

Put the cursor on a name and press `Ctrl-O` (*Open the note for the name under the cursor*, in `Ctrl-K`). Its note opens **beside** the scene, with **Appears in**: every scene that mentions it.

- `Tab` moves into the note. `↑` `↓` choose a scene from *Appears in* and `Enter` goes there.
- `o` opens the note itself to edit it.
- `PgDn` or `Space` scrolls.
- `Esc` (or `Ctrl-O` again) puts the note away.

## Names that drift

*Esc › Writing tools › Check names…* (or *Check names for near-miss spellings* in `Ctrl-K`) finds spellings one or two letters away from a name in your notebook ("Kaelan" where the note says "Kaelen"), with how often each one is there and which scenes it's in. Choose one with `↑` `↓` or a click. Then:

- `Enter` goes to the first place it's used.
- `f` changes it to the name in your notebook, everywhere in the manuscript at once.

Your notebook's names also teach the spellchecker, so they're never underlined.

Ctrl-O follows the link under the cursor. After the closing brackets it looks up the name at the cursor. Use a path from the book folder when two notes have the same name.

Rename a note and the links to it go along, whether they use its path, its file name, its title or a first name no other note has. A link by its title shows the new title; a nickname that's still in the note stays as you wrote it. When a word stops being one of the note's names, the link keeps that word on the page and finds the note by its place: `[[characters/01-Finch|Vess]]` shows you Vess and opens Finch.

The brackets are only for you. In the finished book, and when a scene is read aloud, a link is just its words.
