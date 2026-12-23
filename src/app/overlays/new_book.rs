//! Starting a new book: its name, the shape it starts in and what its big
//! pieces are called, with the outline it'll have drawn beside them.

use super::shelf::{Where, edit_path, file_name, look};
use super::*;
use crate::text::width;
use project::{PART_WORDS, Shape, Template};

/// What the big pieces of a book can be called, one for each of
/// [`PART_WORDS`].
const SPLIT: [&str; 3] = ["Acts", "Parts", "Books"];

/// Columns of the drawn outline, and the ones around the line before it.
const BESIDE: u16 = 26;
const GAP: u16 = 3;
/// The narrowest the rows get with the outline next to them.
const ROWS_W: u16 = 43;
/// Rows of the drawn outline: what it is, the outline, how much that makes.
const SEEN: u16 = 13;

/// How many rows the form has. A book, a copy or a draft that's there
/// already comes as it is, and only a shape with something above its
/// chapters can be asked what that's called.
fn rows(found: &Where, shape: Template) -> usize {
    match found {
        Where::Book(_) | Where::Copy(_) | Where::Draft(_) => 1,
        _ if shape.shape().parts.iter().any(|p| p.title.is_some()) => 3,
        _ => 2,
    }
}

impl Overlay {
    /// The box for a new book, with nothing in it yet.
    pub(crate) fn new_book() -> Overlay {
        Overlay::NewBook {
            sel: 0,
            buf: String::new(),
            shape: Template::Novel,
            part: 0,
        }
    }
}

impl App {
    pub(super) fn on_new_book_key(&mut self, key: Key) {
        let Overlay::NewBook {
            sel,
            buf,
            shape,
            part,
        } = &mut self.overlay
        else {
            return;
        };
        let rows = rows(&look(&self.books_home, buf), *shape);
        *sel = (*sel).min(rows - 1);
        if kit::next_row(key, sel, rows, &mut self.caret) {
            return;
        }
        let turned = |at: usize, len: usize| match key {
            Key::Left => (at + len - 1) % len,
            _ => (at + 1) % len,
        };
        match (*sel, key) {
            (_, Key::Enter) => self.create_book(),
            (_, Key::Esc) => self.overlay = Overlay::None,
            (0, k) => edit_path(buf, &mut self.caret, k),
            (row, Key::Left | Key::Right | Key::Char(' ')) => {
                if row == 1 {
                    let all = Template::ALL;
                    let at = all.iter().position(|t| t == shape).unwrap_or(0);
                    *shape = all[turned(at, all.len())];
                } else {
                    *part = turned(*part, PART_WORDS.len());
                }
            }
            _ => {}
        }
    }

    /// Start a whole new book from what the box says, and switch to it. It
    /// opens on its first scene with the caret in the page.
    fn create_book(&mut self) {
        let Overlay::NewBook {
            buf, shape, part, ..
        } = &self.overlay
        else {
            return;
        };
        let shape = shape.shape().calling_parts(PART_WORDS[*part]);
        let typed = buf.clone();
        let root = match look(&self.books_home, &typed) {
            Where::Nothing => books::beside(&self.books_home, "Untitled"),
            Where::Copy(file) => return self.open_copy(&file),
            Where::Draft(file) => return self.bring_in(&file),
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
            Where::Free(p) => p,
        };
        // What the folder had to leave out of the name is still in the title.
        let title = books::typed_path(&self.books_home, &typed)
            .filter(|p| p.file_name() != root.file_name())
            .map(|p| file_name(&p));
        if let Err(e) = fs::create_dir_all(&root)
            .map_err(anyhow::Error::from)
            .and_then(|()| project::scaffold_with(&root, title.as_deref(), &shape))
        {
            self.msg = format!("couldn't start a book at {}: {e:#}", books::pretty(&root));
            return;
        }
        self.overlay = Overlay::None;
        if self.open_book(&root) {
            self.msg = format!(
                "{} is ready · start typing, it saves itself as you go · Esc opens the menu",
                self.project.meta.title,
            );
        }
    }
}

