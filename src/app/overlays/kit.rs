//! What every box is made of, so they all work alike: a title, one plain
//! sentence, the choice, and along the foot the keys, with the way back
//! always at the right. A click on a hint presses its key, and a click on a
//! row picks it.

use super::*;
use crate::app::click::Hit;
use crate::hint;
use crate::text::{tail, width};
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

/// The columns a box spends on its border and the air inside it.
pub(super) const EDGES: u16 = 4;
/// The rows a box takes around its body: its border, its foot and the line
/// above that.
const FRAME: u16 = 4;

/// A box, before it's drawn.
#[derive(Default)]
pub(super) struct Sheet<'a> {
    pub title: &'a str,
    /// One sentence that says what the box is for. Wrapped; the first thing
    /// a short window gives up.
    pub says: &'a str,
    /// The keys, two spaces between them.
    pub foot: &'a str,
    pub width: u16,
    /// How many rows the body would like. It gets fewer in a short window.
    pub rows: u16,
}

impl Sheet<'_> {
    /// Draw the frame in the middle of the screen, and give back the room
    /// for the body: a column of air is already left at either side.
    pub fn open(&self, f: &mut Frame, app: &App, area: Rect, t: &Theme) -> Rect {
        self.open_at(f, app, area, None, t)
    }

    /// The same as a bar along the bottom of a page, as wide as it is: for
    /// what must leave the words in sight.
    pub fn open_low(&self, f: &mut Frame, app: &App, area: Rect, page: Rect, t: &Theme) -> Rect {
        self.open_at(f, app, area, Some(page), t)
    }

    fn open_at(&self, f: &mut Frame, app: &App, area: Rect, low: Option<Rect>, t: &Theme) -> Rect {
        let w = match low {
            Some(page) => page.width.saturating_add(EDGES),
            None => self.width,
        }
        .min(area.width);
        let room = w.saturating_sub(EDGES) as usize;
        let says = wrap_words(self.says, room);
        let in_help = matches!(app.overlay, Overlay::Help { .. });
        let foot = hint::foot(self.foot, room, !in_help);
        let foot_h = foot.len() as u16;
        // Border, foot and the line above it, then the body.
        let least = 3 + foot_h + self.rows;
        let says_h = match says.len() as u16 {
            0 => 0,
            n if least + n < area.height => n + 1,
            _ => 0,
        };
        // With room to spare, the body gets a row of air above and below.
        let air = u16::from(low.is_none() && least + says_h + 4 <= area.height);
        let h = (least + says_h + 2 * air).min(area.height);
        let frame = match low {
            Some(page) => Rect::new(
                page.x.saturating_sub(EDGES / 2),
                page.bottom().saturating_sub(h).max(area.y),
                w,
                h,
            )
            .intersection(area),
            None => centred(area, w, h),
        };
        f.render_widget(Clear, frame);
        f.render_widget(pane_block(self.title, true, t), frame);
        way_out(f, app, frame, self.title, t);
        let inner = Rect {
            x: frame.x + 2.min(frame.width),
            y: frame.y + 1.min(frame.height),
            width: frame.width.saturating_sub(EDGES),
            height: frame.height.saturating_sub(2),
        };
        if inner.width == 0 || inner.height == 0 {
            return Rect::default();
        }
        // The foot, under a hairline.
        let foot_h = foot_h.min(inner.height);
        let foot_y = inner.bottom() - foot_h;
        for (i, row) in foot.iter().rev().take(foot_h as usize).rev().enumerate() {
            foot_row(f, app, inner, foot_y + i as u16, row, t);
        }
        if foot_y > inner.y {
            hairline(f, frame, foot_y - 1, t);
        }
        // What the box is for.
        for (i, l) in says
            .iter()
            .enumerate()
            .take(says_h.saturating_sub(1) as usize)
        {
            f.render_widget(
                Span::styled(l.clone(), Style::default().fg(t.text)),
                Rect::new(inner.x, inner.y + air + i as u16, inner.width, 1),
            );
        }
        let top = inner.y + air + says_h;
        Rect::new(
            inner.x,
            top,
            inner.width,
            foot_y.saturating_sub(1 + air).saturating_sub(top),
        )
    }
}

