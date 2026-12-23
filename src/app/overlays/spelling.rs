//! Spelling suggestions for one word, and near-miss spellings of names.

use super::*;
use crate::app::click::Hit;

/// The rows of the spelling popup after its suggestions.
const IGNORES: [(Ignore, &str); 3] = [
    (Ignore::Now, "Ignore for now"),
    (Ignore::Book, "Always ignore (this book)"),
    (Ignore::Everywhere, "Always ignore (every book)"),
];

/// Where the popup sits: under the word (over it when there's no room
/// below), clamped to the screen. Shared by drawing and by clicks.
struct Popup {
    frame: Rect,
    inner: Rect,
    /// How many suggestions it lists.
    n: usize,
}

impl Popup {
    /// The row a click lands on: a suggestion, or one of the ignore rows
    /// (numbered after the suggestions, as the selection is).
    fn row_at(&self, y: u16) -> Option<usize> {
        let rel = y.checked_sub(self.inner.y)? as usize;
        let gap = self.n.max(1) + 1;
        if rel < self.n {
            Some(rel)
        } else if (gap..gap + IGNORES.len()).contains(&rel) {
            Some(self.n + rel - gap)
        } else {
            None
        }
    }
}

fn popup(app: &App, area: Rect) -> Option<Popup> {
    let Overlay::Spelling {
        line,
        start,
        suggestions,
        ..
    } = &app.overlay
    else {
        return None;
    };
    let rows = app.editor.layout(app.edit_width);
    let vis = rows
        .iter()
        .position(|r| r.line == *line && *start >= r.start && *start < r.end.max(r.start + 1))
        .unwrap_or(0);
    let word_x =
        app.rect_editor.x + rows.get(vis).map_or(0, |r| start.saturating_sub(r.start)) as u16;
    let word_y = app.rect_editor.y + vis.saturating_sub(app.editor.scroll) as u16;
    let n = suggestions.len();
    // Suggestions (or "no suggestions"), a rule, the three ignores, a hint.
    let h = (n.max(1) + 1 + IGNORES.len() + 1) as u16 + 2;
    // Wide enough for its bottom row, "Enter choose   Esc close, or keep typing".
    let w = 44u16.min(area.width);
    let below = word_y + 1;
    let y = if below + h <= area.bottom().saturating_sub(1) {
        below
    } else {
        word_y.saturating_sub(h)
    };
    let x = word_x
        .saturating_sub(1)
        .min(area.right().saturating_sub(w))
        .max(area.x);
    let frame = Rect::new(x, y, w, h.min(area.height));
    let inner = pane_block("", true, &app.theme).inner(frame);
    Some(Popup { frame, inner, n })
}

impl App {
    pub(super) fn on_spelling_key(&mut self, key: Key) {
        let Overlay::Spelling {
            suggestions,
            sel,
            inline,
            ..
        } = &mut self.overlay
        else {
            return;
        };
        let (n, inline) = (suggestions.len(), *inline);
        let rows = n + IGNORES.len();
        // Clicked open, letters are for writing: only the arrows move here.
        let nav = if inline {
            Nav {
                letters: false,
                wrap: true,
                pages: false,
            }
        } else {
            LIST
        };
        if list_nav(key, sel, rows, nav) {
            return;
        }
        match key {
            Key::Char(c @ '1'..='9') if (c as usize - '1' as usize) < n => {
                self.act_spelling(c as usize - '1' as usize)
            }
            Key::Char('a') if !inline => self.act_spelling(n + 1),
            Key::Enter => {
                let i = *sel;
                self.act_spelling(i);
            }
            Key::F(8) => {
                // Leave this one and go on to the next.
                if let Overlay::Spelling { line, end, .. } = self.overlay {
                    self.overlay = Overlay::None;
                    self.editor.place(line, end);
                    self.next_spelling();
                }
            }
            Key::Esc => self.overlay = Overlay::None,
            // Anything else was meant for the prose: the popup steps aside.
            other if inline => {
                self.overlay = Overlay::None;
                self.on_editor_key(other);
            }
            _ => {}
        }
    }

