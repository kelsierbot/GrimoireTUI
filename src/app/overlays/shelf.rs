//! Books: starting a new one, bringing in a draft written elsewhere, and
//! switching to another. The book that's open is saved and put away first,
//! just as quitting would, and the music, the Pomodoro and the look carry
//! across.

use grimoire_core::import;

use super::*;

/// What a typed folder would do, said before ↵ is pressed.
enum Where {
    Nothing,
    /// Free, or an empty folder: a new book goes here.
    Free(PathBuf),
    /// Already a book.
    Book(PathBuf),
    /// A folder with other things in it, or a file that isn't a draft.
    Taken(PathBuf),
    /// A Word, Markdown or text file to bring in as a new book.
    Draft(PathBuf),
    /// A copy of a book (one .zip), to open as a book of its own.
    Copy(PathBuf),
}

fn look(home: &Path, typed: &str) -> Where {
    let Some(p) = books::typed_path(home, typed) else {
        return Where::Nothing;
    };
    if books::is_book(&p) {
        Where::Book(p)
    } else if grimoire_core::shelf::is_copy(&p) {
        Where::Copy(p)
    } else if import::is_draft(&p) {
        Where::Draft(p)
    } else if p.is_file() || fs::read_dir(&p).is_ok_and(|mut d| d.next().is_some()) {
        Where::Taken(p)
    } else {
        Where::Free(p)
    }
}

fn edit_path(buf: &mut String, caret: &mut Option<usize>, key: Key) {
    line::edit(buf, caret, key, usize::MAX, |_| true);
}

impl App {
    /// The rows of *Open another book…*: every other book this machine has
    /// had open, newest first. Folder and new-book rows follow them.
    pub fn other_books(&self) -> Vec<PathBuf> {
        let recent = self
            .state_file
            .as_deref()
            .map(books::recent)
            .unwrap_or_default();
        let mut seen = std::collections::HashSet::new();
        seen.insert(
            fs::canonicalize(&self.project.root).unwrap_or_else(|_| self.project.root.clone()),
        );
        recent
            .into_iter()
            .chain(grimoire_core::shelf::books_in(&self.books_home))
            .filter(|p| seen.insert(fs::canonicalize(p).unwrap_or_else(|_| p.clone())))
            .collect()
    }

    pub(super) fn on_book_title_key(&mut self, key: Key) {
        let Overlay::RenameBook { buf } = &mut self.overlay else {
            return;
        };
        match key {
            Key::Enter => {
                let title = buf.trim();
                if title.is_empty() {
                    self.msg = "Enter a book title.".into();
                    return;
                }
                match grimoire_core::submission::save_title(&self.project.root, title) {
                    Ok(()) => {
                        self.project.meta.title = title.into();
                        self.msg = format!("Book renamed to {title}");
                        self.overlay = Overlay::None;
                    }
                    Err(e) => self.msg = format!("Couldn't rename the book: {e:#}"),
                }
            }
            Key::Esc => self.overlay = Overlay::None,
            k => {
                line::edit(buf, &mut self.caret, k, 120, |_| true);
            }
        }
    }

    pub(super) fn on_new_book_key(&mut self, key: Key) {
        let Overlay::NewBook { buf, shape } = &mut self.overlay else {
            return;
        };
        let all = project::Template::ALL;
        let at = all.iter().position(|t| t == shape).unwrap_or(0);
        match key {
            Key::Enter => {
                let (typed, shape) = (buf.clone(), *shape);
                self.create_book(&typed, shape);
            }
            // Tab steps through the shapes; the name stays as typed.
            Key::Tab => *shape = all[(at + 1) % all.len()],
            Key::BackTab => *shape = all[(at + all.len() - 1) % all.len()],
            Key::Esc => self.overlay = Overlay::None,
            k => edit_path(buf, &mut self.caret, k),
        }
    }

    pub(super) fn on_books_key(&mut self, key: Key) {
        let Overlay::Books { sel, others } = &mut self.overlay else {
            return;
        };
        // The books, then "a book in another folder", "bring in a draft" and
        // "a new book".
        let rows = others.len() + 3;
        if list_nav(key, sel, rows, RING) {
            return;
        }
        match key {
            Key::Enter | Key::Char(' ') | Key::Right | Key::Char('l') => {
                let at = *sel;
                if let Some(root) = others.get(at) {
                    let root = root.clone();
                    self.overlay = Overlay::None;
                    let _ = self.open_book(&root);
                } else if at == others.len() {
                    self.overlay = Overlay::BookPath {
                        buf: String::new(),
                        draft: false,
                    };
                } else if at == others.len() + 1 {
                    self.overlay = Overlay::BookPath {
                        buf: String::new(),
                        draft: true,
                    };
                } else {
                    self.overlay = Overlay::NewBook {
                        buf: String::new(),
                        shape: project::Template::Novel,
                    };
                }
            }
            Key::Esc => self.overlay = Overlay::None,
            _ => {}
        }
    }

