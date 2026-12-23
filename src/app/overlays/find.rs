//! Find and replace, in the scene (a bar under the prose) and across the book.

use super::*;
use crate::app::click::Hit;
use crate::text::{count, tail, thousands, width};
use ratatui::crossterm::event::{KeyEvent, KeyModifiers};

impl App {
    pub(super) fn on_find_key(&mut self, key: Key) {
        let Overlay::Find {
            query,
            with,
            on_with,
            from,
        } = &mut self.overlay
        else {
            return;
        };
        let (q, from_pos) = (query.clone(), *from);
        match key {
            // The box's own keys: typing, and mending what's typed.
            Key::Char(_)
            | Key::Backspace
            | Key::Delete
            | Key::Left
            | Key::Right
            | Key::Home
            | Key::End => {
                if *on_with {
                    let w = with.get_or_insert_with(String::new);
                    line::edit(w, &mut self.caret, key, 200, |_| true);
                } else {
                    line::edit(query, &mut self.caret, key, 200, |_| true);
                    if *query != q {
                        let q = query.clone();
                        self.find_step(&q, true, Some(from_pos));
                    }
                }
            }
            Key::Tab | Key::BackTab => {
                if with.is_none() {
                    *with = Some(String::new());
                }
                *on_with = !*on_with;
                self.caret = None;
            }
            Key::Enter if *on_with => {
                let w = with.clone().unwrap_or_default();
                self.replace_current(&q, &w);
            }
            Key::Enter | Key::Down => self.find_step(&q, true, None),
            Key::Up => self.find_step(&q, false, None),
            Key::Esc => {
                self.overlay = Overlay::None;
                self.focus = Focus::Editor;
            }
            _ => {}
        }
    }

    pub(super) fn on_find_book_key(&mut self, key: Key) {
        let Overlay::FindBook {
            query,
            with,
            on_with,
            hits,
            sel,
            confirm,
        } = &mut self.overlay
        else {
            return;
        };
        if *confirm {
            match key {
                Key::Char('y') | Key::Char('Y') => {
                    let (q, w) = (query.clone(), with.clone().unwrap_or_default());
                    self.overlay = Overlay::None;
                    self.replace_in_book(&q, &w);
                }
                _ => *confirm = false,
            }
            return;
        }
        let mut changed = false;
        match key {
            Key::Char(_)
            | Key::Backspace
            | Key::Delete
            | Key::Left
            | Key::Right
            | Key::Home
            | Key::End => {
                if *on_with {
                    let w = with.get_or_insert_with(String::new);
                    line::edit(w, &mut self.caret, key, 200, |_| true);
                } else {
                    let before = query.clone();
                    line::edit(query, &mut self.caret, key, 200, |_| true);
                    changed = *query != before;
                }
            }
            Key::Tab | Key::BackTab => {
                if with.is_none() {
                    *with = Some(String::new());
                }
                *on_with = !*on_with;
                self.caret = None;
            }
            k if list_nav(k, sel, hits.len(), TYPED) => {}
            // Like the bar in a scene: Enter in the replace box changes the
            // highlighted match and leaves the rest (Ctrl-R is all of them).
            Key::Enter if *on_with => {
                if let (Some(h), Some(w)) = (hits.get(*sel).cloned(), with.clone()) {
                    let q = query.clone();
                    self.replace_hit(&h, &q, &w);
                    changed = true;
                }
            }
            Key::Enter => {
                if let Some(h) = hits.get(*sel).cloned() {
                    self.go_to_hit(&h.path, h.line, h.start, h.end);
                }
            }
            Key::Esc => {
                self.overlay = Overlay::None;
                self.book_find = None;
            }
            _ => {}
        }
        if changed {
            self.look_in_book();
        }
    }
}

/// How wide the names in front of the fields are: short ones in a narrow
/// window, so there's room left to type in.
fn label(body: Rect) -> u16 {
    if body.width < 44 { 6 } else { 14 }
}

/// What to find and, once it's asked for, what to put in its place. A click
/// on the other field goes there. `right` ends the first row.
fn fields(
    f: &mut Frame,
    app: &App,
    body: Rect,
    (query, with, on_with): (&str, Option<&str>, bool),
    right: Span<'static>,
    t: &Theme,
) -> u16 {
    let col = label(body);
    let mut row = |n: u16, name: &str, buf: &str, ghost: &str, active: bool, keep: u16| {
        let at = kit::line_of(body, n);
        let style = Style::default().fg(if active { t.accent } else { t.text });
        f.render_widget(Span::styled(name.to_string(), style), at);
        let field = Rect {
            x: (at.x + col).min(at.right()),
            width: at.width.saturating_sub(col + keep),
            ..at
        };
        kit::Field {
            buf,
            caret: app.caret,
            ghost,
            active,
            ..Default::default()
        }
        .draw(f, field, t);
        if !active {
            app.lands(at, kit::press(KeyCode::Tab));
        }
    };
    // How many there are gives way to the words themselves.
    let keep = match right.width() as u16 {
        n if n > 0 && col + n + 14 <= body.width => n + 2,
        _ => 0,
    };
    row(0, "Find", query, "a word, or a few", !on_with, keep);
    let mut rows = 1;
    if let Some(with) = with {
        let name = if col > 12 { "Replace with" } else { "With" };
        row(1, name, with, "nothing: it goes", on_with, keep);
        rows = 2;
    }
    if keep > 0 {
        let at = kit::line_of(body, 0);
        f.render_widget(
            right,
            Rect::new(at.right() - keep + 2, at.y, keep - 2, at.height),
        );
    }
    rows
}