/// The way out for a mouse, where a mouse looks for it: × at the right end
/// of a box's top border.
pub(super) fn way_out(f: &mut Frame, app: &App, frame: Rect, title: &str, t: &Theme) {
    if frame.width > width(title) as u16 + 12 && frame.height > 2 {
        let at = Rect::new(frame.right() - 4, frame.y, 3, 1);
        f.render_widget(Span::styled(" × ", Style::default().fg(t.dim)), at);
        app.lands(at, press(KeyCode::Esc));
    }
}

/// One row of a box's foot, each hint a place to click.
pub(super) fn foot_row(
    f: &mut Frame,
    app: &App,
    at: Rect,
    y: u16,
    row: &[(usize, String)],
    t: &Theme,
) {
    for (x, words) in row {
        let x = at.x + *x as u16;
        if x >= at.right() {
            continue;
        }
        let r = Rect::new(x, y, (width(words) as u16).min(at.right() - x), 1);
        f.render_widget(hint_line(words, t), r);
        for (spot, key) in hint::spots(words, x, y, at.right()) {
            app.lands(spot, Hit::Key(key));
        }
    }
}

/// A line across a box, joined to its border.
pub(super) fn hairline(f: &mut Frame, frame: Rect, y: u16, t: &Theme) {
    let line = Style::default().fg(t.border);
    let across = "─".repeat(frame.width.saturating_sub(2) as usize);
    f.render_widget(
        Span::styled(across, line),
        Rect::new(frame.x + 1, y, frame.width.saturating_sub(2), 1),
    );
    let ends = Style::default().fg(t.accent);
    f.render_widget(Span::styled("├", ends), Rect::new(frame.x, y, 1, 1));
    f.render_widget(
        Span::styled("┤", ends),
        Rect::new(frame.right().saturating_sub(1), y, 1, 1),
    );
}

/// The first row of a list to show, so that the picked one is in view with a
/// little of what comes after it.
pub(super) fn first_shown(sel: usize, len: usize, room: usize) -> usize {
    let after = (room / 4).min(2);
    (sel + 1 + after)
        .saturating_sub(room)
        .min(len.saturating_sub(room))
}

/// Where a long list is, on the box's right border: nothing when it all fits.
pub(super) fn thumb(f: &mut Frame, body: Rect, first: usize, len: usize, t: &Theme) {
    let room = body.height as usize;
    if len <= room || room == 0 {
        return;
    }
    let size = (room * room / len).max(1);
    let top = first * (room - size) / (len - room);
    let x = body.right() + 1;
    for i in 0..size {
        let at = Rect::new(x, body.y + (top + i) as u16, 1, 1).intersection(f.area());
        f.render_widget(Span::styled("┃", Style::default().fg(t.accent)), at);
    }
}

/// The mark in front of a row: ▸ on the picked one.
pub(super) fn mark(on: bool, t: &Theme) -> Span<'static> {
    Span::styled(if on { "▸ " } else { "  " }, Style::default().fg(t.accent))
}

/// How a whole row looks when it's the picked one.
pub(super) fn picked(on: bool, t: &Theme) -> Style {
    if on {
        Style::default().bg(t.sel)
    } else {
        Style::default()
    }
}

/// A row's name: bright when it's picked.
pub(super) fn name_style(on: bool, t: &Theme) -> Style {
    if on {
        Style::default().fg(t.accent).add_modifier(Modifier::BOLD)
    } else {
        Style::default().fg(t.text)
    }
}

/// "▸ What it is                    what there is to say about it", over
/// `room` columns: the name is cut before the words at the right are.
pub(super) fn row<'a>(on: bool, name: &str, right: &str, room: usize, t: &Theme) -> Line<'a> {
    let right = truncate(right, room.saturating_sub(2) * 2 / 3);
    let gap = if right.is_empty() { 0 } else { 2 };
    let left = room.saturating_sub(2 + gap + width(&right));
    Line::from(vec![
        mark(on, t),
        Span::styled(crate::text::pad(name, left + gap), name_style(on, t)),
        Span::styled(right, Style::default().fg(t.dim)),
    ])
    .style(picked(on, t))
}