    /// Do what row `i` of the popup says: take a suggestion, or ignore the
    /// word for now, in this book, or in every book.
    fn act_spelling(&mut self, i: usize) {
        let Overlay::Spelling {
            line,
            start,
            end,
            word,
            suggestions,
            ..
        } = std::mem::replace(&mut self.overlay, Overlay::None)
        else {
            return;
        };
        match suggestions.get(i) {
            Some(with) => self.apply_spelling(line, start, end, &word, with),
            None => {
                if let Some(&(scope, _)) = IGNORES.get(i - suggestions.len()) {
                    self.ignore_word(&word, scope);
                }
            }
        }
    }

    /// A click while the popup is up. True if the popup took it; a click
    /// anywhere else closes it and carries on as a normal click.
    pub(crate) fn click_spelling(&mut self, x: u16, y: u16) -> bool {
        let area = Rect::new(0, 0, self.screen.0, self.screen.1);
        let Some(p) = popup(self, area) else {
            return false;
        };
        if !hit(p.frame, x, y) {
            self.overlay = Overlay::None;
            return false;
        }
        if let Some(i) = p.row_at(y) {
            self.act_spelling(i);
        }
        true
    }
}

impl App {
    pub(super) fn on_names_key(&mut self, key: Key) {
        let Overlay::Names { drifts, sel } = &mut self.overlay else {
            return;
        };
        if list_nav(key, sel, drifts.len(), LIST) {
            return;
        }
        match key {
            Key::Enter => {
                if let Some(h) = drifts.get(*sel).and_then(|d| d.hits.first()).cloned() {
                    self.go_to_hit(&h.path, h.line, h.start, h.end);
                }
            }
            Key::Char('f') | Key::Char('F') => {
                if let Some(d) = drifts.get(*sel).cloned() {
                    drifts.remove(*sel);
                    if *sel >= drifts.len() {
                        *sel = drifts.len().saturating_sub(1);
                    }
                    if drifts.is_empty() {
                        self.overlay = Overlay::None;
                    }
                    self.fix_name(&d.variant, &d.name.name);
                }
            }
            Key::Esc => self.overlay = Overlay::None,
            _ => {}
        }
    }
}

pub(super) fn draw_spelling(f: &mut Frame, app: &App, area: Rect, t: &Theme) {
    let Overlay::Spelling {
        word,
        suggestions,
        sel,
        inline,
        ..
    } = &app.overlay
    else {
        return;
    };
    let Some(p) = popup(app, area) else {
        return;
    };
    f.render_widget(Clear, p.frame);
    let title = format!("“{}”", truncate(word, 24));
    f.render_widget(pane_block(&title, true, t), p.frame);
    let body = Rect {
        x: p.inner.x + 1,
        width: p.inner.width.saturating_sub(2),
        ..p.inner
    };
    let room = body.width as usize;
    let mut lines: Vec<Line> = Vec::new();
    if suggestions.is_empty() {
        let none = Line::styled("  No suggestions", Style::default().fg(t.dim));
        lines.push(none);
    }
    for (i, s) in suggestions.iter().enumerate() {
        let key = (i + 1).to_string();
        lines.push(kit::keyed_row(i == *sel, s, &key, room, t));
    }
    lines.push(Line::styled(
        "─".repeat(room),
        Style::default().fg(t.border),
    ));
    for (k, (scope, label)) in IGNORES.iter().enumerate() {
        let letter = !inline && *scope == Ignore::Book;
        let key = if letter { "a" } else { "" };
        let on = suggestions.len() + k == *sel;
        lines.push(kit::keyed_row(on, label, key, room, t));
    }
    lines.push(hint_line(
        if *inline {
            "Enter choose   Esc close, or keep typing"
        } else {
            "Enter choose   Esc close   F8 next"
        },
        t,
    ));
    f.render_widget(Paragraph::new(lines), body);
}