    pub(super) fn on_book_path_key(&mut self, key: Key) {
        let Overlay::BookPath { buf, draft } = &mut self.overlay else {
            return;
        };
        let draft = *draft;
        match key {
            Key::Enter => match look(&self.books_home, buf) {
                Where::Book(root) => {
                    self.overlay = Overlay::None;
                    let _ = self.open_book(&root);
                }
                Where::Draft(file) => self.bring_in(&file),
                Where::Copy(file) => self.open_copy(&file),
                Where::Nothing => {}
                Where::Free(p) | Where::Taken(p) => {
                    self.msg = if draft {
                        format!(
                            "{} isn't a draft Grimoire can read: a Word file (.docx), Markdown (.md) or text (.txt)",
                            books::pretty(&p)
                        )
                    } else {
                        format!("there's no book in {}", books::pretty(&p))
                    };
                }
            },
            Key::Esc => self.overlay = Overlay::None,
            k => edit_path(buf, &mut self.caret, k),
        }
    }

    /// Start a whole new book from what was typed, and switch to it. It opens
    /// on the page that shows how a book is laid out.
    fn create_book(&mut self, typed: &str, shape: project::Template) {
        let root = match look(&self.books_home, typed) {
            Where::Nothing => return,
            Where::Copy(file) => {
                self.open_copy(&file);
                return;
            }
            Where::Taken(p) => {
                self.msg = format!(
                    "{} already has other things in it · try another name",
                    books::pretty(&p)
                );
                return;
            }
            Where::Book(p) => {
                self.overlay = Overlay::None;
                if self.open_book(&p) {
                    self.msg = format!(
                        "there was already a book at {}, so here it is",
                        books::pretty(&p)
                    );
                }
                return;
            }
            Where::Draft(file) => {
                self.bring_in(&file);
                return;
            }
            Where::Free(p) => p,
        };
        if let Err(e) = fs::create_dir_all(&root)
            .map_err(anyhow::Error::from)
            .and_then(|()| project::scaffold_with(&root, None, &shape.shape()))
        {
            self.msg = format!("couldn't start a book at {}: {e:#}", books::pretty(&root));
            return;
        }
        self.overlay = Overlay::None;
        if self.open_book(&root) {
            self.msg = format!(
                "{} is ready ({}) · this first page shows how a book is laid out · Tab to read it, Esc for the menu",
                self.project.meta.title,
                shape.name().to_lowercase()
            );
        }
    }

    /// Open a copy of a book (one .zip): it's unpacked into the books folder
    /// as a book of its own, and that book is opened. The copy stays as it
    /// was, and nothing already in the books folder is touched.
    pub fn open_copy(&mut self, file: &Path) {
        let root = match grimoire_core::shelf::open_copy(file, &self.books_home) {
            Ok(r) => r,
            Err(e) => {
                self.msg = format!("{e:#}");
                return;
            }
        };
        self.overlay = Overlay::None;
        if self.open_book(&root) {
            self.msg = format!(
                "opened the copy as a book of its own · it lives in {}",
                books::pretty(&root)
            );
        }
    }

    /// Bring in the draft at `file` as a new book in the books folder, and
    /// switch to it.
    fn bring_in(&mut self, file: &Path) {
        let draft = match import::read(file) {
            Ok(d) => d,
            Err(e) => {
                self.msg = format!("{e:#}");
                return;
            }
        };
        let root = books::beside(&self.books_home, &draft.title);
        if let Err(e) = import::make_book(&root, &draft) {
            self.msg = format!("couldn't bring it in: {e:#}");
            return;
        }
        self.overlay = Overlay::None;
        if self.open_book(&root) {
            self.msg = format!(
                "brought in {}: {}{} · it lives in {}",
                draft.title,
                books::tally(&draft),
                if draft.before.trim().is_empty() {
                    ""
                } else {
                    " · what came before the first chapter is in Notes"
                },
                books::pretty(&root)
            );
        }
    }

