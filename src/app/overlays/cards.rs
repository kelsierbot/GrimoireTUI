//! The corkboard: the book's scenes as index cards, a part at a time,
//! chapter by chapter.

use super::*;
use crate::app::click::Hit;
use crate::text::width;
use ratatui::crossterm::event::KeyCode;
use ratatui::style::Color;

/// A card is never narrower than this, border and all.
const LEAST_W: usize = 30;
/// The air between two cards.
const GAP: usize = 2;
/// What happens, over so many rows.
const SAYS_H: usize = 3;
/// A card from top to bottom: its border, what happens, and a row for whose
/// scene it is and how long.
const CARD_H: usize = SAYS_H + 3;
/// How long a card's own little bar is.
const BAR: usize = 8;

/// How many cards sit side by side in so many columns.
fn columns(room: usize) -> usize {
    ((room + GAP) / (LEAST_W + GAP)).max(1)
}

/// Where the card in column `c` starts, and how wide it is. The cards of a
/// row share all of the room, so the board ends where the box does.
fn place(c: usize, cols: usize, room: usize) -> (usize, usize) {
    let at = |c: usize| c * (room + GAP) / cols;
    (at(c), at(c + 1).saturating_sub(at(c) + GAP))
}

/// What's typed on a card: its key in the scene's file, and what that's
/// called when it's saved or undone.
fn typed_as(field: CardField, title: &str) -> (&'static str, String) {
    match field {
        CardField::Synopsis => ("synopsis", format!("what happens in {title}")),
        CardField::Pov => ("pov", format!("the point of view of {title}")),
    }
}

impl App {
    /// How many cards sit side by side: as many as fit, but not more than
    /// the longest chapter has, or half of a wide window would stay empty.
    fn cork_cols(&self, groups: &[cork::Group]) -> usize {
        let most = groups.iter().map(|g| g.cards.len()).max().unwrap_or(0);
        columns(self.screen.0.saturating_sub(kit::EDGES) as usize).min(most.max(3))
    }

    pub fn cork_scope(&self, scope: &Option<PathBuf>) -> Option<usize> {
        scope
            .as_ref()
            .and_then(|p| self.project.nodes.iter().position(|n| &n.path == p))
    }

    /// The boards there are to turn to: each part, and the whole book when
    /// that's more than one part.
    fn boards(&self) -> Vec<Option<usize>> {
        let parts = cork::parts(&self.project);
        let loose = self.project.manuscript().iter().any(|r| !parts.contains(r));
        let whole = parts.len() != 1 || loose;
        std::iter::once(None)
            .filter(|_| whole)
            .chain(parts.into_iter().map(Some))
            .collect()
    }

    pub fn open_cork(&mut self) {
        self.flush();
        let at = match self.focus {
            Focus::Editor => self.open,
            _ => self.visible.get(self.sel).copied().or(self.open),
        };
        let first = cork::parts(&self.project).first().copied();
        self.overlay = Overlay::Cork {
            scope: first.map(|i| self.project.nodes[i].path.clone()),
            sel: 0,
            pov: None,
            typing: None,
        };
        if let Some(i) = at.filter(|&i| self.project.nodes[i].in_manuscript) {
            self.cork_show(i);
        }
    }

    /// Put the board's highlight on a scene's card, or on the first card of
    /// a chapter or part. The whole book stays the whole book; the board of
    /// one part turns to the part the scene is in.
    fn cork_show(&mut self, node: usize) {
        if !self.project.nodes[node].in_manuscript {
            return;
        }
        let Overlay::Cork { scope, .. } = &self.overlay else {
            return;
        };
        let part = scope
            .as_ref()
            .and_then(|_| cork::part_of(&self.project, &self.parents, node));
        let within = |card: usize| {
            std::iter::successors(Some(card), |&i| self.parents[i]).any(|i| i == node)
        };
        let found = cork::board(&self.project, part)
            .iter()
            .flat_map(|g| &g.cards)
            .position(|c| within(c.idx));
        let part = part.map(|i| self.project.nodes[i].path.clone());
        if let Overlay::Cork { scope, sel, .. } = &mut self.overlay {
            if *scope != part {
                *scope = part;
                *sel = 0;
            }
            *sel = found.unwrap_or(*sel);
        }
    }

