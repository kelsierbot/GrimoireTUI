# Writing

Open a scene from the outline and press `Tab` (or click the page) to write in it.

## Moving

- The arrow keys move the cursor. `Up` and `Down` move one **line on the screen**, not one paragraph, so they behave the way you'd expect inside a long wrapped paragraph.
- `Home` and `End` go to the start and end of the line; `PgUp` and `PgDn` move a screenful.
- `Ctrl-←` and `Ctrl-→` move a **word** at a time (`Alt` works too, and `Option` on a Mac). `Ctrl-↑` and `Ctrl-↓` move a paragraph.
- `Ctrl-Home` and `Ctrl-End` go to the top and the end of the scene.
- `Ctrl-Backspace` deletes the word before the cursor, and `Ctrl-Delete` the word after it.
- Click anywhere in the prose to put the cursor there.

## Selecting, cutting and pasting

- **Drag** with the mouse to select. **Double-click** picks a word, and a third click picks the paragraph.
- Hold `Shift` with the arrows, `Home`, `End`, `PgUp` or `PgDn` to select as you go.
- Typing over a selection replaces it. `Backspace` or `Delete` removes it.
- `Esc` lets go of a selection. With nothing selected, `Esc` opens the menu.
- `Ctrl-C` copies the selection and `Ctrl-X` cuts it. `Ctrl-V` pastes (so does your terminal's own paste, `Ctrl-Shift-V` or `Cmd-V`); a paste is one step to undo, and so is a paste over words you had selected.
- `Ctrl-A` selects the whole scene (*Select the whole scene* in `Ctrl-K`).

## Italics and bold

- `Ctrl-I` puts **italics** on the selected words, or on the word the cursor is in. `Ctrl-I` again takes them off.
- `Ctrl-B` does the same with **bold**.
- Both are in *Esc › Write* too. Some terminals send `Ctrl-I` as `Tab`; the menu always works.

In the file, italics are `*stars*` and bold is `**double stars**`, the way Markdown writes them, and every export turns them into real italics and bold. Stars inside a word (`d**n`) stay as you typed them.

## Letters, poems and signs

Start a line with `>` and the finished book sets it in from both sides: a letter, a verse, the words on a door. Do the same on the next line and it stays a line of its own, right under the first. An empty line between two of them leaves a gap, as between two verses.

## Undo

`Ctrl-Z` undoes, a word at a time, and `Ctrl-Y` (or `Ctrl-Shift-Z`) redoes. Each scene keeps its own undo, even after you switch to another scene and back. A long chapter goes back as far as a short one: about two thousand steps. Anything older is still in *History*.

If another program changes a scene while you're away from it, that change is a step of its own when you come back. Undoing it leaves your own words alone.

If another program renames or moves the scene you have open, Grimoire follows it. If the scene is deleted there, the page closes. On an empty page letters go nowhere, and Grimoire says so: pick a scene in the outline and press `Enter`.

## Saving

A scene is saved two seconds after you stop typing. The bottom row shows `○ saving` while a change waits and a brief `✓ saved` once it's written. If a save ever fails, the words go to recovery and Grimoire keeps trying.

## Useful while writing

- `Ctrl-D` focus mode: just the prose.
- `Ctrl-T` every note and TK in the book.
- `F8` spelling suggestions, or click an underlined word.
- `Ctrl-O` on a name opens its note from the notebook.
- `Ctrl-F` finds in the scene.
- The page's title shows where you are, like `Chapter One / Scene Two`, and the scene's progress when it has a word target.

Alt-B and Alt-F move one word back and forward. Alt-D deletes the word ahead.
