//! Where this book is kept: the folder it is, what's in it, whether there's
//! a copy of it anywhere, and the things to do about that. A book is a
//! folder of plain files, which is easy to lose track of; this is the one
//! place that says where it is and makes it one file when one file is wanted.

use super::*;
use grimoire_core::shelf;

/// What can be done from the box, top to bottom.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum KeptRow {
    OpenFolder,
    SaveCopy,
    ShowCopies,
    MoveHome,
}

impl KeptRow {
    fn label(self) -> &'static str {
        match self {
            KeptRow::OpenFolder => "Open the folder",
            KeptRow::SaveCopy => "Save a copy: the whole book as one file",
            KeptRow::ShowCopies => "Show the copies",
            KeptRow::MoveHome => "Move it to your books folder",
        }
    }

    fn key(self) -> char {
        match self {
            KeptRow::OpenFolder => 'o',
            KeptRow::SaveCopy => 's',
            KeptRow::ShowCopies => 'c',
            KeptRow::MoveHome => 'm',
        }
    }
}

impl App {
    /// Is this book in the books folder already?
    fn kept_at_home(&self) -> bool {
        let real = |p: &Path| fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
        real(&self.project.root).parent() == Some(real(&self.books_home).as_path())
    }

    pub(crate) fn kept_rows(&self) -> Vec<KeptRow> {
        let mut rows = vec![KeptRow::OpenFolder, KeptRow::SaveCopy];
        if shelf::copies_dir(&self.books_home).is_dir() {
            rows.push(KeptRow::ShowCopies);
        }
        if !self.kept_at_home() {
            rows.push(KeptRow::MoveHome);
        }
        rows
    }

    pub fn open_kept(&mut self) {
        let facts = shelf::facts(&self.project.root);
        self.overlay = Overlay::Kept {
            sel: 0,
            files: facts.files,
            bytes: facts.bytes,
        };
    }

    pub(super) fn on_kept_key(&mut self, key: Key) {
        let rows = self.kept_rows();
        let Overlay::Kept { sel, .. } = &mut self.overlay else {
            return;
        };
        if list_nav(key, sel, rows.len(), LIST) {
            return;
        }
        let chosen = match key {
            Key::Enter | Key::Char(' ') => rows.get(*sel).copied(),
            Key::Char(c) => rows
                .iter()
                .copied()
                .find(|r| r.key() == c.to_ascii_lowercase()),
            Key::Esc => {
                self.overlay = Overlay::None;
                return;
            }
            _ => None,
        };
        match chosen {
            Some(KeptRow::OpenFolder) => {
                let root = self.project.root.clone();
                self.show_in_file_manager(&root, "the book's folder");
            }
            Some(KeptRow::SaveCopy) => self.save_copy(),
            Some(KeptRow::ShowCopies) => {
                let dir = shelf::copies_dir(&self.books_home);
                self.show_in_file_manager(&dir, "your copies");
            }
            Some(KeptRow::MoveHome) => self.move_book_home(),
            None => {}
        }
    }

    fn show_in_file_manager(&mut self, dir: &Path, what: &str) {
        self.open_external(&dir.to_string_lossy(), &format!("opening {what}"));
    }

    /// The whole book as one file, in the copies folder, named for the book
    /// and today. Everything is saved first, so the copy is the book as it
    /// stands.
    pub fn save_copy(&mut self) {
        self.flush();
        if !self.commit_saves() {
            return;
        }
        let into = shelf::copies_dir(&self.books_home);
        let today = chrono::Local::now().date_naive();
        self.msg =
            match shelf::save_copy(&self.project.root, &self.project.meta.title, &into, today) {
                Ok(file) => format!(
                    "saved a copy: {} · in {}",
                    file.file_name().unwrap_or_default().to_string_lossy(),
                    books::pretty(&into)
                ),
                Err(e) => format!("couldn't save a copy: {e:#}"),
            };
    }

    pub(crate) fn move_reopen_failed(&mut self, from: &Path, dest: &Path, why: &str) {
        match grimoire_core::atomic::publish_new(dest, from) {
            Ok(()) => self.msg = format!("{why}. The book was returned to {}.", from.display()),
            Err(error) => {
                let describe = |p: &Path| match p.symlink_metadata() {
                    Ok(_) => "present",
                    Err(e) if e.kind() == std::io::ErrorKind::NotFound => "missing",
                    Err(_) => "cannot inspect",
                };
                self.msg = format!(
                    "{why}. Couldn't return the book ({error}). Moved folder: {} ({}). Original path: {} ({}).",
                    dest.display(),
                    describe(dest),
                    from.display(),
                    describe(from)
                );
                self.moved_book = Some(dest.to_owned());
                if books::is_book(dest)
                    && let Some(state) = &self.state_file
                {
                    books::remember(state, dest);
                }
            }
        }
    }