    /// Do something in the outline, standing on `at` there. The board comes
    /// back when it's done, or when the box that asks about it closes.
    fn leave_board_for(&mut self, at: Option<usize>, what: impl FnOnce(&mut App)) {
        let board = std::mem::replace(&mut self.overlay, Overlay::None);
        self.cork_back = Some((board, self.focus));
        self.focus = Focus::Tree;
        if let Some(i) = at {
            self.reveal(i);
        }
        what(self);
    }

    /// Write something on a card, and say so.
    fn write_on(&mut self, card: usize, key: &str, what: String, now: &str) {
        if self.change_details(card, what.clone(), |n| details::set(n, key, now)) {
            self.msg = format!("saved: {what} · {}Z takes it back", self.mod_label());
        }
    }

    pub(super) fn on_cork_key(&mut self, key: Key) {
        let Overlay::Cork { scope, sel, .. } = &self.overlay else {
            return;
        };
        let part = self.cork_scope(scope);
        let groups = cork::board(&self.project, part);
        let cols = self.cork_cols(&groups);
        let cards: Vec<&cork::Card> = groups.iter().flat_map(|g| &g.cards).collect();
        let at = (*sel).min(cards.len().saturating_sub(1));
        let card = cards.get(at).copied();
        let boards = self.boards();

        let Overlay::Cork {
            scope,
            sel,
            pov,
            typing,
        } = &mut self.overlay
        else {
            return;
        };
        *sel = at;

        if let Some((field, buf)) = typing {
            if line::edit(buf, &mut self.caret, key, 200, |_| true) {
                return;
            }
            let kept = (key == Key::Enter).then(|| (*field, std::mem::take(buf)));
            if matches!(key, Key::Enter | Key::Esc) {
                *typing = None;
            }
            if let (Some((field, words)), Some(card)) = (kept, card) {
                let (key, what) = typed_as(field, &card.title);
                self.write_on(card.idx, key, what, &words);
            }
            return;
        }

        let by = |dx, dy| cork::step(&groups, cols, at, dx, dy);
        match (key, card) {
            (Key::Esc | Key::Char('b'), _) => self.overlay = Overlay::None,
            // The next board, round and round: the parts, and all of them.
            (Key::Char(way @ ('[' | ']')), _) if boards.len() > 1 => {
                let n = boards.len();
                let on = boards.iter().position(|b| *b == part).unwrap_or(0);
                let next = boards[(on + if way == '[' { n - 1 } else { 1 }) % n];
                *scope = next.map(|i| self.project.nodes[i].path.clone());
                *sel = 0;
                self.cork_light();
            }
            // Cards come and go like scenes do in the outline. A new one goes
            // to the end of this card's chapter, a new chapter to the end of
            // the part, and then its first scene. A part with no chapters
            // starts with one.
            (Key::Char(want @ ('n' | 'c')), _) => {
                let all = cork::board_all(&self.project, part);
                let chapter = all.first().and_then(|g| g.node);
                let near = card.map(|c| c.idx).or(chapter).or(part);
                let bare =
                    card.is_none() && chapter.is_none() && !cork::parts(&self.project).is_empty();
                let want = if want == 'c' || bare {
                    New::Chapter
                } else {
                    New::Scene
                };
                self.leave_board_for(near, |app| app.start_create_by(near, want));
            }
            (_, None) => {}
            (Key::Left | Key::Char('h'), _) => *sel = by(-1, 0),
            (Key::Right | Key::Char('l'), _) => *sel = by(1, 0),
            (Key::Up | Key::Char('k'), _) => *sel = by(0, -1),
            (Key::Down | Key::Char('j'), _) => *sel = by(0, 1),
            (Key::Home, _) => *sel = 0,
            (Key::End, _) => *sel = cards.len() - 1,
            // One person's scenes, then the next person's, then everyone's.
            (Key::Char('p'), _) => {
                let all = cork::povs(&groups);
                let next = match pov.as_ref() {
                    None => 0,
                    Some(p) => all
                        .iter()
                        .position(|x| cork::same_name(x, p))
                        .map_or(all.len(), |i| i + 1),
                };
                *pov = all.get(next).cloned();
                self.cork_light();
            }
            (Key::Char('s'), Some(card)) => {
                let next = cork::next_status(card.status.as_deref());
                let what = format!("the status of {}", card.title);
                self.write_on(card.idx, "status", what, next);
            }
            (Key::Char('e'), Some(card)) => {
                let now = card.synopsis.clone().unwrap_or_default();
                *typing = Some((CardField::Synopsis, now));
                self.caret = None;
            }
            (Key::Char('v'), Some(card)) => {
                *typing = Some((CardField::Pov, card.pov.clone().unwrap_or_default()));
                self.caret = None;
            }
            (Key::Enter, Some(card)) => {
                self.overlay = Overlay::None;
                self.reveal(card.idx);
                self.open_scene(card.idx);
            }
            (Key::Char('i'), Some(card)) => {
                self.leave_board_for(Some(card.idx), App::open_details);
            }
            (Key::Char('r'), Some(card)) => {
                self.leave_board_for(Some(card.idx), App::start_rename);
            }
            (Key::Char('d'), Some(card)) => {
                self.leave_board_for(Some(card.idx), App::start_delete);
            }
            // The card, and its scene, one place earlier or later.
            (Key::Char(way @ ('<' | '>' | ',' | '.')), Some(card)) => {
                let up = matches!(way, '<' | ',');
                self.leave_board_for(Some(card.idx), |app| app.move_selected(up));
            }
            _ => {}
        }
    }

