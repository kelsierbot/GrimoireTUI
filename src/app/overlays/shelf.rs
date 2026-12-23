//! Books: starting a new one, bringing in a draft written elsewhere, and
//! switching to another. The book that's open is saved and put away first,
//! just as quitting would, and the music, the Pomodoro and the look carry
//! across.

use grimoire_core::import;

use super::*;
use crate::app::click::Hit;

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

/// What a line under the field says: quiet words, then the ones that matter.
fn under<'a>(quiet: &str, name: String, t: &Theme) -> Line<'a> {
    Line::from(vec![
        Span::styled(quiet.to_string(), Style::default().fg(t.dim)),
        Span::styled(name, Style::default().fg(t.accent)),
    ])
}

fn file_name(p: &Path) -> String {
    p.file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_default()
}

pub(super) fn draw_new_book(f: &mut Frame, app: &App, area: Rect, t: &Theme) {
    let Overlay::NewBook { buf, shape } = &app.overlay else {
        return;
    };
    let room = (kit::ASK_W - kit::EDGES) as usize;
    let quiet = |words: &str| Line::styled(words.to_string(), Style::default().fg(t.dim));
    let found = look(&app.books_home, buf);
    // A draft brings its own shape, so the shapes step aside for one.
    let shapes = !matches!(found, Where::Draft(_) | Where::Book(_) | Where::Copy(_));
    let (line, foot) = match found {
        Where::Nothing => (
            quiet("Any name will do. You can change it later."),
            "Tab another shape   Esc cancel",
        ),
        Where::Free(p) => (
            under("It'll live in ", kit::short_path(&p, room - 14), t),
            "Enter start it   Tab another shape   Esc cancel",
        ),
        Where::Book(p) => (
            under("There's already a book there: ", books::title(&p), t),
            "Enter open that one   Esc cancel",
        ),
        Where::Taken(_) => (
            Line::styled(
                "That folder is there already, with other things in it.",
                Style::default().fg(t.warn),
            ),
            "try another name   Esc cancel",
        ),
        Where::Draft(p) => draft_line(&p, t),
        Where::Copy(p) => copy_line(&p, t),
    };
    let mut below = vec![line];
    if shapes {
        below.push(Line::default());
        let mut row = Vec::new();
        for one in project::Template::ALL {
            let on = one == *shape;
            row.push(Span::styled(
                format!("{} {}   ", if on { "●" } else { "○" }, one.name()),
                Style::default().fg(if on { t.accent } else { t.dim }),
            ));
        }
        below.push(Line::from(row));
        for l in wrap_words(&format!("{}.", kit::sentence(shape.about())), room) {
            below.push(quiet(&l));
        }
    }
    kit::Ask {
        title: "START A NEW BOOK",
        says: "What's it called? Or a draft's path, to bring it in.",
        buf,
        ghost: "the name of your book",
        below,
        foot,
        ..Default::default()
    }
    .draw(f, app, area, t);
}

pub(super) fn draw_book_path(f: &mut Frame, app: &App, area: Rect, t: &Theme) {
    let Overlay::BookPath { buf, draft } = &app.overlay else {
        return;
    };
    let quiet = |words: &str| Line::styled(words.to_string(), Style::default().fg(t.dim));
    let (line, foot) = match look(&app.books_home, buf) {
        Where::Nothing if *draft => (
            quiet("It comes in split into its chapters and scenes."),
            "drop a file here, or type where it is   Esc cancel",
        ),
        Where::Nothing => (Line::default(), "type a folder   Esc cancel"),
        Where::Draft(p) => draft_line(&p, t),
        Where::Copy(p) => copy_line(&p, t),
        Where::Book(p) => (
            under("✓ ", books::title(&p), t),
            "Enter open it   Esc cancel",
        ),
        Where::Free(_) | Where::Taken(_) if *draft => (
            quiet("Not a draft yet: a Word file, Markdown or text."),
            "keep typing   Esc cancel",
        ),
        Where::Free(_) | Where::Taken(_) => (
            quiet("There's no book there yet."),
            "keep typing   Esc cancel",
        ),
    };
    let (title, says) = if *draft {
        (
            "BRING IN A DRAFT",
            "Which file? A Word file (.docx), Markdown (.md) or text (.txt).",
        )
    } else {
        (
            "OPEN A BOOK",
            "Where is it? The book's folder, or a copy of a book (a .zip file).",
        )
    };
    kit::Ask {
        title,
        says,
        buf,
        ghost: if *draft {
            "~/Documents/My Draft.docx"
        } else {
            "~/Documents/Grimoire Books/My Book"
        },
        below: vec![line],
        foot,
        ..Default::default()
    }
    .draw(f, app, area, t);
}

/// What a copy typed into a box says before Enter is pressed.
fn copy_line<'a>(p: &Path, t: &Theme) -> (Line<'a>, &'static str) {
    (
        under("A copy of a book: ", file_name(p), t),
        "Enter open it as a book of its own   Esc cancel",
    )
}

/// A draft that's there to bring in, by its file name.
fn draft_line<'a>(p: &Path, t: &Theme) -> (Line<'a>, &'static str) {
    (
        under("✓ ", truncate(&file_name(p), 52), t),
        "Enter bring it in as a new book   Esc cancel",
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
    let body = kit::Sheet {
        title: "OPEN ANOTHER BOOK",
        says: if others.is_empty() {
            "No other books yet. The ones you open show up here."
        } else {
            "The book you have open is saved and put away first."
        },
        foot: "↑↓ choose   Enter open   Esc close",
        width: 72,
        rows: rows.len() as u16,
    }
    .open(f, app, area, t);
    kit::list(
        f,
        app,
        body,
        (*sel, rows.len()),
        Hit::Choose,
        t,
        |i, on, room| {
            let (name, at) = &rows[i];
            let at = crate::text::tail(at, room / 2);
            kit::row(on, name, &at, room, t)
        },
    );
}

pub(super) fn draw_book_title(f: &mut Frame, app: &App, area: Rect, t: &Theme, buf: &str) {
    kit::Ask {
        title: "RENAME THIS BOOK",
        says: "The title goes on the title page and on everything you export.",
        buf,
        ghost: "the name of your book",
        below: vec![Line::styled(
            "The book stays in the same folder.",
            Style::default().fg(t.dim),
        )],
        foot: "Enter save it   Esc cancel",
        ..Default::default()
    }
    .draw(f, app, area, t);
}