    /// Put this book away and open the one at `root` in its place. Anything
    /// that stops it (a save that can't happen, a folder that isn't a book)
    /// leaves this book open and says why. True if it switched.
    pub fn open_book(&mut self, root: &Path) -> bool {
        match self.switch_book(root) {
            Ok(switched) => switched,
            Err(why) => {
                self.msg = why;
                false
            }
        }
    }

    fn switch_book(&mut self, root: &Path) -> Result<bool, String> {
        let root = fs::canonicalize(root).unwrap_or_else(|_| root.to_path_buf());
        let here = fs::canonicalize(&self.project.root).unwrap_or(self.project.root.clone());
        if root == here {
            self.msg = "that's the book you have open".into();
            return Ok(false);
        }
        if !books::is_book(&root) {
            return Err(format!(
                "{} isn't a book: there's no manuscript folder in it",
                books::pretty(&root)
            ));
        }
        if !self.try_quit() {
            return Err(format!("{} · so this book stays open for now", self.msg));
        }
        self.load_book(&root).map(|()| true)
    }

    /// Open the book at `root` in place of this one, which has already been
    /// saved and put away ([`App::try_quit`]).
    pub(crate) fn load_book(&mut self, root: &Path) -> Result<(), String> {
        let root = root.to_path_buf();
        let stranded = project::restore_stranded(&root);
        let updated = project::upgrade(&root).unwrap_or_else(|e| {
            vec![format!(
                "not all of it could be brought up to date yet ({e:#})"
            )]
        });
        let cant = |e: anyhow::Error| format!("couldn't open {}: {e:#}", books::pretty(&root));
        let project = Project::load(&root).map_err(cant)?;
        let setup = Setup {
            // Inert: the music already playing comes across instead.
            music: music::Config {
                enabled: false,
                ..music::Config::default()
            },
            theme: self.theme.clone(),
            settings: Settings {
                spellcheck: self.spell_on,
                icons: self.icons_on,
                line_width: self.line_width,
                typewriter: self.typewriter,
                spelling: self.spell_lang.key().into(),
                window: self.window.said,
                ..Settings::default()
            },
            background: self.background,
        };
        let mut next = App::with(project, setup).map_err(cant)?;
        next.books_home.clone_from(&self.books_home);
        next.openers = std::mem::take(&mut self.openers);
        std::mem::swap(&mut next.music, &mut self.music);
        std::mem::swap(&mut next.viz, &mut self.viz);
        std::mem::swap(&mut next.pomo, &mut self.pomo);
        next.pane_mode = self.pane_mode;
        next.scene_visible = self.scene_visible;
        next.music_visible = self.music_visible;
        next.super_keys = self.super_keys;
        next.window = self.window;
        next.screen = self.screen;
        next.frame = self.frame;
        next.state_file = self.state_file.take();
        // The dictionary that's loaded serves for the moment the new book's
        // own is being read: its names and its dictionary.txt take over as
        // soon as that's in (the load `App::with` started is kept).
        if self.speller.is_some() && next.speller.is_none() {
            next.speller = self.speller.take();
        }
        let left = std::mem::replace(self, next).project.root;
        if let Some(state) = &self.state_file {
            // The one left behind goes on the list too, to come back to.
            books::remember(state, &left);
            books::remember(state, &root);
        }
        if !stranded.is_empty() {
            self.msg = App::stranded_note(&stranded);
        } else if !updated.is_empty() {
            self.msg = format!("book updated: {}", updated.join(" · "));
        } else if self.msg.is_empty() {
            self.msg = format!("opened {}", self.project.meta.title);
        } else {
            self.msg = format!("opened {} · {}", self.project.meta.title, self.msg);
        }
        Ok(())
    }
}

/// `p` as ~/…, cut down from the left to `width` characters.
fn short_path(p: &Path, width: usize) -> String {
    let s = books::pretty(p);
    let n = s.chars().count();
    if n <= width {
        return s;
    }
    let tail: String = s.chars().skip(n + 1 - width).collect();
    format!("…{tail}")
}

