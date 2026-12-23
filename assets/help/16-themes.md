# Themes

`F9` with no box open, or `t` in the outline, opens the themes. There are nineteen, from Grimoire and Lost Forest to Nord, Dracula, Kanagawa, Synthwave '84 and Rainbow, each with its own colours, its own world for the timer and its own visualizer.

- `↑` `↓` (or `j` `k`) **try each theme on** as you move, so you choose by looking. A click does the same, and a second click keeps it.
- `Enter` keeps it; `Esc` puts back what you had.

## Dark window or light

Grimoire draws on your terminal's own background, and it asks the terminal what colour that is. On a dark window you get the theme as it was made. On a light one the same colours come out darker, so every word reads, whichever theme you pick. If your window changes while you write, the desk changes with it.

Some terminals don't answer. If the words look faint, open the themes and press `←` or `→` until **Your window** says *dark* or *light*, then `Enter`. *Auto* goes back to asking.

## Rainbow

Everything the other themes draw in their main colour (the focused border, titles, the progress bar) is a spectrum that flows gently round the colour wheel, once every twelve seconds.

## A theme of your own

The last row, **Custom…**, opens **Your own theme**: twelve colours, each with what it's for beside it.

- A colour is a `#` and six letters and numbers, the way websites write them (`#d6ad60` is the gold you start with). Pick a row, type the six, and the desk changes as the last one lands. `Enter` goes to the next colour.
- Below the colours, **timer scene** and **visualizer** borrow the pictures of any theme: Kanagawa's wave with Synthwave's grid, say. `←` `→` change them, and you see each one in its pane as you go.
- `Esc` saves and closes.

Custom starts from whichever theme you were looking at, so pick the closest one and adjust.

Your choice is remembered in `~/.config/grimoire/theme.toml`.

Rainbow adjusts the text on highlighted rows and buttons as their colours change, so you can read them throughout the cycle.