pub(super) fn draw_names(f: &mut Frame, app: &App, area: Rect, t: &Theme) {
    let Overlay::Names { drifts, sel } = &app.overlay else {
        return;
    };
    // An empty row and two for the scenes the picked one is in.
    const UNDER: u16 = 3;
    let body = kit::Sheet {
        title: "NAMES THAT DRIFTED",
        says: "These are a letter or two away from a name in your notebook.",
        foot: "↑↓ choose   Enter go to the first one   f change them all   Esc close",
        width: 84,
        rows: drifts.len().clamp(1, 20) as u16 + UNDER,
    }
    .open(f, app, area, t);
    let list = Rect {
        height: body.height.saturating_sub(UNDER),
        ..body
    };
    kit::list(
        f,
        app,
        list,
        (*sel, drifts.len()),
        Hit::Row,
        t,
        |i, on, room| {
            let d = &drifts[i];
            let name = format!("{} → {}", d.variant, d.name.name);
            kit::row(on, &name, &count(d.hits.len(), "time"), room, t)
        },
    );
    let Some(d) = drifts.get(*sel) else {
        return;
    };
    let mut scenes: Vec<&str> = Vec::new();
    for h in &d.hits {
        let title = h.place.rsplit(" › ").next().unwrap_or(&h.place);
        if !scenes.contains(&title) {
            scenes.push(title);
        }
    }
    let places = format!("In {}", scenes.join(" · "));
    kit::nothing(f, kit::below(body, list.height + 1), &places, t);
}

impl App {
    /// The words "Always ignore" has taught the spellcheck: this book's
    /// first, then the writer's own.
    pub fn open_taught(&mut self) {
        let mut words: Vec<(String, bool)> = spell::book_words(&self.project.root)
            .into_iter()
            .map(|w| (w, true))
            .collect();
        words.extend(
            spell::words_in(&spell::user_dictionary(&self.config))
                .into_iter()
                .map(|w| (w, false)),
        );
        self.overlay = Overlay::Taught { sel: 0, words };
    }

    pub(super) fn on_taught_key(&mut self, key: Key) {
        let Overlay::Taught { sel, words } = &mut self.overlay else {
            return;
        };
        if list_nav(key, sel, words.len(), LIST) {
            return;
        }
        match key {
            Key::Char('d') | Key::Delete | Key::Backspace => {
                let Some((word, book)) = words.get(*sel).cloned() else {
                    return;
                };
                let list = if book {
                    spell::book_dictionary(&self.project.root)
                } else {
                    spell::user_dictionary(&self.config)
                };
                match spell::remove_word(&list, &word) {
                    Ok(_) => {
                        words.remove(*sel);
                        *sel = (*sel).min(words.len().saturating_sub(1));
                        self.msg = format!("{word} is checked again");
                        // The dictionary is read again without it.
                        if self.speller.is_some() {
                            if self.background {
                                self.load_speller();
                            } else {
                                let mut s = spell::Speller::for_language(self.spell_lang);
                                s.add_words(self.speller_words());
                                self.speller = Some(s);
                            }
                        }
                    }
                    Err(e) => self.msg = format!("couldn't take {word} back: {e:#}"),
                }
            }
            Key::Esc | Key::Enter | Key::Char('q') => self.overlay = Overlay::None,
            _ => {}
        }
    }
}

pub(super) fn draw_taught(f: &mut Frame, app: &App, area: Rect, t: &Theme) {
    let Overlay::Taught { sel, words } = &app.overlay else {
        return;
    };
    let body = kit::Sheet {
        title: "WORDS SPELLCHECK WAS TAUGHT",
        says: "These are never underlined, because you said so.",
        foot: if words.is_empty() {
            "Esc close"
        } else {
            "↑↓ choose   d check it again   Esc close"
        },
        width: 60,
        rows: words.len().clamp(2, 16) as u16,
    }
    .open(f, app, area, t);
    if words.is_empty() {
        let none = "None yet. “Always ignore”, on a misspelled word, adds one.";
        kit::nothing(f, body, none, t);
        return;
    }
    kit::list(
        f,
        app,
        body,
        (*sel, words.len()),
        Hit::Go,
        t,
        |i, on, room| {
            let (word, book) = &words[i];
            let whose = if *book { "this book" } else { "every book" };
            kit::row(on, word, whose, room, t)
        },
    );
}