pub(super) fn draw_new_book(f: &mut Frame, app: &App, area: Rect, t: &Theme) {
    let Overlay::NewBook {
        sel,
        buf,
        shape,
        part,
    } = &app.overlay
    else {
        return;
    };
    let found = look(&app.books_home, buf);
    let (enter, about) = match &found {
        Where::Nothing => (
            "start it",
            "No name yet? Leave it empty. It's Untitled until you know.".into(),
        ),
        Where::Free(_) => ("start it", String::new()),
        Where::Taken(_) => (
            "",
            "That folder is there already, with other things in it. Another name will do.".into(),
        ),
        Where::Book(p) => (
            "open that one",
            format!("There's already a book there: {}", books::title(p)),
        ),
        Where::Copy(p) => (
            "open it as a book of its own",
            format!("A copy of a book: {}", file_name(p)),
        ),
        Where::Draft(p) => (
            "bring it in as a new book",
            format!("A draft: {}", file_name(p)),
        ),
    };
    let lives;
    let names: Vec<&str> = Template::ALL.iter().map(|one| one.name()).collect();
    let mut form = kit::Form {
        title: "START A NEW BOOK",
        says: "Give it a name and pick a shape. You can rename and move it all later.",
        rows: vec![
            kit::Row {
                label: "Name",
                value: kit::Value::words(buf, "the name of your book"),
                about: &about,
            },
            kit::Row {
                label: "Shape",
                value: kit::Value::OneOf(&names, Template::ALL.iter().position(|one| one == shape)),
                about: shape.about(),
            },
            kit::Row {
                label: "Split into",
                value: kit::Value::OneOf(&SPLIT, Some(*part)),
                about: "What the big pieces of the book are called. Its chapters sit inside them.",
            },
        ],
        sel: *sel,
        enter,
        esc: "cancel",
        width: ROWS_W + GAP + BESIDE + kit::EDGES + 2,
    };
    let fresh = rows(&found, Template::Novel) > 1;
    form.rows.truncate(rows(&found, *shape));
    // The box keeps its size as rows come and go.
    let rows_h = kit::Form::tall(SPLIT.len() as u16, 2);
    let wide = area.width >= ROWS_W + GAP + BESIDE + kit::EDGES;
    let body = form.open(f, app, area, if wide { SEEN } else { rows_h }, t);
    let mut left = Rect {
        height: body.height.min(rows_h),
        ..body
    };
    if wide && fresh && body.height >= 9 {
        left.width = body.width - BESIDE - GAP;
        let right = Rect {
            x: left.right() + GAP,
            width: BESIDE,
            ..body
        };
        kit::upright(f, left.right() + 1, body, t);
        draw_outline(f, right, &shape.shape().calling_parts(PART_WORDS[*part]), t);
    }
    if let Where::Free(p) = &found {
        lives = lives_in(p, left.width as usize);
        form.rows[0].about = &lives;
    }
    let said = form.fill(f, app, left, t);
    if *sel == 0 && matches!(found, Where::Taken(_)) {
        f.buffer_mut().set_style(said, Style::default().fg(t.warn));
    }
}

/// Where the book will be. A folder that doesn't fit after the words gets a
/// row of its own, whole when it can be.
fn lives_in(p: &Path, room: usize) -> String {
    let said = format!("It'll live in {}", books::pretty(p));
    if width(&said) <= room {
        said
    } else {
        format!("It'll live in\n{}", kit::short_path(p, room))
    }
}

