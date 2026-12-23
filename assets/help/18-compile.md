# Compile: the manuscript

When the book is ready to send, *Export…* in the menu (*Export for readers* in `Ctrl-K`) compiles it into a manuscript in **William Shunn's modern standard manuscript format**, the one agents and editors expect.

## What you get

- **A title page**: your contact block top left, "about 82,000 words" top right (rounded the way publishers expect), the title halfway down, and your byline under it.
- **Every page after it**: Times New Roman 12, double-spaced, one-inch margins, half-inch indents, and `Surname / KEYWORD / page` in the top right corner.
- **Chapters** start a third of the way down a new page; a part shares its first chapter's page. A Prologue or Epilogue keeps its own heading.
- **Scene breaks** are a centred `#`, and the manuscript ends with END. A break you typed inside a scene counts too: `***`, `* * *`, `---`, `#`, `~` or `⁂`, alone on its line.
- **Letters and verses**, the lines that start with `>`, are set in from both sides, here and in every other export. Lines that follow each other stay together, so a poem keeps its lines, and an empty line between them is the gap between two verses.
- **A heading inside a scene**: a line that starts with `#` and a space is centred on its own line, like the title of a song.
- **Typography**: curly quotes and apostrophes, real dashes and ellipses. Your own files stay exactly as you typed them.
- **Links** to your notebook come out as their words: `[[Vess]]` is Vess in the book.
- **Stars inside a word** that you'd rather not spell out (`d**n`) stay stars.
- **Nothing half-finished goes out quietly**: empty scenes and chapters are left out, `%% notes %%` are removed, and every TK is listed before anything is written.

## The export box

`↑` `↓` move, a click picks, and `Space` ticks. It reads from top to bottom:

- **What to make**: a Word document, a PDF, a paperback, an ebook or Markdown. Tick as many as you like.
- **What goes in**: each act can stay in or out. On **How much**, `←` `→` choose the whole book, the first chapters, chapters 1-3 or the first 10,000 words (the samples agents ask for). Type a number to change it. The title page still gives the whole book's word count.
- **How it looks**: four boxes, and what you pick in them is kept with the book. *Manuscript look…* and *Author details…* are below; *Paperback look…* and *Ebook details…* are in *Paperback & EPUB*.
- `x` exports from any row. So does `Enter` on the **Export** button, which says what it's about to make.

If there's still a TK in the text, you see it before anything is written: `x` exports anyway, and `t` takes you to the list of them.

The files go in the book's `exports/` folder, named the way agents ask: `Surname_Title_Manuscript.docx`. When it's done, `o` opens that folder, and so does a click on a file.

Each export makes its files new. If you or an editor wrote in the last one (comments in the Word file, say), that one stays too: it gets the day it was changed in its name, and the new one goes beside it.

## Manuscript look…

Also in *Esc › Export*. **Modern** (Times) or **Classic** (Courier, underlined italics, straight quotes), US Letter or A4, double or 1.5 spacing, the chapter headings (Chapter One, CHAPTER ONE, Chapter 1, 1, or the chapter's title), first paragraphs indented or flush, END / THE END / nothing, what a spaced hyphen turns into, and the word at the top of each page. `↑` `↓` go from row to row, `←` `→` change one, and each row says what it's for. `Esc` saves.

The header keyword is typed or pasted. Leave it empty and it's the title's first real word.

## Author details…

Also in *Esc › Export*: your byline (a pen name is fine), your legal name, address, phone, email, and your agent if you have one. They go on the title page. `Enter` goes to the next row, and `Esc` saves. Until there's a name and an email, the export box says so.

## PDF

A PDF is made with **LibreOffice** (free, from libreoffice.org). Without it, export makes the Word file and says how to get LibreOffice; Word can also save the file as a PDF.

From the command line: `grimoire export --docx --pdf --chapters 1-3` (or `--words 10000`, `--parts 1,3`, `--epub`, `--md`).

Compile and export stop if a required chapter, scene or edition page cannot be read. The message names its path. Convert an older text file to UTF-8 first. If a requested PDF fails, the terminal command reports failure and keeps the Word file.