/// A list down `body`, drawn by `line(row, picked, room)`. The picked row is
/// always in view, every row can be clicked, and a mark on the border shows
/// where a long list is.
pub(super) fn list<'a>(
    f: &mut Frame,
    app: &App,
    body: Rect,
    (sel, len): (usize, usize),
    click: fn(usize) -> Hit,
    t: &Theme,
    line: impl Fn(usize, bool, usize) -> Line<'a>,
) {
    let room = body.height as usize;
    let first = first_shown(sel, len, room);
    for i in first..len.min(first + room) {
        let at = Rect::new(body.x, body.y + (i - first) as u16, body.width, 1);
        f.render_widget(line(i, i == sel, body.width as usize), at);
        app.lands(at, click(i));
    }
    thumb(f, body, first, len, t);
}

/// What a group of rows is about, over the group.
pub(super) fn heading(words: &str, t: &Theme) -> Line<'static> {
    Line::styled(words.to_string(), Style::default().fg(t.accent))
}

/// The same with something said about it at the right end of the row.
pub(super) fn heading_with(left: &str, right: &str, room: usize, t: &Theme) -> Line<'static> {
    let right = truncate(right, room.saturating_sub(width(left) + 2));
    let gap = room.saturating_sub(width(left) + width(&right));
    let mut line = heading(left, t);
    line.push_span(Span::styled(
        format!("{}{right}", " ".repeat(gap)),
        Style::default().fg(t.dim),
    ));
    line
}

/// Rows under headings: a line with a number can be picked, one without is
/// a heading or the air before it. Short of room, the air goes first, and
/// then the list scrolls. Gives back where the rows in view came out, for
/// whatever more a row has on it.
pub(super) fn groups(
    f: &mut Frame,
    app: &App,
    body: Rect,
    sel: usize,
    mut rows: Vec<(Option<usize>, Line)>,
    click: impl Fn(usize) -> Hit,
    t: &Theme,
) -> Vec<(usize, Rect)> {
    let room = body.height as usize;
    while rows.len() > room {
        let air = |(i, l): &(Option<usize>, Line)| i.is_none() && l.width() == 0;
        let Some(at) = rows.iter().rposition(air) else {
            break;
        };
        rows.remove(at);
    }
    let len = rows.len();
    let at = rows.iter().position(|(i, _)| *i == Some(sel)).unwrap_or(0);
    let first = first_shown(at, len, room);
    let mut places = Vec::new();
    for (n, (i, line)) in rows.into_iter().enumerate().skip(first).take(room) {
        let place = line_of(body, (n - first) as u16);
        f.render_widget(line, place);
        if let Some(i) = i {
            app.lands(place, click(i));
            places.push((i, place));
        }
    }
    thumb(f, body, first, len, t);
    places
}

/// ↑↓ and Tab through a form's rows, round from the last to the first. The
/// caret goes to the end of whatever the new row holds.
pub(super) fn next_row(key: Key, sel: &mut usize, rows: usize, caret: &mut Option<usize>) -> bool {
    *sel = match key {
        Key::Up | Key::BackTab => (*sel + rows - 1) % rows,
        Key::Down | Key::Tab => (*sel + 1) % rows,
        _ => return false,
    };
    *caret = None;
    true
}

/// A place to type, standing out from the words around it whether or not
/// it's the one being typed in.
#[derive(Default)]
pub(super) struct Field<'a> {
    pub buf: &'a str,
    pub caret: Option<usize>,
    /// Said in the field while it's empty.
    pub ghost: &'a str,
    /// The one the keys go to.
    pub active: bool,
    /// All of it is picked: typing replaces it.
    pub picked: bool,
    /// No ground of its own until it's the one being typed in, for rows that
    /// lie close together: a stack of fields runs into one block.
    pub quiet: bool,
}