    /// With one person's scenes lit, the highlight belongs on one of them.
    /// On a board where they have none, everyone's are lit again.
    fn cork_light(&mut self) {
        let Overlay::Cork {
            scope,
            sel,
            pov: Some(pov),
            ..
        } = &self.overlay
        else {
            return;
        };
        let groups = cork::board(&self.project, self.cork_scope(scope));
        let cards: Vec<&cork::Card> = groups.iter().flat_map(|g| &g.cards).collect();
        if cards.get(*sel).is_some_and(|c| is_of(c, pov)) {
            return;
        }
        let first = cards.iter().position(|c| is_of(c, pov));
        if let Overlay::Cork { sel, pov, .. } = &mut self.overlay {
            match first {
                Some(i) => *sel = i,
                None => *pov = None,
            }
        }
    }

    /// Ctrl-Z (`back`) and Ctrl-Y with the board up: the last thing that was
    /// changed here or in the outline, whoever was writing before.
    pub fn undo_on_board(&mut self, back: bool) {
        let Overlay::Cork {
            scope,
            sel,
            typing: None,
            ..
        } = &self.overlay
        else {
            return;
        };
        // The outline stands where the board does, so that what a step shows
        // there can be shown here.
        let card = cork::board(&self.project, self.cork_scope(scope))
            .iter()
            .flat_map(|g| &g.cards)
            .nth(*sel)
            .map(|c| c.idx);
        if let Some(i) = card {
            self.reveal(i);
        }
        self.tree_step(back);
        self.cork_follow();
    }

    /// The board's highlight goes where the outline's went: with a scene that
    /// was moved or renamed, to a new one, or beside one that's gone.
    fn cork_follow(&mut self) {
        if let Some(&now) = self.visible.get(self.sel) {
            self.cork_show(now);
        }
    }

    /// Back to the corkboard after something it asked the outline for. It
    /// gives the page back to whoever was writing when it closes.
    pub(super) fn back_to_cork(&mut self) {
        let Some((board, was)) = self.cork_back.take() else {
            return;
        };
        self.overlay = board;
        self.focus = match was {
            Focus::Editor if self.open.is_none() => Focus::Tree,
            was => was,
        };
        self.cork_follow();
    }
}

/// Whether a card is one of `who`'s scenes.
fn is_of(card: &cork::Card, who: &str) -> bool {
    card.pov.as_deref().is_some_and(|p| cork::same_name(p, who))
}

/// The keys along the foot.
fn keys(app: &App, boards: usize, empty: bool) -> String {
    let typing = matches!(
        app.overlay,
        Overlay::Cork {
            typing: Some(_),
            ..
        }
    );
    if typing {
        return "Enter keep it  Esc cancel".into();
    }
    let mut keys = if empty {
        "n first scene  c chapter".to_string()
    } else {
        "Enter open  e what happens  i details  < > move  n new scene  c chapter  d delete".into()
    };
    if boards > 1 {
        keys.push_str(&format!("  [ ] {}s", app.project.meta.part_noun()));
    }
    keys + "  Esc close"
}

