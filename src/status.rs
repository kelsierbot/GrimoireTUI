//! The bottom row: how the book stands on the left, what to press on the
//! right, with the help and the way out always last. A message takes the
//! left side until the writer goes on, and one too long for it is written over
//! the rows above, so no message is ever cut in the middle.

use crate::app::click::Hit;
use crate::app::{App, Focus, Overlay, SaveState};
use crate::hint::{self, hint_line};
use crate::palette::Action;
use crate::text::{count, thousands, truncate, width, wrap_words};
use crate::theme::Theme;
use grimoire_core::project::{Area, Kind};
use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use ratatui::widgets::Clear;
use std::time::{Duration, Instant};

/// The most rows a long message takes over the desk. `F10` shows the rest.
const MESSAGE_ROWS: usize = 4;
/// How wide the bar of words against the target is.
const BAR: usize = 10;

/// One thing the left side says. In a narrow window the ones with the lowest
/// `keep` go first.
struct Piece {
    spans: Vec<Span<'static>>,
    keep: u8,
    hit: Option<Hit>,
}

impl Piece {
    fn new(keep: u8, words: String, style: Style) -> Self {
        Piece {
            spans: vec![Span::styled(words, style)],
            keep,
            hit: None,
        }
    }

    fn width(&self) -> usize {
        self.spans.iter().map(Span::width).sum()
    }
}

/// The message that's up: when it came, and whether the writer has gone on
/// since, with a key, a click or a paste.
pub(crate) struct Said {
    words: String,
    pub(crate) at: Instant,
    gone_on: bool,
}

impl Said {
    /// It was up long enough to read: a moment to see it, and a fifth of a
    /// second for each word.
    fn read(&self) -> bool {
        let words = self.words.split_whitespace().count() as u64;
        self.at.elapsed() >= Duration::from_millis(2000 + 200 * words)
    }
}

impl App {
    /// Once there was time to read it and the writer has gone on, a message
    /// gives the row back to the word count and "saved". With nobody at the
    /// desk it waits.
    pub(crate) fn tick_message(&mut self) {
        match &self.said {
            Some(said) if said.words == self.msg => {
                if said.gone_on && said.read() {
                    self.hush();
                }
            }
            _ => {
                self.said = (!self.msg.is_empty()).then(|| Said {
                    words: self.msg.clone(),
                    at: Instant::now(),
                    gone_on: false,
                });
            }
        }
    }

    /// The writer goes on: a key, a click or a paste, before it does anything.
    pub(crate) fn go_on(&mut self) {
        if let Some(said) = &mut self.said {
            said.gone_on = true;
        }
        self.tick_message();
    }

    /// Put the message away. `F10` still has it.
    pub(crate) fn hush(&mut self) {
        self.said = None;
        if !self.msg.is_empty() {
            self.last_msg = std::mem::take(&mut self.msg);
        }
    }
}

pub(crate) fn draw(f: &mut Frame, app: &App, area: Rect, t: &Theme) {
    let room = area.width as usize;
    let mut keys = app.hints();
    let least = |keys: &str| width(&hint::row(keys, 0)) + 4;
    // The rest of a message that is too long for the desk comes before the
    // numbers, in any window.
    let mut must = 0;
    let msg = app.msg.trim();
    let mut pieces = standing(app, t);
    if !msg.is_empty() {
        let beside = room.saturating_sub(least(&keys));
        let said = Style::default().fg(t.accent);
        if width(msg) <= beside {
            // What must not be missed stays, if there's room for both.
            pieces.retain(|p| p.keep == 9);
            pieces.push(Piece::new(8, msg.to_string(), said));
            let all: usize = pieces.iter().map(|p| p.width() + 2).sum();
            if all > beside + 2 {
                pieces.retain(|p| p.keep == 8);
            }
        } else if message(f, app, area, msg, t) {
            let rest = "F10 the whole message  ";
            keys = format!("{rest}{keys}");
            must = width(rest);
        }
    }
    let left = room.saturating_sub(least(&keys) + must);
    while pieces.len() > 1 && pieces.iter().map(|p| p.width() + 2).sum::<usize>() > left + 2 {
        let low = (0..pieces.len()).min_by_key(|&i| pieces[i].keep);
        pieces.remove(low.unwrap_or(0));
    }
    let mut x = area.x + 1;
    for p in pieces {
        let w = (p.width() as u16).min(area.right().saturating_sub(x));
        let at = Rect::new(x, area.y, w, 1);
        f.render_widget(Line::from(p.spans), at);
        if let Some(hit) = p.hit {
            app.lands(at, hit);
        }
        x = (x + w + 2).min(area.right());
    }
    // A box names its own keys, and the desk's don't work under it.
    if matches!(app.overlay, Overlay::None) {
        keys_at_right(f, app, area, x, &keys, t);
    }
}