    pub(crate) fn moved_book_key(&mut self, key: Key) {
        let Some(path) = self.moved_book.clone() else {
            return;
        };
        match key {
            Key::Char('o') => {
                let folder = if path.is_dir() {
                    path.as_path()
                } else {
                    path.parent().unwrap_or(&path)
                };
                self.show_in_file_manager(folder, "the moved book's location");
            }
            Key::Enter if books::is_book(&path) => {
                if let Err(why) = self.load_book(&path) {
                    self.msg = why;
                }
            }
            Key::Enter => self.msg = format!("Cannot find the manuscript in {}", path.display()),
            _ => {}
        }
    }

    /// Put the book in the books folder and carry on writing in it there.
    pub fn move_book_home(&mut self) {
        if self.kept_at_home() {
            self.msg = "it's already in your books folder".into();
            return;
        }
        // Everything written and put away first, as when the book is closed.
        if !self.try_quit() {
            self.msg = format!("{} · so the book stays where it is", self.msg);
            return;
        }
        let from = self.project.root.clone();
        let home = self.books_home.clone();
        let dest = match shelf::move_to(&from, &home) {
            Ok(d) => d,
            Err(e) => {
                self.msg = format!("{e:#}");
                return;
            }
        };
        self.overlay = Overlay::None;
        match self.load_book(&dest) {
            Ok(()) => {
                self.msg = format!("moved · this book now lives in {}", books::pretty(&dest));
            }
            Err(why) => self.move_reopen_failed(&from, &dest, &why),
        }
    }
}

pub(super) fn draw_kept(f: &mut Frame, app: &App, area: Rect, t: &Theme) {
    let Overlay::Kept { sel, files, bytes } = &app.overlay else {
        return;
    };
    let wide = area.width.saturating_sub(2).min(74);
    let room = wide.saturating_sub(kit::EDGES);
    let copies = shelf::copies_dir(&app.books_home);

    // What there is to know, a line for each.
    let last = shelf::newest_copy(&copies, &app.project.meta.title, &app.project.root);
    let synced = app.cloud.map_or_else(
        || "not in a sync folder, as far as Grimoire can tell".to_string(),
        |c| {
            let name = c.label();
            format!("in a {name} folder · only {name} knows if it's up to date")
        },
    );
    let folder = kit::short_path(&app.project.root, (room as usize).saturating_sub(FACT_W));
    let facts = [
        ("Folder", folder),
        (
            "Size",
            format!("{}, {}", count(*files, "file"), crate::text::size(*bytes)),
        ),
        ("Synced", synced),
        (
            "Last copy",
            last.as_ref().map_or("none yet".to_string(), |(_, when)| {
                when_label(chrono::DateTime::<chrono::Local>::from(*when))
            }),
        ),
    ];

    let rows = app.kept_rows();
    let into = format!(
        "One .zip of everything, named for the book and today, in {}. Keep it somewhere safe or send it: Grimoire on any computer opens it.",
        books::pretty(&copies)
    );
    let home = format!(
        "Puts this book in {}, with your other books. Nothing in it changes.",
        books::pretty(&app.books_home)
    );
    let ways: Vec<kit::Choice> = rows
        .iter()
        .map(|r| kit::Choice {
            name: r.label(),
            key: Some(r.key()),
            about: match r {
                KeptRow::OpenFolder => "Shows it in your file manager.",
                KeptRow::SaveCopy => &into,
                KeptRow::ShowCopies => "Opens the folder your copies are saved in.",
                KeptRow::MoveHome => &home,
            },
        })
        .collect();

    let body = kit::Sheet {
        title: "WHERE THIS BOOK IS KEPT",
        says: "Your book is a folder of plain text files on this computer. Any editor can read them, with or without Grimoire.",
        foot: "↑↓ choose   Enter do it   Esc close",
        width: wide,
        rows: facts.len() as u16 + 1 + kit::choices_rows(&ways, room),
    }
    .open(f, app, area, t);
    for (n, (what, is)) in facts.iter().enumerate() {
        let none = *what == "Last copy" && last.is_none();
        let line = Line::from(vec![
            Span::styled(crate::text::pad(what, FACT_W), Style::default().fg(t.dim)),
            Span::styled(
                truncate(is, (room as usize).saturating_sub(FACT_W)),
                Style::default().fg(if none { t.warn } else { t.text }),
            ),
        ]);
        f.render_widget(line, kit::line_of(body, n as u16));
    }
    let under = kit::below(body, facts.len() as u16 + 1);
    let sel = (*sel).min(rows.len().saturating_sub(1));
    kit::choices(f, app, under, sel, &ways, t);
}

/// The columns the names of the facts take.
const FACT_W: usize = 11;