pub(super) fn draw_cork(f: &mut Frame, app: &App, area: Rect, t: &Theme) {
    let Overlay::Cork {
        scope,
        sel,
        pov,
        typing,
    } = &app.overlay
    else {
        return;
    };
    let part = app.cork_scope(scope);
    // Drawn with its empty chapters too; the cards and the keys count only
    // scenes, and both number them the same way.
    let groups = cork::board_all(&app.project, part);
    let cards: Vec<&cork::Card> = groups.iter().flat_map(|g| &g.cards).collect();
    let sel = (*sel).min(cards.len().saturating_sub(1));
    let boards = app.boards().len();

    // All of the screen but the status bar, which says what a key just did.
    let area = Rect {
        height: area.height.saturating_sub(1),
        ..area
    };
    let body = kit::Sheet {
        title: "CORKBOARD",
        says: "",
        foot: &keys(app, boards, cards.is_empty()),
        width: area.width,
        rows: area.height,
    }
    .open(f, app, area, t);

    // Each person keeps one colour for the whole board.
    let povs = cork::povs(&groups);
    let inks = [t.moon, t.sun, t.bloom, t.warn, t.accent, t.text];
    let ink = |card: &cork::Card| {
        povs.iter()
            .position(|p| is_of(card, p))
            .map(|i| inks[i % inks.len()])
    };
    let now = pov
        .as_ref()
        .and_then(|x| povs.iter().position(|p| cork::same_name(x, p)));
    let people: Vec<Person> = povs
        .iter()
        .enumerate()
        .map(|(i, name)| {
            // `p` goes from one to the next, and then to everyone: a click on
            // a name is as many of them as it takes, and on the one that's
            // lit already, as many as bring everyone back.
            let (stops, all) = (povs.len() + 1, povs.len());
            let to = if now == Some(i) { all } else { i };
            Person {
                name,
                ink: inks[i % inks.len()],
                lit: now.is_none_or(|n| n == i),
                click: Hit::On(
                    sel,
                    KeyCode::Char('p'),
                    (to + stops - now.unwrap_or(all)) % stops,
                ),
            }
        })
        .collect();
    top_line(
        f,
        app,
        kit::line_of(body, 0),
        (part, boards),
        &groups,
        &people,
        t,
    );

    let body = Rect {
        y: (body.y + 2).min(body.bottom()),
        height: body.height.saturating_sub(2),
        ..body
    };
    if cards.is_empty() {
        let words = "No scenes here yet. Press n to add the first one: it gets a \
                     card here, and a page in the book.";
        kit::nothing(f, body, words, t);
        return;
    }

    // Down the board: each chapter's heading, its rows of cards, some air.
    let (room, cols) = (body.width as usize, app.cork_cols(&groups));
    // A book without chapters has nothing to head.
    let named = groups.iter().any(|g| g.node.is_some());
    let (mut y, mut heads, mut rows) = (0, Vec::new(), Vec::new());
    for g in &groups {
        if named {
            heads.push(y);
            y += 1;
        }
        for _ in 0..g.cards.len().div_ceil(cols) {
            rows.push(y);
            y += CARD_H;
        }
        y += 1;
    }
    let long = y.saturating_sub(1);
    let layout = cork::layout(&groups, cols);
    // The picked card stays about the middle, with what's around it.
    let tall = body.height as usize;
    let on_row = layout.get(sel).map_or(0, |&(_, r, _)| rows[r]);
    let first = (on_row + CARD_H / 2)
        .saturating_sub(tall / 2)
        .min(long.saturating_sub(tall))
        .min(on_row);
    kit::thumb(f, body, first, long, t);
    let shown = |y: usize| {
        y.checked_sub(first)
            .filter(|&y| y < tall)
            .map(|y| body.y + y as u16)
    };

    for (g, &y) in groups.iter().zip(&heads) {
        // A heading at the very bottom would head nothing.
        let hangs = !g.cards.is_empty() && shown(y + 1).is_none();
        if let Some(y) = shown(y).filter(|_| !hangs) {
            let at = Rect::new(body.x, y, body.width, 1);
            f.render_widget(chapter_line(app, g, part.is_none(), room, t), at);
        }
    }

    for (n, &(_, r, c)) in layout.iter().enumerate() {
        let (x, w) = place(c, cols, room);
        let card = cards[n];
        let look = Look {
            on: n == sel,
            lit: pov.as_deref().is_none_or(|p| is_of(card, p)),
            ink: ink(card),
        };
        let mut seen: Option<Rect> = None;
        for (i, line) in card_lines(app, card, w, look, t).into_iter().enumerate() {
            let Some(y) = shown(rows[r] + i) else {
                continue;
            };
            let at = Rect::new(body.x + x as u16, y, w as u16, 1);
            f.render_widget(line, at);
            seen = Some(seen.map_or(at, |s| s.union(at)));
        }
        let Some(seen) = seen else { continue };
        match typing {
            Some((field, buf)) if n == sel => type_on_card(f, app, seen, *field, buf, t),
            Some(_) => {}
            None => app.lands(seen, Hit::Row(n)),
        }
    }
}

