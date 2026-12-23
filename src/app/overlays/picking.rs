//! The box that asks which file: a draft to bring in, or a book to open. It
//! shows what's in the places where people keep such things; a few letters
//! find one by name, and a path, typed or dropped, leads anywhere else.

use super::*;
use crate::app::click::Hit;
use crate::picker::{self, Found, Is, Picking, Wanted};
use crate::text::{tail, width};

impl App {
    /// Ask for a draft or a book, with `typed` in the field already.
    pub(in crate::app) fn open_pick(&mut self, wanted: Wanted, typed: &str) {
        let known = match wanted {
            Wanted::Book => self.other_books(),
            Wanted::Draft => Vec::new(),
        };
        self.picking = Some(Picking::start(
            wanted,
            (known, &self.project.root),
            self.home.as_deref(),
            self.background,
        ));
        self.overlay = Overlay::Pick {
            wanted,
            buf: String::new(),
            sel: 0,
        };
        self.look_for_file(typed.to_string());
    }

    /// Put `words` in the field, and what goes with them in the list.
    fn look_for_file(&mut self, words: String) {
        if let (Overlay::Pick { buf, sel, .. }, Some(picking)) =
            (&mut self.overlay, &mut self.picking)
        {
            picking.wrong.clear();
            picking.choose(&words);
            *buf = words;
            *sel = 0;
            self.caret = None;
        }
    }

    /// Show what the look round has found since the last tick.
    pub fn tick_pick(&mut self) {
        if let (Overlay::Pick { buf, sel, .. }, Some(picking)) =
            (&mut self.overlay, &mut self.picking)
            && let Some(now) = picking.catch_up(buf, *sel)
        {
            *sel = now;
        }
    }

    /// A file dropped on the box, or a name pasted in. It goes in whole, so
    /// that a long path isn't followed letter by letter.
    pub(super) fn paste_in_pick(&mut self, text: &str) {
        let text = text.trim().lines().next().unwrap_or_default().trim();
        let Overlay::Pick { buf, .. } = &mut self.overlay else {
            return;
        };
        if picker::path_in(text).is_some() {
            // It takes the place of what was typed before.
            return self.look_for_file(text.to_string());
        }
        for c in text.chars().filter(|c| !c.is_control()) {
            line::edit(buf, &mut self.caret, Key::Char(c), usize::MAX, |_| true);
        }
        self.typed_in_pick();
    }

    fn typed_in_pick(&mut self) {
        if let (Overlay::Pick { buf, sel, .. }, Some(picking)) =
            (&mut self.overlay, &mut self.picking)
        {
            picking.choose(buf);
            *sel = 0;
        }
    }

    pub(super) fn on_pick_key(&mut self, key: Key) {
        let (Overlay::Pick { buf, sel, .. }, Some(picking)) =
            (&mut self.overlay, &mut self.picking)
        else {
            return;
        };
        picking.wrong.clear();
        if list_nav(key, sel, picking.len(), TYPED) {
            return;
        }
        let on_a_row = *sel < picking.len();
        match (key, picking.rows.get(*sel).cloned()) {
            (Key::Esc, _) => self.overlay = Overlay::None,
            (Key::Enter | Key::Tab, Some(f)) if f.is == Is::Folder => {
                self.look_for_file(picker::in_folder(&f.path));
            }
            (Key::Enter | Key::Tab, None) if on_a_row => {
                let start = picking.by_hand();
                self.look_for_file(start);
            }
            (Key::BackTab, _) => {
                if let Some(over) = picking.over() {
                    self.look_for_file(over);
                }
            }
            (Key::Enter, Some(f)) => {
                match f.is {
                    Is::Draft => self.bring_in(&f.path),
                    Is::Copy => self.open_copy(&f.path),
                    Is::Book => {
                        self.overlay = Overlay::None;
                        let _ = self.open_book(&f.path);
                    }
                    Is::Foreign | Is::Folder => {}
                }
                // It didn't work, and the box is still there: that's where
                // the writer looks, and it may cover the bottom row.
                if let (Overlay::Pick { .. }, Some(picking)) = (&self.overlay, &mut self.picking) {
                    picking.wrong = std::mem::take(&mut self.msg);
                }
            }
            (Key::Enter | Key::Tab, None) => {}
            (key, _) => {
                if line::edit(buf, &mut self.caret, key, usize::MAX, |_| true) {
                    self.typed_in_pick();
                }
            }
        }
    }
}

