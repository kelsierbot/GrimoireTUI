//! The writing aids' boxes: the notes & TK list (Ctrl-T) and starting a sprint.

use super::super::aids::filter_marks;
use super::*;
use crate::app::click::Hit;

impl App {
    pub(super) fn on_marks_key(&mut self, key: Key) {
        let Overlay::Marks { query, sel, rows } = &mut self.overlay else {
            return;
        };
        let before = query.clone();
        if line::edit(query, &mut self.caret, key, usize::MAX, |_| true) {
            if *query != before {
                *sel = 0;
            }
            return;
        }
        if list_nav(key, sel, filter_marks(rows, query).len(), TYPED) {
            return;
        }
        match key {
            Key::Enter => {
                let hits = filter_marks(rows, query);
                if let Some(r) = hits.get((*sel).min(hits.len().saturating_sub(1))) {
                    let r = (*r).clone();
                    self.overlay = Overlay::None;
                    self.go_to_mark(&r);
                }
            }
            Key::Esc => self.overlay = Overlay::None,
            _ => {}
        }
        if let Overlay::Marks { query, sel, rows } = &mut self.overlay {
            let n = filter_marks(rows, query).len();
            *sel = (*sel).min(n.saturating_sub(1));
        }
    }

    pub(super) fn on_sprint_key(&mut self, key: Key) {
        let Overlay::Sprint {
            words,
            minutes,
            sel,
            fresh,
        } = &mut self.overlay
        else {
            return;
        };
        let field: &mut String = match *sel {
            0 => &mut *words,
            _ => &mut *minutes,
        };
        match key {
            Key::Char(c) if c.is_ascii_digit() => {
                if *fresh {
                    field.clear();
                    *fresh = false;
                }
                if field.len() < 5 {
                    field.push(c);
                }
            }
            Key::Backspace => {
                *fresh = false;
                field.pop();
            }
            Key::Tab | Key::BackTab | Key::Up | Key::Down => {
                *sel = 1 - *sel;
                *fresh = true;
            }
            Key::Enter => {
                let goal = words.parse::<usize>().unwrap_or(0);
                let mins = minutes.parse::<u64>().unwrap_or(0);
                if goal == 0 || mins == 0 {
                    self.msg = "a sprint needs some words and some minutes".into();
                    return;
                }
                self.overlay = Overlay::None;
                self.start_sprint(goal, Duration::from_secs(mins * 60));
            }
            Key::Esc => self.overlay = Overlay::None,
            _ => {}
        }
    }
}

/// Ctrl-T: every note and TK in the book, filtered by what's typed.
pub(super) fn draw_marks(f: &mut Frame, app: &App, area: Rect, t: &Theme) {
    use grimoire_core::notes::MarkKind;
    let Overlay::Marks { query, sel, rows } = &app.overlay else {
        return;
    };
    let hits = filter_marks(rows, query);
    let notes = rows.iter().filter(|r| r.kind == MarkKind::Note).count();
    let body = kit::Sheet {
        title: &format!(
            "NOTES TO YOURSELF · {} · {}",
            count(notes, "note"),
            count(rows.len() - notes, "TK")
        ),
        says: "Every %% note %% in the book, and every TK, the old printer's mark for “still to come”.",
        foot: "↑↓ choose   Enter go there   Esc close",
        width: 96,
        rows: 16,
    }
    .open(f, app, area, t);
    let body = kit::search(f, app, body, query, "type to find one", t);
    if hits.is_empty() {
        kit::nothing(f, body, "None of them has those words in it.", t);
        return;
    }
    let sel = (*sel).min(hits.len() - 1);
    kit::list(
        f,
        app,
        body,
        (sel, hits.len()),
        Hit::Choose,
        t,
        |i, on, room| {
            let r = hits[i];
            let (tag, ink) = match r.kind {
                MarkKind::Note => ("note  ", t.dim),
                MarkKind::Tk => ("TK    ", t.sun),
            };
            let place = truncate(&r.place, room / 3);
            let words = room.saturating_sub(2 + 6 + 2 + crate::text::width(&place));
            Line::from(vec![
                kit::mark(on, t),
                Span::styled(tag, Style::default().fg(ink)),
                Span::styled(crate::text::pad(&r.snippet, words), kit::name_style(on, t)),
                Span::styled(format!("  {place}"), Style::default().fg(t.dim)),
            ])
            .style(kit::picked(on, t))
        },
    );
}

/// Starting a sprint: a word goal and a length, then the timer runs.
pub(super) fn draw_sprint(f: &mut Frame, app: &App, area: Rect, t: &Theme) {
    let Overlay::Sprint {
        words,
        minutes,
        sel,
        fresh,
    } = &app.overlay
    else {
        return;
    };
    let number = |buf, after, on: bool| kit::Value::Typed {
        buf,
        ghost: "",
        most: 9,
        after,
        picked: on && *fresh,
    };
    kit::Form {
        title: "START A SPRINT",
        says: "So many words before the timer runs out. The bottom row keeps count.",
        rows: vec![
            kit::Row {
                label: "Words",
                value: number(words, "to write", *sel == 0),
                about: "A number you can reach is a good number.",
            },
            kit::Row {
                label: "Minutes",
                value: number(minutes, "on the timer", *sel == 1),
                about: "The timer starts right away, and says when it's done.",
            },
        ],
        sel: *sel,
        enter: "start",
        esc: "cancel",
        width: 60,
    }
    .draw(f, app, area, t);
}