/// Somebody who tells scenes on this board.
struct Person<'a> {
    name: &'a str,
    ink: Color,
    /// Whether their scenes are lit, alone or with everyone's.
    lit: bool,
    click: Hit,
}

/// Over the cards: which part this is, how much there is of it, and at the
/// right whose scenes they are.
fn top_line(
    f: &mut Frame,
    app: &App,
    at: Rect,
    (part, boards): (Option<usize>, usize),
    groups: &[cork::Group],
    people: &[Person],
    t: &Theme,
) {
    if at.height == 0 {
        return;
    }
    let room = at.width as usize;
    // As many names as leave the board its own.
    let wide = |n: usize| -> usize {
        let more = if n < people.len() { 3 } else { 0 };
        people[..n]
            .iter()
            .map(|p| width(p.name) + 4)
            .sum::<usize>()
            .saturating_sub(2)
            + more
    };
    let names = (0..=people.len())
        .rev()
        .find(|&n| wide(n) <= room / 2)
        .unwrap_or(0);
    let mut x = at.right() - (wide(names) as u16).min(at.width);
    let right = x;
    for p in &people[..names] {
        let w = width(p.name) as u16 + 2;
        let spot = Rect::new(x, at.y, w, 1);
        let (mark, words) = if p.lit {
            (p.ink, t.text)
        } else {
            (t.dim, t.dim)
        };
        f.render_widget(
            Line::from(vec![
                Span::styled("■ ", Style::default().fg(mark)),
                Span::styled(p.name.to_string(), Style::default().fg(words)),
            ]),
            spot,
        );
        if !app.overlay_takes_text() {
            app.lands(spot, p.click.clone());
        }
        x += w + 2;
    }
    if names < people.len() && names > 0 {
        let more = Rect::new(x, at.y, 1, 1).intersection(at);
        f.render_widget(Span::styled("…", Style::default().fg(t.dim)), more);
    }

    let title = match part {
        Some(i) => app.project.nodes[i].title.as_str(),
        None => "The whole book",
    };
    let left = Rect {
        width: (right - at.x).saturating_sub(if names > 0 { 3 } else { 0 }),
        ..at
    };
    let used = if boards > 1 {
        let back = [KeyCode::Char('['), KeyCode::Char(']')];
        kit::arrows(f, app, left, title, back, t)
    } else {
        let title = truncate(title, left.width as usize);
        let w = width(&title) as u16;
        f.render_widget(Span::styled(title, Style::default().fg(t.text)), left);
        w
    };
    let scenes: usize = groups.iter().map(|g| g.cards.len()).sum();
    let words: usize = groups.iter().flat_map(|g| &g.cards).map(|c| c.words).sum();
    let chapters = groups.iter().filter(|g| g.node.is_some()).count();
    // The most that fits: a half-said number says something else.
    let all = [
        count(chapters, "chapter"),
        count(scenes, "scene"),
        count(words, "word"),
    ];
    let free = (left.width as usize).saturating_sub(used as usize + 3);
    let said = [&all[..], &all[1..], &all[2..]]
        .iter()
        .map(|a| a.join(" · "))
        .find(|a| width(a) <= free);
    if let Some(said) = said {
        let spot = Rect::new(left.x + used + 3, at.y, free as u16, 1);
        f.render_widget(Span::styled(said, Style::default().fg(t.dim)), spot);
    }
}

