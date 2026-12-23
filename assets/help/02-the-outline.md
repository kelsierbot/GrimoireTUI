# The outline

The outline is the book's folders and files, shown as a tree. Every change you make here is a change on disk: renaming a scene renames its file.

## Moving around

- `↑` `↓` or `j` `k` move, `PgUp` `PgDn` by the screenful, and `Home` and `End` go to the first and last row.
- `→` or `l` unfolds; on a scene it opens it. `←` or `h` folds, or jumps up to the folder above.
- `Enter` or `Space` folds and unfolds a folder, or opens a scene.

## Making things

- `n` a new **scene**, at the end of the chapter you're in. In *Characters* it makes a character, in *Places* a place, and in the other sections a note.
- `c` a new **chapter**, named for you ("Chapter Four"), at the end of the act you're in.
- `p` a new **act**, at the end of the manuscript. A book can be split into parts or books instead: you pick the word when you start one, and Grimoire uses it everywhere. (It's `part_label` in `novel.toml`, and any word will do.)
- `N` a new **folder** beside the one selected.

Each asks for a name, with a suggestion already filled in. Type to replace it, or press `Enter` to take it. To mend the name instead, `←` `→` `Home` and `End` move through it and `Delete` works too, as in every box you type in. Nothing is ever renumbered to make room: a new item goes at the end.

## Renaming and deleting

- `r` renames what's selected. The file is renamed to match, and keeps its number and place. A `[[link]]` that means this one alone goes with it, and the words you wrote stay on the page. If two share the name, the link stays as written and the desk names the file to check.
- `d` or `Delete` deletes it. Grimoire asks first, by name, and moves it to the **Trash** section at the bottom of the outline.
- Deleting something that is **already in the Trash** removes it for good. That one asks too.
- `d` on the **Trash** itself empties it, after one question. What was in it when you were asked goes for good. Anything that comes in while you decide, from another computer for example, stays in the Trash, and the desk says so.
- `u` on something in the Trash **restores** it: back to its old folder under its old name (*Esc › Outline › Restore from the Trash* too). For an item at the top of the Trash, a missing parent folder is made again. For a scene inside a trashed folder, a missing parent sends the scene to the top of its section. The outline selects it and shows its destination. One scene inside a deleted chapter can come back on its own: unfold the chapter in the Trash and press `u` on the scene.

## Details

`i` on a scene shows its **details** (*Esc › Outline › Scene details…* while you're writing it):

- **How far along**: idea, outline, draft, revised or done. `←` `→` change it, and so does a click on the word.
- **Point of view**: whose eyes the scene is seen through.
- **What happens**: the scene in a line. The corkboard shows it on the card.
- **Word goal**: how long you mean it to be. The page's title shows how far you are.
- **When you export**: *left out* keeps the scene in the book and out of every export and compile.

On a page that goes before or after the story (a title page, a dedication), `i` asks one thing: whether it *goes in* when you export, or is *left out*.

On a note in the notebook, `i` sets its **other names**, with commas between (*Kae, the Wren*). The notebook lights those up in your prose too.

`↑` `↓` (or a click) move between them, and the line under the one you're on says what it's for. `Enter` saves, and `Esc` leaves everything as it was. It's all kept at the top of the scene's own file (`status`, `pov`, `synopsis`, `target`, `compile`), the same lines you could write by hand.

## Moving things

- `K` and `J`, or `Alt-↑` and `Alt-↓`, move the selected scene or folder up and down (*Move up* and *Move down* in `Ctrl-K`). One press is one place. At the end of a chapter a scene crosses over: down, it becomes the first scene of the next chapter, and up, the last scene of the one before.
- You can also **drag** a row with the mouse, as far as you like. On a scene, it takes that scene's place. On a chapter, it becomes the first scene there, also when the chapter is closed. A chapter can be dropped on a part the same way. On the Trash, it asks first. The row it would go to is underlined, and where nothing is underlined it can't go. For a place further away, hold it at the top or bottom edge: the outline moves along under it.
- On a section heading (Characters, Places…), the same keys change the order of the sections.
- `[[links]]` in your notes follow a scene when it moves. So do its conflict copies, if it has any.

## Taking it back

`Ctrl-Z` in the outline undoes the last delete, rename, move, new item or change to a scene's details; `Ctrl-Y` redoes it. A deleted scene comes back out of the Trash to exactly where it was. A rename you take back leaves the file, its title and every link just as they were. It works on the corkboard too, and steps back through what you did, one thing at a time.

## Other keys here

- `H` the selected scene's **history**.
- `b` the **corkboard**.
- `v` shows the selected scene **beside** the one you're writing.
- `/` finds in the whole book.
- `t` or `F9` changes the theme.

Link updates stay inside the book and skip linked folders and files. If another writer changes a file during a rename, check its links. When another desk is moving a scene, wait for it to finish and try again. If only part of Trash can be emptied, the remaining scenes keep their original locations.

When the manuscript is empty, select Manuscript in the outline and press `n` to create its first scene.

The title of a part, a chapter or a scene stays exactly as you type it when you create, rename or import it, with its colons, question marks and quotation marks. If a folder has run out of numbers, give its files smaller number prefixes before creating or moving another scene there.