/// As wide as a day gets: "Sep 14, 2024".
const DAY: usize = 12;

/// A row: the name, the folder it's in, and the day at the right end.
fn row<'a>(f: &Found, on: bool, room: usize, today: chrono::NaiveDate, t: &Theme) -> Line<'a> {
    let day = match (f.is, f.changed) {
        (Is::Folder, _) | (_, None) => String::new(),
        (_, Some(when)) => picker::day(when, today),
    };
    let left = room.saturating_sub(2 + 2 + DAY);
    let name_room = left * 3 / 5;
    let name = truncate(&f.name, name_room);
    let place = match f.is {
        Is::Folder => "a folder".to_string(),
        _ => tail(&f.place, left.saturating_sub(name_room + 2)),
    };
    let quiet = Style::default().fg(t.dim);
    let look = if f.is == Is::Foreign && !on {
        quiet
    } else {
        kit::name_style(on, t)
    };
    let gap = " ".repeat((name_room + 2).saturating_sub(width(&name)));
    let rest = " ".repeat(room.saturating_sub(2 + name_room + 2 + width(&place) + width(&day)));
    Line::from(vec![
        kit::mark(on, t),
        Span::styled(name, look),
        Span::styled(format!("{gap}{place}{rest}{day}"), quiet),
    ])
    .style(kit::picked(on, t))
}

/// The two lines under the list, about the picked row.
fn about(picking: &Picking, found: Option<&Found>, room: usize) -> String {
    let Some(f) = found else {
        return "Go through the folders yourself, to any file on this computer or on a drive \
                that's plugged in."
            .into();
    };
    let at = tail(&picking.short(&f.path), room);
    match f.is {
        Is::Draft => format!("{at}\nIt comes in split into its chapters and scenes."),
        Is::Copy => {
            format!("{at}\nA copy of a book: it opens as a book of its own, and the copy stays.")
        }
        Is::Foreign => {
            let ending = f.path.extension().map(|e| e.to_string_lossy());
            format!(
                "Grimoire can't read .{} files. Open it in the program that made it, save it as \
                 Word (.docx), and it shows up here.",
                ending.unwrap_or_default().to_lowercase()
            )
        }
        Is::Book | Is::Folder => at,
    }
}

/// What's said when nothing goes with what's in the field.
fn nothing_there(picking: &Picking, wanted: Wanted, typed: &str) -> String {
    if let Some(dir) = &picking.folder {
        return match wanted {
            _ if !dir.is_dir() => return format!("There's no folder {}.", picking.short(dir)),
            Wanted::Draft => {
                "No draft there: it has to be a Word file (.docx), Markdown (.md) or text (.txt)."
            }
            Wanted::Book => {
                "No book there: a book is a folder with a manuscript folder in it, or a copy of \
                 one (a .zip file)."
            }
        }
        .into();
    }
    if picking.looking() {
        return "Looking…".into();
    }
    let what = match (typed.trim(), wanted) {
        ("", Wanted::Draft) => "No Word, Markdown or text files".to_string(),
        ("", Wanted::Book) => "No other books".to_string(),
        (name, _) => format!("Nothing called “{name}”"),
    };
    let place = match picking.places.as_str() {
        "" => "here yet".to_string(),
        places => format!("in {places}"),
    };
    format!("{what} {place}. Drop it on this window, or look for it yourself.")
}