/// The outline a book of this shape starts with, and how much that makes.
fn draw_outline(f: &mut Frame, at: Rect, shape: &Shape, t: &Theme) {
    let chapters = || shape.parts.iter().flat_map(|p| &p.chapters);
    let dim = Style::default().fg(t.dim);
    let mut said = vec![kit::heading("What you start with", t)];
    said.extend(outline(shape, at.height.saturating_sub(4) as usize, t));
    f.render_widget(Paragraph::new(said), at);
    let size = vec![
        Line::styled(
            format!(
                "{}, {}",
                count(chapters().count(), "chapter"),
                count(chapters().map(|c| c.scenes.len()).sum(), "scene")
            ),
            dim,
        ),
        Line::styled(
            format!("aiming for {} words", thousands(shape.target_words)),
            dim,
        ),
    ];
    let foot = Rect {
        y: at.bottom().saturating_sub(2),
        height: 2,
        ..at
    };
    f.render_widget(Paragraph::new(size), foot);
}

/// The top of the outline as the desk will show it, in `room` rows: the
/// first of everything open, the rest folded, and the scene the caret lands
/// in lit. What doesn't fit goes from the middle.
fn outline(shape: &Shape, room: usize, t: &Theme) -> Vec<Line<'static>> {
    let dim = Style::default().fg(t.dim);
    let holds = Style::default().fg(t.text).add_modifier(Modifier::BOLD);
    let row = |depth: usize, mark: &str, name: &str, style: Style| {
        Line::from(vec![
            Span::styled(format!("{}{mark} ", "  ".repeat(depth)), dim),
            Span::styled(name.to_string(), style),
        ])
    };
    let fold = |open: bool| if open { "▾" } else { "▸" };
    let mut rows = Vec::new();
    for (p, part) in shape.parts.iter().enumerate() {
        let depth = usize::from(part.title.is_some());
        if let Some(title) = &part.title {
            rows.push(row(0, fold(p == 0), title, holds));
            if p > 0 {
                continue;
            }
        }
        for (c, chapter) in part.chapters.iter().enumerate() {
            let open = p == 0 && c == 0;
            rows.push(row(depth, fold(open), &chapter.title, holds));
            for (s, scene) in chapter.scenes.iter().enumerate().filter(|_| open) {
                let ink = if s == 0 { t.accent } else { t.text };
                rows.push(row(depth + 1, " ", &scene.title, Style::default().fg(ink)));
            }
        }
    }
    if rows.len() > room {
        let folded = shape.parts.iter().skip(1).filter(|p| p.title.is_some());
        let last = rows.split_off(rows.len() - folded.count().min(room / 3));
        rows.truncate(room.saturating_sub(last.len() + 1));
        rows.push(Line::styled("  …", dim));
        rows.extend(last);
    }
    rows
}

#[cfg(test)]
mod tests {
    use super::*;

    fn said(shape: &Shape, room: usize) -> Vec<String> {
        outline(shape, room, &crate::theme::default_theme())
            .iter()
            .map(ToString::to_string)
            .collect()
    }

    #[test]
    fn the_drawn_outline_is_the_book_that_will_be_made() {
        assert_eq!(
            said(&Shape::novel(), 9),
            [
                "▾ Act One",
                "  ▾ Chapter One",
                "      Scene One",
                "      Scene Two",
                "      Scene Three",
                "  ▸ Chapter Two",
                "  …",
                "▸ Act Two",
                "▸ Act Three",
            ]
        );
        let parts = Shape::novel().calling_parts("Part");
        assert_eq!(said(&parts, 9)[8], "▸ Part Three");
        assert_eq!(
            said(&Shape::short_story(), 9),
            [
                "▾ Chapter One",
                "    Scene One",
                "    Scene Two",
                "    Scene Three",
                "▸ Chapter Two",
                "▸ Chapter Three",
            ]
        );
        assert_eq!(said(&Shape::blank(), 9), ["▾ Chapter One", "    Scene One"]);
    }

    #[test]
    fn the_drawn_outline_never_takes_more_rows_than_it_has() {
        for room in 1..20 {
            for shape in [Shape::novel(), Shape::short_story(), Shape::blank()] {
                assert!(said(&shape, room).len() <= room, "{room}");
            }
        }
    }
}
