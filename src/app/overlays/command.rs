//! Ctrl-K, the command palette: any action, scene, note or theme by name.

use super::*;
use crate::app::click::Hit;

impl App {
    pub(super) fn on_palette_key(&mut self, key: Key) {
        let Overlay::Palette {
            query,
            sel,
            entries,
        } = &mut self.overlay
        else {
            return;
        };
        let before = query.clone();
        if line::edit(query, &mut self.caret, key, usize::MAX, |_| true) {
            if *query != before {
                *sel = 0;
            }
            return;
        }
        if list_nav(key, sel, palette::filter(entries, query).len(), TYPED) {
            return;
        }
        match key {
            Key::Enter => {
                let hits = palette::filter(entries, query);
                if let Some(e) = hits.get((*sel).min(hits.len().saturating_sub(1))) {
                    let action = e.action.clone();
                    self.run_action(action);
                }
            }
            Key::Esc => self.overlay = Overlay::None,
            _ => {}
        }
    }
}

pub(super) fn draw_palette(f: &mut Frame, app: &App, area: Rect, t: &Theme) {
    let Overlay::Palette {
        query,
        sel,
        entries,
    } = &app.overlay
    else {
        return;
    };
    let hits = crate::palette::filter(entries, query);
    let body = kit::Sheet {
        title: "FIND ANYTHING",
        says: "A scene, a note, a page of the help, or anything Grimoire can do.",
        foot: "↑↓ choose   Enter go   Esc close",
        width: 84,
        rows: 16,
    }
    .open(f, app, area, t);
    let body = kit::search(f, app, body, query, "type a few letters of it", t);
    if hits.is_empty() {
        kit::nothing(f, body, "Nothing by that name. Fewer letters find more.", t);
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
            let e = &hits[i];
            let key_w = crate::text::width(&e.key);
            let label = truncate(&e.label, room.saturating_sub(key_w + 4));
            let left = room.saturating_sub(crate::text::width(&label) + key_w + 6);
            // Where it is, if there's room to say something worth reading.
            let detail = if left < 6 { "" } else { &e.detail };
            Line::from(vec![
                kit::mark(on, t),
                Span::styled(label, kit::name_style(on, t)),
                Span::styled(
                    format!("  {}  ", crate::text::pad(detail, left)),
                    Style::default().fg(t.dim),
                ),
                Span::styled(e.key.clone(), crate::hint::key_style(t)),
            ])
            .style(kit::picked(on, t))
        },
    );
}