/// A chapter's heading, with what's in it at the right. On the board of the
/// `whole` book it says which part it's in too.
fn chapter_line(app: &App, g: &cork::Group, whole: bool, room: usize, t: &Theme) -> Line<'static> {
    let words: usize = g.cards.iter().map(|c| c.words).sum();
    let holds = if g.cards.is_empty() {
        "no scenes yet".to_string()
    } else {
        format!(
            "{} · {}",
            count(g.cards.len(), "scene"),
            count(words, "word")
        )
    };
    let part = g
        .node
        .filter(|_| whole)
        .and_then(|i| cork::part_of(&app.project, &app.parents, i));
    let title = match (g.node, part) {
        (None, _) => "Not in a chapter".to_string(),
        (_, Some(p)) => format!("{} › {}", app.project.nodes[p].title, g.title),
        _ => g.title.clone(),
    };
    let title = truncate(&title, room.saturating_sub(width(&holds) + 2));
    kit::heading_with(&title, &holds, room, t)
}

/// How a card stands out from the others, or stands back.
#[derive(Clone, Copy)]
struct Look {
    on: bool,
    lit: bool,
    /// The colour of whoever tells the scene.
    ink: Option<Color>,
}

/// A card, row by row, `w` columns wide.
fn card_lines(app: &App, card: &cork::Card, w: usize, look: Look, t: &Theme) -> Vec<Line<'static>> {
    let fg = |c: Color| Style::default().fg(if look.lit || look.on { c } else { t.dim });
    let edge = Style::default().fg(if look.on { t.accent } else { t.border });
    // Whoever tells it has their colour down the left side, like a stripe
    // on an index card.
    let (top, side, low, spine) = match look.ink.filter(|_| look.lit) {
        Some(c) => ("┎", "┃", "┖", Style::default().fg(c)),
        None => ("┌", "│", "└", edge),
    };
    let room = w.saturating_sub(4);
    let mut out = Vec::with_capacity(CARD_H);

    // ┎─ The Flood ───────── draft ─┐
    let status = card.status.as_deref().unwrap_or_default().trim();
    let status = if status.is_empty() {
        String::new()
    } else {
        format!(" {} ", truncate(status, 12))
    };
    let title_w = room.saturating_sub(width(&status) + 3);
    let title = format!(" {} ", truncate(&card.title, title_w));
    let fill = room.saturating_sub(width(&title) + width(&status));
    out.push(Line::from(vec![
        Span::styled(top, spine),
        Span::styled("─", edge),
        Span::styled(
            title,
            if look.on {
                crate::ui::chip(t)
            } else {
                fg(t.text)
            },
        ),
        Span::styled("─".repeat(fill), edge),
        Span::styled(status.clone(), fg(status_ink(&status, t))),
        Span::styled("─┐", edge),
    ]));

    // No synopsis yet: the scene's own first line stands in, dimmed.
    let own = card.synopsis.as_deref().filter(|s| !s.trim().is_empty());
    let says = own.map_or_else(
        || first_line(&app.project.nodes[card.idx].body),
        str::to_string,
    );
    let mut says = wrap_words(&says, room);
    if says.len() > SAYS_H {
        let rest = says.split_off(SAYS_H - 1).join(" ");
        says.push(truncate(&rest, room));
    }
    says.resize(SAYS_H, String::new());
    let mut row = |inside: Vec<Span<'static>>| {
        let short = room.saturating_sub(inside.iter().map(|s| s.width()).sum());
        let mut spans = vec![Span::styled(side, spine), Span::raw(" ")];
        spans.extend(inside);
        spans.push(Span::raw(" ".repeat(short + 1)));
        spans.push(Span::styled("│", edge));
        out.push(Line::from(spans));
    };
    for l in says {
        let ink = if own.is_some() { t.text } else { t.dim };
        row(vec![Span::styled(l, fg(ink))]);
    }

    // Whose scene, and how long it is against how long it should be.
    let words = match card.target {
        Some(goal) => format!("{} of {}", thousands(card.words), count(goal, "word")),
        None => count(card.words, "word"),
    };
    // The bar says the numbers again, so it goes before the name is cut.
    let name = card.pov.as_deref().unwrap_or_default().trim();
    let mut long = Vec::new();
    if let Some(goal) = card.target
        && width(&words) + BAR + 2 + width(name).max(5) <= room
    {
        let bar = crate::ui::bar(card.words as f64 / goal as f64, BAR, t);
        long.extend(
            bar.map(|s| Span::styled(s.content, if look.lit { s.style } else { fg(t.dim) })),
        );
        long.push(Span::raw(" "));
    }
    long.push(Span::styled(words, fg(t.dim)));
    let long_w: usize = long.iter().map(|s| s.width()).sum();
    let who_w = room.saturating_sub(long_w + 1);
    let who = truncate(name, who_w);
    let gap = room.saturating_sub(width(&who) + long_w);
    let mut last = vec![
        Span::styled(who, fg(look.ink.unwrap_or(t.dim))),
        Span::raw(" ".repeat(gap)),
    ];
    last.extend(long);
    row(last);

    out.push(Line::from(vec![
        Span::styled(low, spine),
        Span::styled("─".repeat(w.saturating_sub(2)), edge),
        Span::styled("┘", edge),
    ]));
    out
}