impl Field<'_> {
    pub fn draw(&self, f: &mut Frame, at: Rect, t: &Theme) {
        let at = Rect { height: 1, ..at }.intersection(f.area());
        if at.width < 4 || at.height == 0 {
            return;
        }
        let ground = if self.quiet && !self.active {
            Style::default()
        } else {
            Style::default().bg(t.sel)
        };
        f.render_widget(Block::default().style(ground), at);
        let room = at.width as usize - 2;
        let words = if self.picked && self.active {
            crate::ui::chip(t).remove_modifier(Modifier::BOLD)
        } else {
            ground.fg(t.text)
        };
        let mut spans = if self.active {
            line::spans(self.buf, self.caret, room, words, t)
        } else {
            vec![Span::styled(truncate(self.buf, room), words)]
        };
        if self.buf.is_empty() {
            spans.push(Span::styled(self.ghost.to_string(), ground.fg(t.dim)));
        }
        let inside = Rect::new(at.x + 1, at.y, room as u16, 1);
        f.render_widget(Line::from(spans), inside);
    }
}

/// The field on top of a list that typing narrows, with a row of air under
/// it. Gives back the room for the list.
pub(super) fn search(
    f: &mut Frame,
    app: &App,
    body: Rect,
    query: &str,
    ghost: &str,
    t: &Theme,
) -> Rect {
    Field {
        buf: query,
        caret: app.caret,
        ghost,
        active: true,
        ..Default::default()
    }
    .draw(f, line_of(body, 0), t);
    let y = (body.y + 2).min(body.bottom());
    Rect::new(body.x, y, body.width, body.bottom() - y)
}

/// Row `n` of a box's body, or nothing when the box is too short for it.
pub(super) fn line_of(body: Rect, n: u16) -> Rect {
    Rect::new(body.x, body.y + n, body.width, 1).intersection(body)
}

/// What a list says when there's nothing in it.
pub(super) fn nothing(f: &mut Frame, body: Rect, words: &str, t: &Theme) {
    let said: Vec<Line> = words
        .lines()
        .flat_map(|l| wrap_words(l, body.width as usize))
        .map(|l| Line::styled(l, Style::default().fg(t.dim)))
        .collect();
    f.render_widget(Paragraph::new(said), body);
}

/// What's left of `body` under its first `n` rows.
pub(super) fn below(body: Rect, n: u16) -> Rect {
    let n = n.min(body.height);
    Rect {
        y: body.y + n,
        height: body.height - n,
        ..body
    }
}

/// A row with the key that does it at its right end, in the colour of keys.
pub(super) fn keyed_row<'a>(on: bool, name: &str, key: &str, room: usize, t: &Theme) -> Line<'a> {
    let mut line = row(on, name, key, room, t);
    if !key.is_empty()
        && let Some(last) = line.spans.last_mut()
    {
        last.style = key_style(t);
    }
    line
}

/// One of a few ways to go on: what it's called, the letter that does it at
/// once (if there is one), and a sentence about what happens then.
pub(super) struct Choice<'a> {
    pub name: &'a str,
    pub key: Option<char>,
    pub about: &'a str,
}

/// The rows [`choices`] takes: one for each way, an empty one, and the
/// longest of the sentences, so a box keeps its size as the pick moves.
pub(super) fn choices_rows(all: &[Choice], room: u16) -> u16 {
    let about = all
        .iter()
        .map(|c| wrap_words(c.about, room as usize).len())
        .max();
    (all.len() + 1 + about.unwrap_or(0)) as u16
}

/// A few ways to go on: a row for each, its letter at the right end, and
/// under them what the picked one does.
pub(super) fn choices(f: &mut Frame, app: &App, body: Rect, sel: usize, all: &[Choice], t: &Theme) {
    let room = body.width as usize;
    for (i, c) in all.iter().enumerate() {
        let key = c.key.map(String::from).unwrap_or_default();
        let at = line_of(body, i as u16);
        f.render_widget(keyed_row(i == sel, c.name, &key, room, t), at);
        app.lands(at, Hit::Row(i));
    }
    let about = all.get(sel).map_or("", |c| c.about);
    let under = below(body, all.len() as u16 + 1);
    nothing(f, under, about, t);
}