/// The keys at the right end of a row, as many as fit after `x`.
fn keys_at_right(f: &mut Frame, app: &App, area: Rect, x: u16, keys: &str, t: &Theme) {
    let used = (x - area.x) as usize;
    let shown = hint::row(keys, (area.width as usize).saturating_sub(used + 1));
    let w = (width(&shown) as u16 + 1).min(area.width);
    let at = Rect::new(area.right() - w, area.y, w, 1);
    f.render_widget(hint_line(&shown, t), at);
    for (r, key) in hint::spots(&shown, at.x, at.y, at.right()) {
        app.lands(r, Hit::Key(key));
    }
}

/// A row that's up in place of the numbers while something is going on:
/// what it is, what there is to say about it (the last of it gives way
/// first), and its keys.
pub(crate) fn draw_row(
    f: &mut Frame,
    app: &App,
    area: Rect,
    words: &[&str],
    keys: &str,
    t: &Theme,
) {
    let room = (area.width as usize).saturating_sub(width(&hint::row(keys, 0)) + 4);
    let mut words = words.to_vec();
    while words.len() > 1 && words.iter().map(|w| width(w) + 2).sum::<usize>() > room + 2 {
        words.pop();
    }
    let mut x = area.x + 1;
    for (i, w) in words.iter().enumerate() {
        let ink = if i == 0 { t.accent } else { t.dim };
        let w = truncate(w, room);
        let at = Rect::new(x, area.y, area.right().saturating_sub(x), 1);
        f.render_widget(Span::styled(w.clone(), Style::default().fg(ink)), at);
        x = (x + width(&w) as u16 + 2).min(area.right());
    }
    keys_at_right(f, app, area, x, keys, t);
}

/// A message too long for the row, over the rows above it. True when even
/// those don't hold it all.
fn message(f: &mut Frame, app: &App, area: Rect, msg: &str, t: &Theme) -> bool {
    let room = (area.width as usize).saturating_sub(2);
    let mut lines = wrap_words(msg, room);
    let most = MESSAGE_ROWS.min(area.y.saturating_sub(1) as usize);
    let more = lines.len() > most;
    if more {
        lines.truncate(most);
        if let Some(last) = lines.last_mut() {
            *last = truncate(&format!("{last} …"), room);
        }
    }
    let h = lines.len() as u16 + 1;
    let at = Rect::new(area.x, area.y - h, area.width, h);
    f.render_widget(Clear, at);
    app.lands(at, Hit::Hush);
    let rule = "─".repeat(area.width as usize);
    f.render_widget(
        Span::styled(rule, Style::default().fg(t.accent)),
        Rect { height: 1, ..at },
    );
    for (i, l) in lines.into_iter().enumerate() {
        f.render_widget(
            Span::styled(l, Style::default().fg(t.accent)),
            Rect::new(at.x + 1, at.y + 1 + i as u16, at.width - 1, 1),
        );
    }
    more
}

/// How the book stands: its words, today's, a sprint, and whether anything
/// waits for the writer or for the disk.
fn standing(app: &App, t: &Theme) -> Vec<Piece> {
    let dim = Style::default().fg(t.dim);
    let progress = || Some(Hit::Do(Action::Progress));
    let mut out = Vec::new();
    if app.focus_mode {
        // Focus mode keeps to the scene: its name, its words, and today's.
        if let Some(n) = app.open.map(|i| &app.project.nodes[i]) {
            let accent = Style::default().fg(t.accent);
            out.push(Piece::new(3, truncate(&n.title, 40), accent));
            out.push(Piece::new(4, count(n.words(), "word"), dim));
        }
    } else {
        let total = app.project.total_words();
        let target = app.project.meta.target_words;
        let mut words = Piece::new(5, thousands(total), Style::default().fg(t.text));
        words.spans.push(Span::styled(
            match target {
                0 if total == 1 => " word".into(),
                0 => " words".into(),
                _ => format!(" of {} words", thousands(target)),
            },
            dim,
        ));
        words.hit = progress();
        out.push(words);
        if target > 0 {
            out.push(Piece {
                spans: crate::ui::bar(total as f64 / target as f64, BAR, t).to_vec(),
                keep: 2,
                hit: progress(),
            });
        }
    }
    let today = app.today_words();
    let many = thousands(today.unsigned_abs() as usize);
    let goal = app.project.meta.daily_target as i64;
    let mut piece = Piece::new(
        4,
        format!("{}{many} today", if today < 0 { "−" } else { "" }),
        if goal > 0 && today >= goal {
            Style::default().fg(t.accent)
        } else {
            dim
        },
    );
    piece.hit = progress();
    out.push(piece);

    if let Some((label, reached)) = app.sprint_label() {
        let ink = if reached { t.accent } else { t.sun };
        out.push(Piece::new(7, label, Style::default().fg(ink)));
    }

    let warn = Style::default().fg(t.warn);
    // Two versions of a scene are waiting to be settled: say so everywhere,
    // focus mode too, until they are.
    let conflicts = app.conflicts().len();
    if conflicts > 0 {
        let mut p = Piece::new(9, format!("⚠ {}", count(conflicts, "conflict")), warn);
        p.hit = Some(Hit::Do(Action::Conflicts));
        out.push(p);
    }

    // Autosave keeps this quiet: a dim note while a change waits to be
    // written, a brief tick once it is, and red only when saving failed.
    let dirty = app.project.dirty_count();
    let quick = Duration::from_secs(3);
    out.extend(match &app.save_state {
        SaveState::Failed(_) if dirty > 0 => {
            Some(Piece::new(9, format!("● {dirty} not saved"), warn))
        }
        // Held until a file can be read again: kept, not failed.
        SaveState::Waiting(_) if dirty > 0 => Some(Piece::new(
            9,
            format!("◌ {dirty} waiting"),
            Style::default().fg(t.sun),
        )),
        _ if dirty > 0 => Some(Piece::new(6, "○ saving".into(), dim)),
        SaveState::Saved(at) if at.elapsed() < quick => Some(Piece::new(6, "✓ saved".into(), dim)),
        _ => None,
    });
    out
}