/// How closely it looks: two boxes to tick, each with its key.
fn closely(f: &mut Frame, app: &App, at: Rect, t: &Theme) {
    let o = app.find_opts;
    let boxes = |long: bool| {
        let words = |full: &'static str, short| if long { full } else { short };
        [
            (o.whole_words, words("whole words only", "whole words"), 'w'),
            (o.match_case, words("same capitals", "capitals"), 'e'),
        ]
        .map(|(on, words, key)| {
            let line = Line::from(vec![
                kit::tick(on, t),
                Span::styled(words, Style::default().fg(t.text)),
                Span::raw(if long { "  " } else { " " }),
                Span::styled(
                    format!("Ctrl-{}", key.to_ascii_uppercase()),
                    crate::hint::key_style(t),
                ),
            ]);
            (line, key)
        })
    };
    // Under the fields, else from the edge, else in fewer words.
    let col = label(at);
    let wide = |b: &[(Line, char); 2], gap| (b[0].0.width() + b[1].0.width()) as u16 + gap;
    let (boxes, mut x, gap) = match (boxes(true), boxes(false)) {
        (long, _) if wide(&long, 4) + col <= at.width => (long, at.x + col, 4),
        (long, _) if wide(&long, 4) <= at.width => (long, at.x, 4),
        (_, short) => (short, at.x, 3),
    };
    for (line, key) in boxes {
        let w = (line.width() as u16).min(at.right().saturating_sub(x));
        let r = Rect::new(x, at.y, w, at.height);
        f.render_widget(line, r);
        let press = KeyEvent::new(KeyCode::Char(key), KeyModifiers::CONTROL);
        app.lands(r, Hit::Key(press));
        x = (x + w + gap).min(at.right());
    }
}

/// Nothing found the way it was asked for, but there'd be some on a looser
/// look: say so, since a missed capital looks just like a missing word.
fn looser(n: usize) -> String {
    match n {
        1 => "1 comes close: untick a box to see it.".into(),
        n => format!("{} come close: untick a box to see them.", thousands(n)),
    }
}

pub(super) fn draw_find(f: &mut Frame, app: &App, area: Rect, t: &Theme) {
    let Overlay::Find {
        query,
        with,
        on_with,
        ..
    } = &app.overlay
    else {
        return;
    };
    let pos = app.find_position(query);
    let more = match pos.as_str() {
        "no matches" => app.scene_matches_loosely(query),
        _ => 0,
    };
    let m = app.mod_label();
    let foot = if *on_with {
        format!("Enter replace it   {m}R all in this scene   ↑↓ another   Tab back   Esc close")
    } else if with.is_some() {
        format!("Enter next   ↑ previous   Tab replace   {m}R all in this scene   Esc close")
    } else {
        format!("Enter next   ↑ previous   Tab replace   {m}F the whole book   Esc close")
    };
    let body = kit::Sheet {
        title: "FIND IN THIS SCENE",
        foot: &foot,
        rows: 2 + u16::from(with.is_some()) + u16::from(more > 0),
        ..Default::default()
    }
    .open_low(f, app, area, app.rect_editor, t);
    let none = pos == "no matches";
    let right = Span::styled(pos, Style::default().fg(if none { t.warn } else { t.sun }));
    let n = fields(f, app, body, (query, with.as_deref(), *on_with), right, t);
    closely(f, app, kit::line_of(body, n), t);
    if more > 0 {
        let at = kit::line_of(body, n + 1);
        let words = truncate(&looser(more), at.width as usize);
        f.render_widget(Span::styled(words, Style::default().fg(t.dim)), at);
    }
}

/// A row of what was found: the scene it's in, or one match.
enum Found<'a> {
    Scene(&'a str, usize),
    Match(usize),
}

