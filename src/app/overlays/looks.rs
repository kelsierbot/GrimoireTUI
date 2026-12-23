//! How Grimoire looks and sounds: theme presets, the custom-theme editor, and
//! where music comes from.

use super::*;
use crate::app::click::Hit;
use crate::text::{pad, width};

/// The custom editor's rows: the twelve swatches, then the two borrowed
/// views — which preset's Pomodoro world and Visualizer to draw.
const PICK_WORLD: usize = theme::ROLES.len();
const PICK_LOOK: usize = theme::ROLES.len() + 1;
const CUSTOM_ROWS: usize = theme::ROLES.len() + 2;

impl App {
    pub(super) fn on_themes_key(&mut self, key: Key) {
        let Overlay::Themes { sel, restore, said } = &mut self.overlay else {
            return;
        };
        let n = theme::presets().len() + 1;
        if list_nav(key, sel, n, RING) {
            // Moving the cursor shows the theme it's on.
            let i = *sel;
            self.preview(i);
            return;
        }
        match key {
            Key::Enter => {
                let i = *sel;
                if i == n - 1 {
                    self.theme.name = "Custom".into();
                    self.overlay = Overlay::Custom {
                        field: 0,
                        buf: String::new(),
                    };
                } else {
                    let _ = theme::save(&self.config, &self.theme);
                    self.msg = format!("theme: {}", self.theme.name);
                    self.overlay = Overlay::None;
                }
                let said = self.window.said;
                self.save_setting(|s| s.window = said);
            }
            Key::Left | Key::Right | Key::Char('h' | 'l') => {
                self.window.said = self.window.said.next();
            }
            Key::Esc => {
                self.theme = restore.clone();
                self.window.said = *said;
                self.overlay = Overlay::None;
            }
            _ => {}
        }
    }

    pub(super) fn on_custom_key(&mut self, key: Key) {
        let Overlay::Custom { field, buf } = &mut self.overlay else {
            return;
        };
        let picking = *field >= theme::ROLES.len();
        let moved = match key {
            Key::Down | Key::Enter if !picking || key == Key::Down => {
                commit(&mut self.theme, *field, buf);
                *field = (*field + 1) % CUSTOM_ROWS;
                buf.clear();
                true
            }
            Key::Up => {
                commit(&mut self.theme, *field, buf);
                *field = (*field + CUSTOM_ROWS - 1) % CUSTOM_ROWS;
                buf.clear();
                true
            }
            _ => false,
        };
        if moved {
            // On a pick row, the pane under the tree shows what's picked.
            match *field {
                PICK_WORLD => self.pane_mode = crate::scene::Mode::Pomodoro,
                PICK_LOOK => self.pane_mode = crate::scene::Mode::Visualizer,
                _ => {}
            }
            return;
        }
        match key {
            // Borrow a preset's Pomodoro world or Visualizer, previewed live.
            Key::Right | Key::Left | Key::Enter | Key::Char(' ') if picking => {
                let forward = key != Key::Left;
                if *field == PICK_WORLD {
                    let next =
                        theme::step_choice(&theme::pomodoro_choices(), self.theme.world(), forward);
                    self.theme.pick_world(next);
                } else {
                    let next = theme::step_choice(
                        &theme::visualizer_choices(),
                        self.theme.look(),
                        forward,
                    );
                    self.theme.pick_look(next);
                }
            }
            Key::Backspace => {
                buf.pop();
            }
            Key::Char(c) if !picking && c.is_ascii_hexdigit() && buf.len() < 6 => {
                buf.push(c.to_ascii_lowercase());
                // Six digits is a complete colour — apply it live.
                if buf.len() == 6 {
                    commit(&mut self.theme, *field, buf);
                }
            }
            Key::Esc => {
                commit(&mut self.theme, *field, buf);
                self.theme.name = "Custom".into();
                let _ = theme::save(&self.config, &self.theme);
                self.msg = "theme: Custom saved".into();
                self.overlay = Overlay::None;
            }
            _ => {}
        }
    }

    pub(super) fn on_sources_key(&mut self, key: Key) {
        let Overlay::Sources { sel } = &mut self.overlay else {
            return;
        };
        if list_nav(key, sel, music::Source::ALL.len(), RING) {
            return;
        }
        match key {
            Key::Enter | Key::Char(' ') => {
                let chosen = music::Source::ALL[*sel];
                let mut cfg = music::Config::load(&self.config);
                cfg.source = chosen;
                // Choosing a source is asking for music.
                cfg.enabled = true;
                let _ = cfg.save(&self.config);
                // Restart the poller against the new source.
                self.music = Music::spawn(cfg);
                self.msg = format!("music: {}", chosen.label());
                self.overlay = Overlay::None;
            }
            Key::Esc => self.overlay = Overlay::None,
            _ => {}
        }
    }
}

