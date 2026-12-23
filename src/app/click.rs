//! The mouse: what a click, a drag or the wheel does where it lands.
//!
//! Whatever can be clicked says so as it's drawn (`App::lands`), so a click
//! always means what's on the screen, and nearly always means a key: the
//! mouse can do what the keyboard can, in the same words.

use super::*;
use ratatui::crossterm::event::{KeyEvent, KeyModifiers};

/// What a place on the screen does when it's clicked.
#[derive(Debug, Clone, PartialEq)]
pub enum Hit {
    /// The same as pressing this key.
    Key(KeyEvent),
    /// A row of a list: a click picks it, and a click on the picked one is
    /// Enter.
    Row(usize),
    /// A row that's only picked: what Enter does is too much for a click.
    Go(usize),
    /// A row that acts at once.
    Choose(usize),
    /// A row of the menu's left column: a group shows what's in it.
    Door(usize),
    /// A row of the group that shows in the menu: does it.
    Inside(usize),
    /// Pick a row of a form, then press a key there so many times: how a
    /// click changes what the row holds.
    On(usize, KeyCode, usize),
    /// What a row of the menu would do.
    Do(Action),
    /// The create keys on the outline's bottom edge.
    Create(New),
    /// The view switcher on the bottom edge of the timer's pane.
    View(Mode),
    /// Put away the message that lies over the rows here.
    Hush,
}

impl App {
    /// Remember that a click in `r` does this. What's drawn later lies on
    /// top of what was drawn before.
    pub(crate) fn lands(&self, r: Rect, hit: Hit) {
        if r.width > 0 && r.height > 0 {
            self.hits.borrow_mut().push((r, hit));
        }
    }

    /// What a click at (x, y) would do, if something there takes one.
    fn under(&self, x: u16, y: u16) -> Option<Hit> {
        self.hits
            .borrow()
            .iter()
            .rev()
            .find(|(r, _)| hit(*r, x, y))
            .map(|(_, h)| h.clone())
    }

    /// Move to a row of the box that's up as the arrow keys would, one step
    /// before it and then onto it, so whatever a box does on the way (a
    /// theme tried on, a version read) happens once and for that row.
    fn go_to_row(&mut self, i: usize) {
        let (on, back) = match self.overlay {
            Overlay::Cork { .. } => (Key::Right, Key::Left),
            _ => (Key::Down, Key::Up),
        };
        // The help's rows are what its search found, by place.
        if let Overlay::Help {
            query, sel, scroll, ..
        } = &mut self.overlay
        {
            if let Some(&topic) = crate::help::search(query).get(i)
                && topic != *sel
            {
                (*sel, *scroll) = (topic, 0);
            }
            return;
        }
        if self.overlay.row_mut().is_none_or(|at| *at == i) {
            return;
        }
        // A colour that was being typed belongs to the row it was typed on:
        // leave that row first.
        if matches!(self.overlay, Overlay::Custom { .. }) {
            self.on_overlay_key(on);
        }
        let Some(at) = self.overlay.row_mut() else {
            return;
        };
        let key = if i > 0 {
            *at = i - 1;
            on
        } else {
            *at = 1;
            back
        };
        self.on_overlay_key(key);
    }

