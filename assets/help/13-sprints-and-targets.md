# Sprints & targets

## Word targets

*Esc › This book › Goals…* holds what you're aiming for, in four rows. Go from one to the next with `↑↓`, `Tab` or a click, and type:

- **The whole book**: how many words the finished draft should have. 80,000 to begin with.
- **Done by**: a day you'd like to be finished, if there is one. Write it the way you'd say it: `March 1`, `1 March 2027`, `2027-03-01`, `12 weeks`, `in 3 months`. The line below says which day that is and how many words a day it takes from here. Empty is fine, and most books are happier without one.
- **Each day**: how many words make a good day. With a date it's worked out for you, and you can still write your own.
- **Start from**: numbers to begin with, one `←→` or click away. *A novel* is 80,000 words, 1,000 a day. *A short story* is 5,000 words, 500 a day. *A month of drafting* is 50,000 words in thirty days, today the first of them, so 1,667 a day.

`Enter` keeps them, `Esc` leaves them as they were.

The bottom row shows where you are: `10,149 of 80,000 words` with a small bar, and *today*, which is what the book has grown by since midnight. It goes below zero after a day of cutting, and turns to the accent colour once you reach the day's number.

A single scene can have a target of its own, in *Scene details…* (`i` in the outline). The page's title then shows how far along the scene is, and so does its card on the corkboard.

The goals are kept in the book's `novel.toml` (`target_words`, `finish_by`, `daily_target`), and a scene's in its own file (`target`).

Notes and TKs never count.

## Progress

*Esc › Writing tools › Progress…* (or a click on the numbers at the bottom left, or `Ctrl-K` › *Progress*) shows how the book is coming along:

- **The book** against its goal, as a bar.
- **Today** and **this week**: what you've written, against what you aim for in a day.
- **Lately**: about how many words a week you write, once there are enough to say.
- **The goal**: roughly when you'll reach it at that pace. With a date of your own, how many words a day get you there by then.
- **Each week**: the last eight weeks, as bars.
- **Each chapter**: how long every chapter is, side by side, with the one you're writing in the accent colour. A quick way to see which one runs long. In a small window it makes room for the rest.

`g` changes the goals.

It's there to encourage, never to nag. There are no streaks and no days in a row, and a quiet week is just a short bar. Grimoire starts keeping the record the first time you write with this version, one line a day in the book's hidden `.grimoire` folder, so the weeks fill in as you go.

## Sprints

*Start a sprint…* (menu or `Ctrl-K`) asks for a number of words and minutes: 500 words and the Pomodoro's length to begin with. Type a number to change it. `Tab` or a click goes to the other one, `Enter` starts and `Esc` cancels.

The Pomodoro starts, and the bottom row counts the sprint: `sprint 212/500 · 14:32`. Reaching the goal says so once, quietly. `F3` (or *Stop the sprint*) ends it early.

There are no streaks and nothing to keep up with. A sprint is just a sprint.