/// An upright line at column `x`, as tall as `body` and on down to the line
/// that ends the box's contents, joined to the lines it meets.
pub(super) fn upright(f: &mut Frame, x: u16, body: Rect, t: &Theme) {
    let line = Style::default().fg(t.border);
    let buf = f.buffer_mut();
    let across = |buf: &ratatui::buffer::Buffer, y: u16| {
        let at = ratatui::layout::Position { x, y };
        buf.cell(at).is_some_and(|c| c.symbol() == "─")
    };
    if body.y > 0 && across(buf, body.y - 1) {
        buf.set_string(x, body.y - 1, "┬", line);
    }
    // Past the contents there may be a row of air before the line.
    let end = (body.bottom()..=body.bottom() + 1).find(|&y| across(buf, y));
    for y in body.y..end.unwrap_or(body.bottom()) {
        buf.set_string(x, y, "│", line);
    }
    if let Some(y) = end {
        buf.set_string(x, y, "┴", line);
    }
}

/// A click that presses `key`.
pub(super) fn press(key: KeyCode) -> Hit {
    Hit::Key(KeyEvent::new(key, KeyModifiers::NONE))
}

/// A box to tick, the way paper has them.
pub(super) fn tick(on: bool, t: &Theme) -> Span<'static> {
    if on {
        Span::styled("[x] ", Style::default().fg(t.accent))
    } else {
        Span::styled("[ ] ", Style::default().fg(t.dim))
    }
}

/// What one row of a form holds.
pub(super) enum Value<'a> {
    /// Words or a number, typed on the row itself. `most` is as wide as the
    /// field gets (0: all the room there is), `after` says what a number
    /// counts.
    Typed {
        buf: &'a str,
        ghost: &'a str,
        most: u16,
        after: &'a str,
        picked: bool,
    },
    /// One of a few, all of them in view.
    OneOf(&'a [&'a str], Option<usize>),
    /// One of many, only the chosen one in view.
    Pick(String),
}

impl<'a> Value<'a> {
    pub fn words(buf: &'a str, ghost: &'a str) -> Self {
        Value::Typed {
            buf,
            ghost,
            most: 0,
            after: "",
            picked: false,
        }
    }

    pub fn number(buf: &'a str, after: &'a str) -> Self {
        Value::Typed {
            buf,
            ghost: "",
            most: 9,
            after,
            picked: false,
        }
    }

    pub fn yes_no(on: bool, words: &'a [&'a str; 2]) -> Self {
        Value::OneOf(words, Some(usize::from(!on)))
    }
}

pub(super) struct Row<'a> {
    pub label: &'a str,
    pub value: Value<'a>,
    /// A sentence or two, said while the row is the picked one.
    pub about: &'a str,
}

/// A box of rows to fill in: names on the left, what each one holds beside
/// it, and under them what the picked row is for.
pub(super) struct Form<'a> {
    pub title: &'a str,
    pub says: &'a str,
    pub rows: Vec<Row<'a>>,
    pub sel: usize,
    /// What Enter and Esc do, in a word or two. An Enter that does the same
    /// as Esc needn't be said.
    pub enter: &'a str,
    pub esc: &'a str,
    pub width: u16,
}