    /// Do what a clicked place stands for. What comes back is a key to
    /// press: the caller sends it the way a pressed key goes.
    fn act(&mut self, what: Hit) -> Option<KeyEvent> {
        let enter = Some(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
        match what {
            Hit::Key(k) => return Some(k),
            Hit::Row(i) => {
                if self.overlay.row_mut().is_some_and(|at| *at == i) {
                    return enter;
                }
                self.go_to_row(i);
            }
            Hit::Go(i) => self.go_to_row(i),
            Hit::Choose(i) => {
                self.go_to_row(i);
                return enter;
            }
            Hit::On(i, key, times) => {
                self.go_to_row(i);
                for _ in 1..times {
                    self.on_overlay_key(key.into());
                }
                return (times > 0).then(|| KeyEvent::new(key, KeyModifiers::NONE));
            }
            Hit::Door(i) => self.click_door(i),
            Hit::Inside(i) => self.click_inside(i),
            Hit::Do(action) => self.run_action(action),
            Hit::Hush => self.hush(),
            Hit::View(mode) => {
                self.flush_if_writing();
                self.focus = Focus::Clearing;
                self.pane_mode = mode;
            }
            Hit::Create(want) => {
                self.flush_if_writing();
                self.focus = Focus::Tree;
                self.start_create(want);
            }
        }
        None
    }

    fn flush_if_writing(&mut self) {
        if self.focus == Focus::Editor {
            self.flush();
        }
    }

    /// A left click does what's under the pointer, or goes to that pane. A
    /// key that comes back is what the click stands for.
    pub fn on_click(&mut self, x: u16, y: u16) -> Option<KeyEvent> {
        self.go_on();
        // The spelling popup takes clicks on itself; any other click closes
        // it and goes on as usual.
        if matches!(self.overlay, Overlay::Spelling { .. }) && self.click_spelling(x, y) {
            return None;
        }
        if let Some(what) = self.under(x, y) {
            return self.act(what);
        }
        // A box on top: a click mustn't reach the panes under it. Nor is
        // there a desk while a book that was moved doesn't open.
        if !matches!(self.overlay, Overlay::None | Overlay::Spelling { .. })
            || self.moved_book.is_some()
        {
            return None;
        }
        self.click_pane(x, y);
        None
    }

    fn click_pane(&mut self, x: u16, y: u16) {
        if hit(self.rect_tree, x, y) {
            self.flush_if_writing();
            self.focus = Focus::Tree;
            let row = self.tree_scroll + (y - self.rect_tree.y) as usize;
            if row < self.visible.len() {
                self.tree_drag = Some((row, row));
                self.sel = row;
                let idx = self.visible[row];
                // A folder opens or closes when the button goes up again:
                // now, its rows would move away under a drag.
                self.tree_fold = self.project.nodes[idx].kind != Kind::Scene;
                if !self.tree_fold {
                    self.open_scene(idx);
                }
            }
        } else if hit(self.rect_codex, x, y) && self.codex.is_some() {
            self.flush();
            self.focus = Focus::Codex;
            // A click on an "appears in" row opens that scene.
            let list_top = self.rect_codex.y
                + self
                    .rect_codex
                    .height
                    .saturating_sub(self.codex.as_ref().map_or(0, |p| p.appears.len() as u16));
            if y >= list_top
                && let Some(pane) = &mut self.codex
            {
                pane.sel = (y - list_top) as usize;
                self.on_codex_key(Key::Enter);
            }
        } else if hit(self.rect_beside, x, y) && self.beside.is_some() {
            self.flush();
            self.focus = Focus::Beside;
        } else if hit(self.rect_prose, x, y) && self.open.is_some() {
            // Anywhere in the pane counts; the margins either side of the
            // column land at the nearest end of the line.
            self.focus = Focus::Editor;
            let r = self.rect_editor;
            let cx = x.clamp(r.x, r.x + r.width.saturating_sub(1));
            let cy = y.clamp(r.y, r.y + r.height.saturating_sub(1));
            let rows = self.editor.layout(self.edit_width);
            let vis = self.editor.scroll + (cy - r.y) as usize;
            self.editor.click(&rows, vis, (cx - r.x) as usize);
            // Two clicks in the same place pick the word, three the paragraph.
            let now = Instant::now();
            let clicks = match self.last_click {
                Some((at, px, py, n))
                    if (px, py) == (x, y)
                        && now.duration_since(at) < Duration::from_millis(450) =>
                {
                    n + 1
                }
                _ => 1,
            };
            self.last_click = Some((now, x, y, clicks));
            match clicks {
                1 => {}
                2 => {
                    self.editor.select_word();
                    return;
                }
                _ => {
                    self.editor.select_paragraph();
                    return;
                }
            }
            // A misspelt word under the click offers its fixes right there.
            self.offer_spelling_at_caret();
        } else if hit(self.rect_scene, x, y) {
            self.flush_if_writing();
            self.focus = Focus::Clearing;
            self.pomo.toggle();
        } else if hit(self.rect_music, x, y) {
            self.flush_if_writing();
            self.focus = Focus::Music;
            self.music.send(music::Cmd::PlayPause);
        }
    }

    /// A right click in the prose: the same as a left click there, which
    /// offers spelling fixes when it lands on a misspelt word.
    pub fn on_right_click(&mut self, x: u16, y: u16) {
        if matches!(self.overlay, Overlay::Spelling { .. }) {
            self.overlay = Overlay::None;
        }
        // In the outline: highlight what's under the pointer and open what
        // can be done with it (rename, delete, details, a new scene…).
        if self.overlay == Overlay::None && hit(self.rect_tree, x, y) {
            let row = self.tree_scroll + (y - self.rect_tree.y) as usize;
            if row < self.visible.len() {
                self.sel = row;
                self.focus = Focus::Tree;
                self.overlay = Overlay::Sub {
                    sub: Sub::Outline,
                    sel: 0,
                };
            }
            return;
        }
        if hit(self.rect_prose, x, y) && self.open.is_some() {
            self.on_click(x, y);
        }
    }

    /// Extend the editor selection while the left button is held — or, in the
    /// tree, track where a dragged row would land.
    pub fn on_drag(&mut self, x: u16, y: u16) {
        if self.tree_drag.is_some() {
            self.tree_held_at = Some(y);
            self.follow_drag();
            return;
        }
        if self.focus != Focus::Editor || self.open.is_none() {
            return;
        }
        let r = self.rect_editor;
        if r.width == 0 || r.height == 0 {
            return;
        }
        // Clamp to the pane so dragging past an edge keeps extending.
        let cx = x.clamp(r.x, r.x + r.width.saturating_sub(1));
        let cy = y.clamp(r.y, r.y + r.height.saturating_sub(1));
        let rows = self.editor.layout(self.edit_width);
        let vis = self.editor.scroll + (cy - r.y) as usize;
        self.editor.drag(&rows, vis, (cx - r.x) as usize);
        // Dragging from a misspelt word is selecting, not asking for fixes.
        if self.editor.has_selection()
            && matches!(self.overlay, Overlay::Spelling { inline: true, .. })
        {
            self.overlay = Overlay::None;
        }
    }

    /// The row under the held button is where the drag would land.
    fn follow_drag(&mut self) {
        let (Some((from, _)), Some(y)) = (self.tree_drag, self.tree_held_at) else {
            return;
        };
        let r = self.rect_tree;
        let cy = y.clamp(r.y, r.y + r.height.saturating_sub(1));
        let row =
            (self.tree_scroll + (cy - r.y) as usize).min(self.visible.len().saturating_sub(1));
        self.tree_drag = Some((from, row));
        // On its way it's a move, also when it comes back to its own row.
        self.tree_fold &= row == from;
    }

    /// A row held at the upper or lower edge of the outline takes the outline
    /// along, a row at a time, so it can go further than the window shows.
    pub fn tick_drag(&mut self) {
        let (Some(_), Some(y)) = (self.tree_drag, self.tree_held_at) else {
            return;
        };
        let r = self.rect_tree;
        if y <= r.y {
            self.tree_scroll = self.tree_scroll.saturating_sub(1);
        } else if y + 1 >= r.y + r.height {
            // The outline stops at its end when it's drawn.
            self.tree_scroll += 1;
        } else {
            return;
        }
        self.follow_drag();
    }

    /// Wheel scrolls whichever pane is under the pointer, without stealing focus.
    pub fn on_scroll(&mut self, x: u16, y: u16, down: bool) {
        const STEP: usize = 3;
        if self.help_wheel(down, STEP) {
            return;
        }
        // A list on top (the menu, the corkboard, Ctrl-K…) moves with the
        // wheel; nothing under it scrolls.
        if self.overlay != Overlay::None {
            if !matches!(self.overlay, Overlay::Spelling { .. } | Overlay::Reading) {
                self.on_overlay_key(if down { Key::Down } else { Key::Up });
            }
            return;
        }
        if hit(self.rect_tree, x, y) {
            if down {
                self.tree_scroll =
                    (self.tree_scroll + STEP).min(self.visible.len().saturating_sub(1));
            } else {
                self.tree_scroll = self.tree_scroll.saturating_sub(STEP);
            }
            self.follow_drag();
        } else if hit(self.rect_prose, x, y) {
            let rows = self.editor.layout(self.edit_width);
            if down {
                self.editor.scroll = (self.editor.scroll + STEP).min(rows.len().saturating_sub(1));
            } else {
                self.editor.scroll = self.editor.scroll.saturating_sub(STEP);
            }
        } else if hit(self.rect_beside, x, y)
            && let Some(b) = &mut self.beside
        {
            b.scroll = if down {
                b.scroll + STEP
            } else {
                b.scroll.saturating_sub(STEP)
            };
        }
    }
}