/// One line of typing, with where it will go (or what's there) under it,
/// and the keys that work.
fn typed_box(
    f: &mut Frame,
    area: Rect,
    t: &Theme,
    (title, lead): (&str, &str),
    (buf, caret): (&str, Option<usize>),
    (below, keys): (Line, &str),
    extra: Vec<Line>,
) {
    let box_area = centred(area, 64, 9 + extra.len() as u16);
    f.render_widget(Clear, box_area);
    let block = pane_block(title, true, t);
    let inner = block.inner(box_area);
    f.render_widget(block, box_area);
    // A long path slides along to keep the typing in view.
    let room = (inner.width as usize).saturating_sub(5);
    let lines = vec![
        Line::from(Span::styled(format!(" {lead}"), Style::default().fg(t.dim))),
        Line::from(""),
        Line::from(
            std::iter::once(Span::styled(" ▸ ", Style::default().fg(t.accent)))
                .chain(line::spans(
                    buf,
                    caret,
                    room,
                    Style::default().fg(t.text),
                    t,
                ))
                .collect::<Vec<_>>(),
        ),
        Line::from(""),
        below,
    ]
    .into_iter()
    .chain(extra)
    .chain([Line::from(""), hint_line(keys, t)])
    .collect::<Vec<_>>();
    f.render_widget(Paragraph::new(lines), inner);
}

pub(super) fn draw_new_book(f: &mut Frame, app: &App, area: Rect, t: &Theme) {
    let Overlay::NewBook { buf, shape } = &app.overlay else {
        return;
    };
    let dim = Style::default().fg(t.dim);
    let found = look(&app.books_home, buf);
    // The shapes, one chosen, and what the chosen one starts with; a draft
    // brings its own shape, so they step aside for one.
    let mut extra = Vec::new();
    if !matches!(found, Where::Draft(_) | Where::Book(_) | Where::Copy(_)) {
        extra.push(Line::from(""));
        let mut row = vec![Span::styled(" ", dim)];
        for t_ in project::Template::ALL {
            let on = t_ == *shape;
            row.push(Span::styled(
                format!("{} {}   ", if on { "●" } else { "○" }, t_.name()),
                if on {
                    Style::default().fg(t.accent)
                } else {
                    dim
                },
            ));
        }
        extra.push(Line::from(row));
        let mut line = String::new();
        let mut said = Vec::new();
        for word in shape.about().split(' ') {
            if !line.is_empty() && line.chars().count() + 1 + word.chars().count() > 58 {
                said.push(std::mem::take(&mut line));
            }
            if !line.is_empty() {
                line.push(' ');
            }
            line.push_str(word);
        }
        said.push(line);
        for l in said {
            extra.push(Line::from(Span::styled(
                format!(" {l}"),
                Style::default().fg(t.dim).add_modifier(Modifier::ITALIC),
            )));
        }
    }
    let under = match found {
        Where::Nothing => (
            Line::from(Span::styled(
                " parts, chapters and scenes come ready to fill in",
                dim,
            )),
            " type a name   tab shape   esc cancel",
        ),
        Where::Free(p) => (
            Line::from(vec![
                Span::styled(" it'll live in ", dim),
                Span::styled(short_path(&p, 46), Style::default().fg(t.accent)),
            ]),
            " ↵ start it   tab shape   esc cancel",
        ),
        Where::Book(p) => (
            Line::from(Span::styled(
                format!(" there's already a book there: {}", books::title(&p)),
                dim,
            )),
            " ↵ open that one   esc cancel",
        ),
        Where::Taken(_) => (
            Line::from(Span::styled(
                " that folder is already there, and has other things in it",
                Style::default().fg(t.warn),
            )),
            " try another name   esc cancel",
        ),
        Where::Draft(p) => draft_line(&p, t),
        Where::Copy(p) => copy_line(&p, t),
    };
    typed_box(
        f,
        area,
        t,
        (
            "START A NEW BOOK",
            "What's it called? Or a draft's path, to bring it in.",
        ),
        (buf, app.caret),
        under,
        extra,
    );
}

pub(super) fn draw_book_path(f: &mut Frame, app: &App, area: Rect, t: &Theme) {
    let Overlay::BookPath { buf, draft } = &app.overlay else {
        return;
    };
    let dim = Style::default().fg(t.dim);
    let under = match look(&app.books_home, buf) {
        Where::Nothing if *draft => (
            Line::from(Span::styled(
                " it comes in split into chapters and scenes",
                dim,
            )),
            " type or drop in a file   esc cancel",
        ),
        Where::Nothing => (Line::from(""), " type a folder   esc cancel"),
        Where::Draft(p) => draft_line(&p, t),
        Where::Copy(p) => copy_line(&p, t),
        Where::Book(p) => (
            Line::from(vec![
                Span::styled(" ✓ ", Style::default().fg(t.accent)),
                Span::styled(books::title(&p), Style::default().fg(t.text)),
            ]),
            " ↵ open it   esc cancel",
        ),
        Where::Free(_) | Where::Taken(_) if *draft => (
            Line::from(Span::styled(
                " not a draft yet: a Word file, Markdown or text",
                dim,
            )),
            " keep typing   esc cancel",
        ),
        Where::Free(_) | Where::Taken(_) => (
            Line::from(Span::styled(" no book there yet", dim)),
            " keep typing   esc cancel",
        ),
    };
    typed_box(
        f,
        area,
        t,
        if *draft {
            (
                "BRING IN A DRAFT",
                "A Word file (.docx), Markdown (.md) or text (.txt)",
            )
        } else {
            (
                "OPEN A BOOK",
                "The book's folder, or a copy of a book (a .zip file)",
            )
        },
        (buf, app.caret),
        under,
        Vec::new(),
    );
}