impl Form<'_> {
    /// How many rows what's said about the picked row may take.
    const ABOUT: u16 = 2;

    /// The rows a form with `len` rows in it takes, `step` apart.
    pub const fn tall(len: u16, step: u16) -> u16 {
        (step * len).saturating_sub(step - 1) + 1 + Self::ABOUT
    }

    pub fn draw(self, f: &mut Frame, app: &App, area: Rect, t: &Theme) {
        let body = self.open(f, app, area, 0, t);
        self.fill(f, app, body, t);
    }

    /// The box around the form, at least `least` rows tall inside where the
    /// window has them. Gives back the inside.
    pub fn open(&self, f: &mut Frame, app: &App, area: Rect, least: u16, t: &Theme) -> Rect {
        let len = self.rows.len() as u16;
        let change = match self.rows.get(self.sel).map(|r| &r.value) {
            Some(Value::Typed { .. }) => "type to change it",
            _ => "←→ change it",
        };
        let enter = match self.enter {
            "" => String::new(),
            does => format!("Enter {does}   "),
        };
        // Air between the rows only when the box's own sentence has its room
        // too, and what's said about a row before the rows run out of view.
        let room = self.width.min(area.width).saturating_sub(EDGES) as usize;
        let says = match wrap_words(self.says, room).len() as u16 {
            0 => 0,
            n => n + 1,
        };
        let most = area.height.saturating_sub(FRAME + says);
        let step = if Self::tall(len, 2) > most { 1 } else { 2 };
        Sheet {
            title: self.title,
            says: self.says,
            foot: &format!("{change}   ↑↓ choose   {enter}Esc {}", self.esc),
            width: self.width,
            rows: Self::tall(len, step).max(least.min(most)),
        }
        .open(f, app, area, t)
    }

    /// The rows, and at the bottom of `body` what the picked one is for.
    /// Gives back where that is said.
    pub fn fill(&self, f: &mut Frame, app: &App, body: Rect, t: &Theme) -> Rect {
        let len = self.rows.len();
        let sel = self.sel.min(len.saturating_sub(1));
        let step = if Self::tall(len as u16, 2) > body.height {
            1
        } else {
            2
        };
        let mut under = 1 + Self::ABOUT;
        if (len as u16) + under > body.height {
            under = body.height.saturating_sub(len as u16);
        }
        let room = ((body.height - under).div_ceil(step)) as usize;
        let start = first_shown(sel, len, room);
        thumb(f, body, start, len, t);
        let label_w = self.rows.iter().map(|r| width(r.label)).max().unwrap_or(0) as u16 + 2;
        for (i, row) in self.rows.iter().enumerate().skip(start).take(room) {
            let on = i == sel;
            let at = line_of(body, (i - start) as u16 * step);
            if at.is_empty() {
                break;
            }
            app.lands(at, Hit::Go(i));
            let name = Line::from(vec![
                mark(on, t),
                Span::styled(row.label.to_string(), name_style(on, t)),
            ]);
            f.render_widget(name, at);
            let x = (at.x + 2 + label_w).min(at.right());
            let place = Rect::new(x, at.y, at.right() - x, 1);
            row.value.draw(f, app, place, (i, on), step == 1, t);
        }
        let about = Rect {
            y: body.bottom() - under.saturating_sub(1),
            height: under.saturating_sub(1),
            ..body
        };
        nothing(f, about, self.rows.get(sel).map_or("", |r| r.about), t);
        about
    }
}

/// "◂ this one ▸": what a pair of keys changes, and so does a click on it.
/// Gives back how wide it came out.
pub(super) fn arrows(
    f: &mut Frame,
    app: &App,
    at: Rect,
    words: &str,
    [back, on]: [KeyCode; 2],
    t: &Theme,
) -> u16 {
    let words = truncate(words, (at.width as usize).saturating_sub(4));
    let arrow = Style::default().fg(t.accent);
    let line = Line::from(vec![
        Span::styled("◂ ", arrow),
        Span::styled(words, Style::default().fg(t.text)),
        Span::styled(" ▸", arrow),
    ]);
    let w = (line.width() as u16).min(at.width);
    f.render_widget(line, at);
    app.lands(Rect::new(at.x, at.y, w, at.height), press(on));
    app.lands(Rect::new(at.x, at.y, w.min(2), at.height), press(back));
    w
}

