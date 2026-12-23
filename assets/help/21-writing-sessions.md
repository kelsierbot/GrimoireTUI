# Writing sessions

Grimoire can keep how the whole book stood each time you stop writing. Each one is named like a line in a diary: *Tuesday evening · Act Two · 1,240 words*. So you can look back at any evening, see what you wrote and what you cut, and bring a scene back the way it was.

It needs Git, a free program that many computers have already. If yours doesn't, Grimoire says so and tells you where to get it.

## Turning it on

Choose *Writing sessions* in the menu or in `Ctrl-K`, and press `Enter` to turn it on for this book. From then on each session is kept when you close the book, or straight away with *Save this session now*.

## Looking back

*Writing sessions* lists every session, newest first.

- `Enter` or `→` shows the scenes and notes you worked on in that session, with the words you added or cut in each.
- `Enter` on one of them shows its text: what you cut is struck through, what you wrote is underlined. `↑` `↓`, `PgUp` and `PgDn` read on, `Home` and `End` go to its first and last line.
- `←` or `Esc` goes back a step.
- `s`, in the list, keeps the session you're in now.

The mouse does all of it too: click a row to pick it, and again to open it.

## Bringing a scene back

Open a session, open a scene in it, and look at what changed.

- `Enter` brings the scene back the way it was at the end of that session.
- `b` brings it back the way it was before it.

The words you have now aren't lost. They go into the scene's history first, and `Ctrl-Z` takes the whole thing back.

It doesn't matter if you've renamed or moved the scene since then: Grimoire finds it. And if the scene isn't in the book any more, it comes back as a scene, in the folder it was in.

## Where it's kept

The history is kept on **this computer**, outside the book's folder, where no sync service can damage it: in Grimoire's data folder (`~/.local/share/grimoire` on Linux, `~/Library/Application Support/grimoire` on a Mac, `%APPDATA%\grimoire` on Windows). Each computer keeps its own.

If that history has a Git remote, sessions are sent to it in the background, so they're backed up off the computer too.

## Older books

A book from an earlier version may keep its history in a `.git` folder inside the book. That keeps working, but if the book is in a sync service, *Esc › This book* offers **Move writing history out…** (in `Ctrl-K`, *Move writing history out of the synced folder*), which copies it to the data folder, checks the copy, and moves the old one to the Trash. Your scenes are never touched.