/// A draft that's there to bring in, by its file name.
/// What a copy typed into a box says before ↵ is pressed.
fn copy_line<'a>(p: &Path, t: &Theme) -> (Line<'a>, &'static str) {
    (
        Line::from(vec![
            Span::styled(" a copy of a book: ", Style::default().fg(t.dim)),
            Span::styled(
                p.file_name()
                    .map(|n| n.to_string_lossy().to_string())
                    .unwrap_or_default(),
                Style::default().fg(t.accent),
            ),
        ]),
        " ↵ open it as a book of its own   esc cancel",
    )
}

fn draft_line<'a>(p: &Path, t: &Theme) -> (Line<'a>, &'static str) {
    let name = p
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_default();
    (
        Line::from(vec![
            Span::styled(" ✓ ", Style::default().fg(t.accent)),
            Span::styled(
                name.chars().take(52).collect::<String>(),
                Style::default().fg(t.text),
            ),
        ]),
        " ↵ bring it in as a new book   esc cancel",
    )
}

pub(super) fn draw_books(f: &mut Frame, app: &App, area: Rect, t: &Theme) {
    let Overlay::Books { sel, others } = &app.overlay else {
        return;
    };
    let mut rows: Vec<(String, String)> = others
        .iter()
        .map(|p| (books::title(p), books::pretty(p)))
        .collect();
    rows.push(("A book in another folder…".into(), String::new()));
    rows.push(("Bring in a draft…".into(), "Word, Markdown or text".into()));
    rows.push(("Start a new book…".into(), String::new()));
    let width = 64;
    let empty = others.is_empty();
    let box_area = centred(area, width, rows.len() as u16 + 5 + u16::from(empty));
    f.render_widget(Clear, box_area);
    let block = pane_block("OPEN ANOTHER BOOK", true, t);
    let inner = block.inner(box_area);
    f.render_widget(block, box_area);
    let mut lines: Vec<Line> = Vec::new();
    if empty {
        lines.push(Line::from(Span::styled(
            " No other books yet. Ones you open show up here.",
            Style::default().fg(t.dim),
        )));
    }
    let room = (inner.height as usize)
        .saturating_sub(2 + usize::from(empty))
        .max(1);
    let start = (*sel + 1).saturating_sub(room);
    let name_w = (inner.width as usize).saturating_sub(4) / 2;
    for (i, (name, path)) in rows.iter().enumerate().skip(start).take(room) {
        let on = i == *sel;
        let name: String = name.chars().take(name_w.max(10)).collect();
        lines.push(
            Line::from(vec![
                Span::styled(
                    if on { " ▸ " } else { "   " },
                    Style::default().fg(if on { t.accent } else { t.dim }),
                ),
                Span::styled(
                    format!("{name:<w$} ", w = name_w),
                    Style::default().fg(if on { t.accent } else { t.text }),
                ),
                Span::styled(
                    short_path(
                        Path::new(path),
                        (inner.width as usize).saturating_sub(name_w + 4),
                    ),
                    Style::default().fg(t.dim),
                ),
            ])
            .style(if on {
                Style::default().bg(t.sel)
            } else {
                Style::default()
            }),
        );
    }
    lines.push(Line::from(""));
    lines.push(hint_line(" j/k move   ↵ open   esc close", t));
    f.render_widget(Paragraph::new(lines), inner);
}

pub(super) fn draw_book_title(f: &mut Frame, app: &App, area: Rect, t: &Theme, buf: &str) {
    typed_box(
        f,
        area,
        t,
        ("RENAME BOOK", "The title on your book and its exports"),
        (buf, app.caret),
        (
            Line::from(" Your book stays in the same folder."),
            " ↵ save title   esc cancel",
        ),
        vec![],
    );
}