pub(super) fn draw_find_book(f: &mut Frame, app: &App, area: Rect, t: &Theme) {
    let Overlay::FindBook {
        query,
        with,
        on_with,
        hits,
        sel,
        confirm,
    } = &app.overlay
    else {
        return;
    };
    // What was found, under the scene it's in.
    let mut rows: Vec<Found> = Vec::new();
    let mut scenes = 0;
    for (i, h) in hits.iter().enumerate() {
        if i == 0 || hits[i - 1].path != h.path {
            let here = hits[i..].iter().take_while(|x| x.path == h.path).count();
            rows.push(Found::Scene(&h.place, here));
            scenes += 1;
        }
        rows.push(Found::Match(i));
    }
    let m = app.mod_label();
    let ask = format!(
        "Replace {} in {} with “{}”? The scenes as they are now go into their history first.",
        count(hits.len(), "match"),
        count(scenes, "scene"),
        with.as_deref().unwrap_or_default()
    );
    let (says, foot) = if *confirm {
        let all = match hits.len() {
            1 => "y replace it".to_string(),
            n => format!("y replace all {}", thousands(n)),
        };
        (ask, format!("{all}   Esc not now"))
    } else {
        let says = "Every scene and every note. Enter goes to the place it's in.";
        let foot = if *on_with {
            format!("↑↓ choose   Enter replace it   {m}R replace all   Tab back   Esc close")
        } else if with.is_some() {
            format!("↑↓ choose   Enter go there   Tab replace   {m}R replace all   Esc close")
        } else {
            "↑↓ choose   Enter go there   Tab replace   Esc close".to_string()
        };
        (says.to_string(), foot)
    };
    let body = kit::Sheet {
        title: "FIND IN THE WHOLE BOOK",
        says: &says,
        foot: &foot,
        width: 104,
        rows: 26,
    }
    .open(f, app, area, t);
    let right = match (query.is_empty(), hits.len()) {
        (true, _) => Span::raw(""),
        (_, 0) => Span::styled("no matches", Style::default().fg(t.warn)),
        (_, n) => Span::styled(
            format!("{} in {}", count(n, "match"), count(scenes, "scene")),
            Style::default().fg(t.sun),
        ),
    };
    let n = fields(f, app, body, (query, with.as_deref(), *on_with), right, t);
    closely(f, app, kit::line_of(body, n), t);
    let y = (body.y + n + 2).min(body.bottom());
    let list = Rect::new(body.x, y, body.width, body.bottom() - y);
    if hits.is_empty() {
        let words = match (query.is_empty(), app.looser) {
            (true, _) => "Type a word, and every place it's in shows up here.".to_string(),
            (_, 0) => "Not in this book. Fewer letters find more.".to_string(),
            (_, n) => format!("Nothing just like that, but {}", looser(n)),
        };
        kit::nothing(f, list, &words, t);
        return;
    }
    let room = list.height as usize;
    let at = rows
        .iter()
        .position(|r| matches!(r, Found::Match(i) if i == sel))
        .unwrap_or(0);
    // The first match of a scene brings the scene's name with it.
    let first = kit::first_shown(at, rows.len(), room).min(at.saturating_sub(1));
    let w = list.width as usize;
    for (n, r) in rows.iter().skip(first).take(room).enumerate() {
        let spot = kit::line_of(list, n as u16);
        let line = match r {
            Found::Scene(place, here) => {
                let here = thousands(*here);
                let name = truncate(place, w.saturating_sub(here.len() + 2));
                let gap = w.saturating_sub(width(&name) + here.len());
                Line::from(vec![
                    Span::styled(name, Style::default().fg(t.accent)),
                    Span::styled(format!("{:gap$}{here}", ""), Style::default().fg(t.dim)),
                ])
            }
            Found::Match(i) => {
                app.lands(spot, Hit::Choose(*i));
                in_context(&hits[*i], w, i == sel, t)
            }
        };
        f.render_widget(line, spot);
    }
    kit::thumb(f, list, first, rows.len(), t);
}

/// A match with the words around it, cut between words and never inside one.
fn in_context<'a>(h: &grimoire_core::search::Hit, w: usize, on: bool, t: &Theme) -> Line<'a> {
    let chars: Vec<char> = h.text.chars().collect();
    let (from, to) = (h.start.min(chars.len()), h.end.min(chars.len()));
    let hit: String = chars[from..to].iter().collect();
    let room = w.saturating_sub(4 + width(&hit) + 2);
    let words = |c: &[char]| c.iter().collect::<String>();
    let before = words(&chars[..from]);
    let lead = if width(&before) <= room / 3 {
        before
    } else {
        let cut = tail(&before, room / 3);
        let cut = cut.trim_start_matches('…');
        match cut.find(' ') {
            Some(i) => format!("…{}", &cut[i + 1..]),
            None => format!("…{cut}"),
        }
    };
    let after = words(&chars[to..]);
    let left = room.saturating_sub(width(&lead));
    let rest = if width(&after) <= left {
        after
    } else {
        let cut = truncate(&after, left);
        let cut = cut.trim_end_matches('…');
        match cut.rfind(' ') {
            Some(i) => format!("{}…", &cut[..i]),
            None => format!("{cut}…"),
        }
    };
    let text = Style::default().fg(t.text);
    let mut line = Line::from(vec![
        kit::mark(on, t),
        Span::raw("  "),
        Span::styled(lead, text),
        Span::styled(hit, text.bg(t.wash(t.sun))),
        Span::styled(rest, text),
    ]);
    if on {
        let pad = w.saturating_sub(line.width());
        line.push_span(Span::raw(" ".repeat(pad)));
        line = line.style(Style::default().bg(t.sel));
    }
    line
}