impl App {
    /// The keys worth knowing where you are, the most useful first. The last
    /// two are always the help and what Esc does.
    pub fn hints(&self) -> String {
        let m = self.mod_label();
        let selecting = self.focus == Focus::Editor && self.editor.has_selection();
        let mut keys: Vec<String> = match self.focus {
            _ if selecting => vec![
                format!("{m}C copy"),
                format!("{m}X cut"),
                format!("{m}I italic"),
                format!("{m}B bold"),
            ],
            Focus::Tree => self.tree_hints(),
            Focus::Editor if self.focus_mode => vec![format!("{m}D leave focus mode")],
            Focus::Editor => Vec::new(),
            Focus::Beside => vec!["Enter write in this one".into(), "↑↓ scroll".into()],
            Focus::Codex => vec![
                "Enter go to the scene".into(),
                "↑↓ choose".into(),
                "o open the note".into(),
            ],
            Focus::Clearing => vec![
                if self.pomo.running() {
                    "Enter pause".into()
                } else {
                    "Enter start".into()
                },
                "r start over".into(),
                "←→ change the picture".into(),
            ],
            Focus::Music => vec![
                "Space play or pause".into(),
                "[ ] track".into(),
                "Enter the player".into(),
                "+/- volume".into(),
            ],
        };
        if !selecting {
            let anything = format!("{m}K find anything");
            if self.focus == Focus::Editor {
                keys.push(anything);
                if !self.focus_mode {
                    keys.push(format!("{m}D focus mode"));
                    keys.push("Shift-Tab to the outline".into());
                    keys.push("F8 spelling".into());
                    keys.push(format!("{m}F find"));
                    keys.push(format!("{m}T notes"));
                }
            } else {
                keys.extend(self.next_pane().map(|name| format!("Tab to {name}")));
                keys.push(anything);
            }
            if self.focus == Focus::Tree {
                keys.push("b corkboard".into());
            }
        }
        keys.push("F1 help".into());
        keys.push(
            if selecting {
                "Esc unselect"
            } else if self.codex.is_some() {
                "Esc close note"
            } else if self.beside.is_some() {
                "Esc close beside"
            } else {
                "Esc menu"
            }
            .into(),
        );
        keys.join("  ")
    }

    /// The outline's keys, for the row that's picked. The ones that make
    /// things are on the outline's own bottom edge.
    fn tree_hints(&self) -> Vec<String> {
        let own = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        let Some(i) = self.visible.get(self.sel).copied() else {
            return Vec::new();
        };
        // In the Trash, putting back matters more than making.
        if self.selection_in_trash() {
            return own(&["u restore", "d delete for good"]);
        }
        let n = &self.project.nodes[i];
        let open = if n.expanded {
            "Enter fold"
        } else {
            "Enter unfold"
        };
        // On the Trash itself, the one thing to do is empty it.
        if self.project.in_trash(i) {
            return own(&[open, "d empty the Trash"]);
        }
        // A Template Sheet is there to be copied and filled in.
        if n.kind == Kind::Scene && n.area == Area::Templates {
            return own(&["f fill in a copy", "Enter open"]);
        }
        let open = if n.kind == Kind::Scene {
            "Enter open"
        } else {
            open
        };
        own(&[open, "r rename", "d delete"])
    }

    /// What Tab goes to from here, in words.
    fn next_pane(&self) -> Option<&'static str> {
        Some(match self.pane_after(true)? {
            Focus::Tree => "the outline",
            Focus::Editor => "the page",
            Focus::Codex => "the note",
            Focus::Beside => "the scene beside",
            Focus::Clearing => "the timer",
            Focus::Music => "the music",
        })
    }
}