pub(super) fn draw_pick(f: &mut Frame, app: &App, area: Rect, t: &Theme) {
    let (Overlay::Pick { wanted, buf, sel }, Some(picking)) = (&app.overlay, &app.picking) else {
        return;
    };
    let rows = &picking.rows;
    let picked = rows.get(*sel).map(|f| &**f);
    let (title, says, ghost) = match wanted {
        Wanted::Draft => (
            "BRING IN A DRAFT",
            "Which file? It becomes a book of its own, and the file stays as it is.",
            "a few letters of its name, or drop the file here",
        ),
        Wanted::Book if app.no_book() => (
            "OPEN A BOOK",
            "Which one? A book is a folder, and a copy of one is a .zip file.",
            "a few letters of its title, or drop its folder here",
        ),
        Wanted::Book => (
            "OPEN ANOTHER BOOK",
            "Which one? The book you have open is saved and put away first.",
            "a few letters of its title, or drop its folder here",
        ),
    };
    let enter = match picked.map(|f| f.is) {
        Some(Is::Draft) => "Enter bring it in   ",
        Some(Is::Book | Is::Copy) => "Enter open it   ",
        Some(Is::Folder) => "Enter look inside   ",
        None if *sel < picking.len() => "Enter show the folders   ",
        _ => "",
    };
    let over = if picking.over().is_some() {
        "Shift-Tab folder above   "
    } else {
        ""
    };
    let body = kit::Sheet {
        title,
        says,
        foot: &format!("↑↓ choose   {enter}{over}Esc cancel"),
        width: 88,
        rows: 17,
    }
    .open(f, app, area, t);
    let body = kit::search(f, app, body, buf, ghost, t);
    let room = body.width as usize;

    // Over the list where it looks, and under it what there is to say about
    // the picked row. A short window keeps the list.
    let tight = body.height < 8;
    let (top, end) = match wrap_words(&picking.wrong, room).len() as u16 {
        0 if tight => (0, 0),
        0 => (1, 3),
        n if tight => (0, (n + 1).min(body.height.saturating_sub(1))),
        n => (1, n.max(2) + 1),
    };
    if !tight {
        let right = match (picking.looking(), rows.len(), wanted) {
            (_, 0, _) => String::new(),
            (true, ..) if picking.folder.is_none() => "looking…".to_string(),
            _ if picking.folder.is_some() => String::new(),
            (_, n, Wanted::Draft) => count(n, "file"),
            (_, n, Wanted::Book) => count(n, "book"),
        };
        let most = room.saturating_sub(width(&right) + 2);
        let left = match (&picking.folder, picking.closed()) {
            (Some(dir), _) => {
                let dir = tail(&picking.short(dir), most.saturating_sub(3));
                format!("In {dir}")
            }
            (None, Some(closed)) => format!("Not let into {closed} · F1 says what to do"),
            (None, None) if picking.places.is_empty() => String::new(),
            (None, None) => format!("In {}", picking.places),
        };
        let left = truncate(&left, most);
        f.render_widget(
            kit::heading_with(&left, &right, room, t),
            kit::line_of(body, 0),
        );
    }
    let mut list = Rect {
        height: body.height.saturating_sub(top + end),
        ..kit::below(body, top)
    };
    let foot = kit::below(body, top + list.height + 1);
    if rows.is_empty() {
        let words = nothing_there(picking, *wanted, buf);
        kit::nothing(f, list, &words, t);
        list = kit::below(list, wrap_words(&words, room).len() as u16 + 1);
    }
    let today = chrono::Local::now().date_naive();
    kit::list(
        f,
        app,
        list,
        (*sel, picking.len()),
        Hit::Row,
        t,
        |i, on, room| match rows.get(i) {
            Some(found) => row(found, on, room, today, t),
            None => kit::row(on, "Look in another folder…", "", room, t),
        },
    );
    if !picking.wrong.is_empty() {
        let words = wrap_words(&picking.wrong, room).join("\n");
        f.render_widget(
            Paragraph::new(words).style(Style::default().fg(t.warn)),
            foot,
        );
    } else if !tight && *sel < picking.len() {
        kit::nothing(f, foot, &about(picking, picked, room), t);
    }
}