/// How far along a scene is, in the colours the outline has for it.
fn status_ink(status: &str, t: &Theme) -> Color {
    match status.trim().to_lowercase().as_str() {
        "done" => t.bloom,
        "revised" => t.accent,
        "draft" => t.sun,
        _ => t.dim,
    }
}

/// The words being typed on the picked card, where they'll stand.
fn type_on_card(f: &mut Frame, app: &App, card: Rect, field: CardField, buf: &str, t: &Theme) {
    let inside = Rect {
        x: card.x + 1,
        y: card.y + 1,
        width: card.width.saturating_sub(2),
        height: SAYS_H as u16,
    }
    .intersection(card);
    match field {
        CardField::Pov => kit::Field {
            buf,
            caret: app.caret,
            ghost: "whose eyes? a name",
            active: true,
            ..Default::default()
        }
        .draw(
            f,
            Rect {
                y: inside.bottom(),
                height: 1,
                ..inside
            },
            t,
        ),
        CardField::Synopsis => {
            let ground = Style::default().bg(t.sel).fg(t.text);
            f.render_widget(Block::default().style(ground), inside);
            let room = inside.width.saturating_sub(2);
            let mut lines: Vec<Line> = wrap_words(&line::marked(buf, app.caret), room as usize)
                .into_iter()
                .map(Line::from)
                .collect();
            if buf.is_empty() {
                let ghost = Span::styled("what happens, in a line", Style::default().fg(t.dim));
                lines = vec![Line::from(vec![Span::raw("█"), ghost])];
            }
            // However long it gets, the row being typed on is in sight.
            let caret = lines
                .iter()
                .position(|l| l.to_string().contains(['█', '▏']))
                .unwrap_or(0);
            let first = (caret + 1).saturating_sub(SAYS_H);
            for (i, l) in lines.into_iter().skip(first).take(SAYS_H).enumerate() {
                let at = Rect::new(inside.x + 1, inside.y + i as u16, room, 1);
                f.render_widget(l.style(ground), at.intersection(inside));
            }
        }
    }
}

/// A scene's first line of prose, for a card with no synopsis.
fn first_line(body: &str) -> String {
    body.lines()
        .map(|l| l.trim().trim_start_matches('#').trim())
        .find(|l| !l.is_empty())
        .unwrap_or("")
        .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_card_without_a_synopsis_shows_the_first_line_of_prose() {
        assert_eq!(first_line("\n\n# A heading\nThe rain.\n"), "A heading");
        assert_eq!(first_line("\n  The rain came.\nMore.\n"), "The rain came.");
        assert_eq!(first_line("\n\n"), "");
    }

    /// The board ends where its box does, at every width, and no card is too
    /// narrow to read.
    #[test]
    fn the_cards_share_all_of_the_room() {
        for room in 30..300 {
            let cols = columns(room);
            let mut end = 0;
            for c in 0..cols {
                let (x, w) = place(c, cols, room);
                assert_eq!(x, if c == 0 { 0 } else { end + GAP }, "room {room}");
                assert!(w >= LEAST_W, "room {room}: a card {w} wide");
                end = x + w;
            }
            assert_eq!(end, room);
        }
    }
}
