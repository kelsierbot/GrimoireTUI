# Find & replace

## In this scene

`Ctrl-F` (or *Esc › Writing tools › Find & replace…*, or *Find in this scene* in `Ctrl-K`) opens a find bar under the prose. Matches light up as you type.

- `Enter` or `↓` goes to the next match, `↑` to the one before.
- `Tab` moves to the **replace** box. `Enter` there replaces the current match; `Ctrl-R` replaces every match in the scene.
- `Esc` closes the bar.

## In the whole book

`Ctrl-F` a second time (or `/` in the outline, or *Esc › This book › Search the whole book…*) searches every scene and note, grouped by part and chapter.

- `↑` `↓` choose a match and `Enter` goes to it. The search waits for you: `Ctrl-F` twice (or `/` in the outline) comes back to the same list, on the same match. `Esc` in the list ends the search.
- `Tab` moves to the replace box. `Enter` there changes the highlighted match and leaves the rest, the same as in a scene, and the highlight moves on to the next one.
- `Ctrl-R` replaces every match across the book. It asks first: `y` to go ahead, anything else to cancel.

## Whole words and capitals

Find matches **whole words in their exact case** unless you say otherwise, so replacing "Ann" never touches "planned".

- `Ctrl-W` (or `Alt-W`) switches between whole words and inside words.
- `Ctrl-E` (or `Alt-C`) switches between exact case and any case.

The bar shows which is on.

## Undoing a replace

A replace across the whole book, of one match or all of them, is **one step**: `Ctrl-Z` puts every scene back (from the outline, or from the page if you haven't typed since). Each scene's previous version also goes to its history first.

Book-wide replace first keeps every changed scene in history. If a file cannot be saved, the desk counts the scenes saved and those still pending or in conflict copies. Save again to retry pending edits. Undo still covers the group.

Long search and replacement text scrolls as you type. Home and End move within the active field. Up and Down choose matches in the book.
