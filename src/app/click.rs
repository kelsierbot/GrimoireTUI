//! The mouse: what a click, a drag or the wheel does where it lands.

use super::*;

impl App {
    /// A left click focuses the pane under the pointer and acts on it.
    pub fn on_click(&mut self, x: u16, y: u16) {
        // The About box's link opens the studio's site; the Donate box's,
        // the Ko-fi page.
        if matches!(self.overlay, Overlay::About | Overlay::Donate) {
            let game = self.about_game_link.get();
            if matches!(self.overlay, Overlay::About) && hit(game, x, y) {
                self.open_game();
                return;
            }
            let r = self.about_link.get();
            if hit(r, x, y) {
                if matches!(self.overlay, Overlay::About) {
                    self.open_studio_site();
                } else {
                    self.open_kofi();
                }
            }
            return;
        }
        // The menu: a click on a row chooses it. A click anywhere else is
        // kept from the panes underneath, and the menu stays.
        if matches!(self.overlay, Overlay::Menu { .. } | Overlay::Sub { .. }) {
            let row = self
                .menu_hits
                .borrow()
                .iter()
                .find(|(r, _)| hit(*r, x, y))
                .map(|&(_, i)| i);
            if let Some(i) = row {
                if let Overlay::Menu { sel } | Overlay::Sub { sel, .. } = &mut self.overlay {
                    *sel = i;
                }
                self.on_overlay_key(Key::Enter);
            }
            return;
        }
        // The words and the bar at the left of the status bar: the Progress
        // page.
        if self.overlay == Overlay::None && !self.focus_mode && y + 1 == self.screen.1 && x < 32 {
            self.run_action(Action::Progress);
            return;
        }
        // The spelling popup takes clicks on itself; any other click closes
        // it and goes on as usual.
        if matches!(self.overlay, Overlay::Spelling { .. }) && self.click_spelling(x, y) {
            return;
        }
        // Any other box on top: a click mustn't reach the panes under it.
        if !matches!(self.overlay, Overlay::None | Overlay::Spelling { .. }) {
            return;
        }
        let clicked = self
            .create_hits
            .iter()
            .find(|(r, _)| hit(*r, x, y))
            .map(|&(_, w)| w);
        let view = self
            .view_hits
            .iter()
            .find(|(r, _)| hit(*r, x, y))
            .map(|&(_, m)| m);
        if let Some(mode) = view {
            if self.focus == Focus::Editor {
                self.flush();
            }
            self.focus = Focus::Clearing;
            self.pane_mode = mode;
        } else if let Some(want) = clicked {
            if self.focus == Focus::Editor {
                self.flush();
            }
            self.focus = Focus::Tree;
            self.start_create(want);
        } else if hit(self.rect_tree, x, y) {
            if self.focus == Focus::Editor {
                self.flush();
            }
            self.focus = Focus::Tree;
            let row = self.tree_scroll + (y - self.rect_tree.y) as usize;
            if row < self.visible.len() {
                self.tree_drag = Some((row, row));
                self.sel = row;
                let idx = self.visible[row];
                match self.project.nodes[idx].kind {
                    Kind::Container | Kind::Category => {
                        let open = self.project.nodes[idx].expanded;
                        self.project.nodes[idx].expanded = !open;
                        self.refresh_visible();
                    }
                    Kind::Scene => self.open_scene(idx),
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
            if self.focus == Focus::Editor {
                self.flush();
            }
            self.focus = Focus::Clearing;
            self.pomo.toggle();
        } else if hit(self.rect_music, x, y) {
            if self.focus == Focus::Editor {
                self.flush();
            }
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
                    sub: Sub::Book,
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
        if let Some((from, _)) = self.tree_drag {
            let r = self.rect_tree;
            let cy = y.clamp(r.y, r.y + r.height.saturating_sub(1));
            let row =
                (self.tree_scroll + (cy - r.y) as usize).min(self.visible.len().saturating_sub(1));
            self.tree_drag = Some((from, row));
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
