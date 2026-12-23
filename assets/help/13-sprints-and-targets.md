# Sprints & targets

## Word targets

*Esc › This book › Goals…* sets how many words the book is aiming for and how many a day. Type the numbers, or start from a preset:

- **A month of drafting**: 50,000 words, about 1,667 a day for thirty days.
- **A short story**: 5,000 words, 500 a day.
- **A novel**: 80,000 words, 1,000 a day.

They're kept in the book's `novel.toml`, so you can change them there too:

- **The book**: `target_words` in `novel.toml` (80,000 to begin with). The bottom row shows how far along you are, like `10,149 of 80,000 words`, with a small bar.
- **Each day**: `daily_target` in `novel.toml`. *today* in the bottom row is what the book has grown by since midnight. It goes below zero after a day of cutting, and turns to the accent colour once you reach the day's target.
- **A scene**: `target:` in its frontmatter. The page's title then shows the scene's progress, like `Scene One · 812 / 1,500`, and the corkboard shows it on the card.

Notes and TKs never count.

## Progress

*Esc › Writing tools › Progress…* (or a click on the numbers at the bottom left, or `Ctrl-K` › *Progress*) shows how the book is coming along:

- The book's words against its goal, as a bar.
- **Each week**: what you wrote in each of the last eight weeks, as bars.
- **Your pace**: about how many words a week you've written lately, and roughly when you'll reach your goal at that pace.
- **Today**: what you've written so far, against what you aim for in a day.

It's there to encourage, never to nag. There are no streaks and no days in a row, and a quiet week is just a short bar. Grimoire starts keeping the record the first time you write with this version, one line a day in the book's hidden `.grimoire` folder, so the weeks fill in as you go.

## Sprints

*Start a sprint…* (menu or `Ctrl-K`) asks for a number of words and minutes: 500 words and the Pomodoro's length to begin with. Type a number to change it. `Tab` or a click goes to the other one, `Enter` starts and `Esc` cancels.

The Pomodoro starts, and the bottom row counts the sprint: `sprint 212/500 · 14:32`. Reaching the goal says so once, quietly. `F3` (or *Stop the sprint*) ends it early.

There are no streaks and nothing to keep up with. A sprint is just a sprint.