pub(super) fn draw_themes(f: &mut Frame, app: &App, area: Rect, t: &Theme) {
    let Overlay::Themes { sel, .. } = &app.overlay else {
        return;
    };
    let names = app.theme_names();
    let presets = theme::presets();
    let body = kit::Sheet {
        title: "THEMES",
        says: "Try them on with the arrow keys. The desk changes as you go.",
        foot: "↑↓ try one on   ←→ your window   Enter keep it   Esc as it was",
        width: 52,
        rows: names.len() as u16 + 2,
    }
    .open(f, app, area, t);
    let list = Rect {
        height: body.height.saturating_sub(2),
        ..body
    };
    kit::list(
        f,
        app,
        list,
        (*sel, names.len()),
        Hit::Row,
        t,
        |i, on, room| {
            let mut row = kit::row(on, &names[i], "", room.saturating_sub(12), t);
            // A strip of each theme's own colours, to choose by looking.
            if let Some(p) = presets.get(i) {
                let p = p.on(t.ground);
                for c in [p.accent, p.sun, p.foliage, p.moon, p.bloom, p.warn] {
                    row.spans.push(Span::styled("● ", Style::default().fg(c)));
                }
            }
            row
        },
    );
    // Whether colours are made for a dark window or a light one.
    let is = if theme::is_light(t.ground) {
        "light"
    } else {
        "dark"
    };
    let shown = match app.window.said {
        settings::Window::Auto => format!("auto ({is})"),
        said => said.name().to_string(),
    };
    let at = kit::line_of(body, body.height.saturating_sub(1));
    let label = "  Your window   ";
    f.render_widget(Span::styled(label, Style::default().fg(t.dim)), at);
    let x = (at.x + width(label) as u16).min(at.right());
    let place = Rect::new(x, at.y, at.right() - x, at.height);
    kit::arrows(f, app, place, &shown, [KeyCode::Left, KeyCode::Right], t);
}

/// What each colour of a theme is for.
const ROLE_ABOUT: [&str; theme::ROLES.len()] = [
    "titles, keys, what's picked",
    "your words",
    "hints and numbers",
    "the lines around things",
    "behind what's picked",
    "what needs a look",
    "pictures: sun and lamps",
    "pictures: moon and stars",
    "pictures: leaves",
    "pictures: wood and stone",
    "pictures: flowers",
    "pictures: the ground",
];

pub(super) fn draw_custom(f: &mut Frame, app: &App, area: Rect, t: &Theme) {
    let Overlay::Custom { field, buf } = &app.overlay else {
        return;
    };
    let picking = *field >= theme::ROLES.len();
    let body = kit::Sheet {
        title: "YOUR OWN THEME",
        says: "Each colour is six letters and numbers after a #. The desk changes as you type.",
        foot: if picking {
            "↑↓ choose   ←→ change it   Esc save and close"
        } else {
            "↑↓ choose   type a colour   Enter the next one   Esc save and close"
        },
        width: 62,
        rows: CUSTOM_ROWS as u16 + 1,
    }
    .open(f, app, area, t);
    let dim = Style::default().fg(t.dim);
    let name_w = 13;
    for (i, role) in theme::ROLES.iter().enumerate() {
        let on = i == *field;
        let at = kit::line_of(body, i as u16);
        if at.is_empty() {
            break;
        }
        app.lands(at, Hit::Go(i));
        let col = app.theme.role(i);
        let now = theme::hex_of(col);
        let line = Line::from(vec![
            kit::mark(on, t),
            Span::styled(pad(role, name_w), kit::name_style(on, t)),
            Span::styled("██", Style::default().fg(col)),
            Span::styled(format!("   {now}    {}", ROLE_ABOUT[i]), dim),
        ]);
        f.render_widget(line, at);
        if on {
            let x = at.x + 2 + name_w as u16 + 4;
            kit::Field {
                buf: &if buf.is_empty() {
                    String::new()
                } else {
                    format!("#{buf}")
                },
                ghost: &now,
                active: true,
                ..Default::default()
            }
            .draw(f, Rect::new(x, at.y, 10, 1).intersection(at), t);
        }
    }
    // Which preset's timer picture and visualizer to draw: mix and match.
    for (row, label, name) in [
        (PICK_WORLD, "timer scene", app.theme.world()),
        (PICK_LOOK, "visualizer", app.theme.look()),
    ] {
        let on = row == *field;
        let at = kit::line_of(body, row as u16 + 1);
        if at.is_empty() {
            break;
        }
        app.lands(at, Hit::Go(row));
        let line = Line::from(vec![
            kit::mark(on, t),
            Span::styled(pad(label, name_w), kit::name_style(on, t)),
        ]);
        f.render_widget(line, at);
        let x = (at.x + 2 + name_w as u16).min(at.right());
        let place = Rect::new(x, at.y, at.right() - x, 1);
        kit::Value::Pick(name.to_string()).draw(f, app, place, (row, on), false, t);
    }
}

pub(super) fn draw_sources(f: &mut Frame, app: &App, area: Rect, t: &Theme) {
    let Overlay::Sources { sel } = &app.overlay else {
        return;
    };
    let all = music::Source::ALL;
    let body = kit::Sheet {
        title: "MUSIC SOURCE",
        says: "Where the music comes from. Choosing one turns music on.",
        foot: "↑↓ choose   Enter use it   Esc close",
        width: 64,
        rows: all.len() as u16,
    }
    .open(f, app, area, t);
    kit::list(
        f,
        app,
        body,
        (*sel, all.len()),
        Hit::Row,
        t,
        |i, on, room| {
            let note = if all[i].plays_audio() {
                "your own server, played right here"
            } else {
                "its own app plays, this is the remote"
            };
            kit::row(on, all[i].label(), note, room, t)
        },
    );
}

/// Apply a typed hex buffer to a role, ignoring anything unparseable (and
/// the pick rows, which take no hex).
fn commit(t: &mut Theme, field: usize, buf: &str) {
    if field >= theme::ROLES.len() {
        return;
    }
    if let Some(c) = theme::parse_hex(buf) {
        t.set_role(field, c);
        t.name = "Custom".into();
    }
}