impl Value<'_> {
    /// `tight`: the rows above and below touch this one.
    pub fn draw(
        &self,
        f: &mut Frame,
        app: &App,
        at: Rect,
        (i, on): (usize, bool),
        tight: bool,
        t: &Theme,
    ) {
        let dim = Style::default().fg(t.dim);
        let mut put = |x: u16, words: &str, style: Style, hit: Option<Hit>| -> u16 {
            let w = (width(words) as u16).min(at.right().saturating_sub(x));
            let r = Rect::new(x.min(at.right()), at.y, w, 1);
            f.render_widget(Span::styled(words.to_string(), style), r);
            if let Some(hit) = hit {
                app.lands(r, hit);
            }
            r.right()
        };
        match self {
            Value::OneOf(all, chosen)
                if all.iter().map(|w| width(w) + 2).sum::<usize>() <= at.width as usize =>
            {
                let mut x = at.x;
                for (j, words) in all.iter().enumerate() {
                    let this = *chosen == Some(j);
                    let style = match (this, on) {
                        (true, true) => crate::ui::chip(t).remove_modifier(Modifier::BOLD),
                        (true, false) => Style::default().fg(t.accent).bg(t.sel),
                        _ => dim,
                    };
                    // As many steps along as it is from the chosen one.
                    let from = chosen.map_or(-1, |c| c as isize);
                    let steps = j as isize - from;
                    let key = if steps < 0 {
                        KeyCode::Left
                    } else {
                        KeyCode::Right
                    };
                    let hit = Hit::On(i, key, steps.unsigned_abs());
                    x = put(x, &format!(" {words} "), style, Some(hit));
                }
            }
            Value::OneOf(all, chosen) => {
                let words = chosen.map_or("none", |c| all[c]);
                Value::Pick(words.to_string()).draw(f, app, at, (i, on), tight, t);
            }
            Value::Pick(words) => {
                let arrow = Style::default().fg(if on { t.accent } else { t.dim });
                let room = (at.width as usize).saturating_sub(4);
                let words = format!(" {} ", truncate(words, room));
                let x = put(at.x, "◂", arrow, Some(Hit::On(i, KeyCode::Left, 1)));
                let value = Style::default().fg(if on { t.accent } else { t.text });
                let x = put(x, &words, value, Some(Hit::On(i, KeyCode::Right, 1)));
                put(x, "▸", arrow, Some(Hit::On(i, KeyCode::Right, 1)));
            }
            Value::Typed {
                buf,
                ghost,
                most,
                after,
                picked,
            } => {
                let w = if *most == 0 { at.width } else { *most };
                let place = Rect::new(at.x, at.y, w.min(at.width), 1);
                put(place.right() + 2, after, dim, None);
                Field {
                    buf,
                    caret: app.caret,
                    ghost,
                    active: on,
                    picked: *picked,
                    quiet: tight,
                }
                .draw(f, place, t);
            }
        }
    }
}

/// A box that asks for one line: a name, a title, a folder. What it comes to
/// is said under the field as it's typed.
#[derive(Default)]
pub(super) struct Ask<'a> {
    pub title: &'a str,
    pub says: &'a str,
    pub buf: &'a str,
    pub ghost: &'a str,
    pub picked: bool,
    pub below: Vec<Line<'a>>,
    pub foot: &'a str,
}

impl Ask<'_> {
    pub fn draw(self, f: &mut Frame, app: &App, area: Rect, t: &Theme) {
        let under = match self.below.len() as u16 {
            0 => 0,
            n => n + 1,
        };
        let body = Sheet {
            title: self.title,
            says: self.says,
            foot: self.foot,
            width: ASK_W,
            rows: 2 + under,
        }
        .open(f, app, area, t);
        Field {
            buf: self.buf,
            caret: app.caret,
            ghost: self.ghost,
            active: true,
            picked: self.picked,
            ..Default::default()
        }
        .draw(f, body.intersection(Rect { height: 1, ..body }), t);
        for (i, l) in self.below.into_iter().enumerate() {
            let at = Rect::new(body.x, body.y + 2 + i as u16, body.width, 1);
            f.render_widget(l, at.intersection(body));
        }
    }
}

/// How wide a box is that asks for one line.
pub(super) const ASK_W: u16 = 64;

/// `words` with the first letter a capital, for a box's sentence.
pub(super) fn sentence(words: &str) -> String {
    let mut c = words.chars();
    match c.next() {
        Some(first) => first.to_uppercase().chain(c).collect(),
        None => String::new(),
    }
}

/// `p` as ~/…, cut down from the left to `room` columns.
pub(super) fn short_path(p: &Path, room: usize) -> String {
    tail(&books::pretty(p), room)
}
