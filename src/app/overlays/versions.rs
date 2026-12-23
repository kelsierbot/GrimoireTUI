//! A scene's kept versions, with what changed since each.

use super::*;
use crate::app::click::Hit;

impl App {
    pub(super) fn on_history_key(&mut self, key: Key) {
        let Overlay::History {
            scene,
            versions,
            sel,
            scroll,
            ..
        } = &mut self.overlay
        else {
            return;
        };
        // PgUp/PgDn scroll the changes, so only ↑↓ and j/k move the list.
        if list_nav(key, sel, versions.len(), LINES) {
            *scroll = 0;
            return;
        }
        match key {
            Key::PageDown | Key::Char(' ') => *scroll += 10,
            Key::PageUp => *scroll = scroll.saturating_sub(10),
            Key::Enter => {
                let (scene, text) = (scene.clone(), versions[*sel].text.clone());
                self.overlay = Overlay::None;
                self.restore_version(&scene, &text);
            }
            Key::Esc => self.overlay = Overlay::None,
            _ => {}
        }
    }
}

pub(super) fn draw_history(f: &mut Frame, app: &App, area: Rect, t: &Theme) {
    let Overlay::History {
        scene,
        title,
        versions,
        sel,
        scroll,
    } = &app.overlay
    else {
        return;
    };
    let dim = Style::default().fg(t.dim);
    let current = app
        .project
        .nodes
        .iter()
        .find(|n| &n.path == scene)
        .map(|n| n.body.clone())
        .unwrap_or_default();
    let now_words = grimoire_core::notes::count_words(&current) as i64;
    let v = &versions[*sel];
    let old = v.body();
    let pieces = grimoire_core::history::diff(&old, &current);

    // As wide as is good to read, and no taller than there's something in it.
    let wide = area.width.saturating_sub(4).min(118);
    let list_w = LIST_W.min(wide / 2);
    let text_w = wide.saturating_sub(kit::EDGES + list_w + 3);
    let (body, first_change) = diff_lines(&pieces, text_w as usize, t);
    let rows = (body.len() + HEAD as usize).max(versions.len()).max(10);
    let inside = kit::Sheet {
        title: &format!(
            "HISTORY · {} · {}",
            title.to_uppercase(),
            count(versions.len(), "version")
        ),
        says: "Every version of this scene that was kept, newest first. Bring one back, and the words you have now are kept as a version too.",
        foot: "↑↓ choose   PgUp/PgDn read on   Enter bring it back   Esc close",
        width: wide,
        rows: rows.min(34) as u16,
    }
    .open(f, app, area, t);
    let [list, _, page] = Layout::horizontal([
        Constraint::Length(list_w),
        Constraint::Length(3),
        Constraint::Min(10),
    ])
    .areas(inside);

    kit::list(
        f,
        app,
        list,
        (*sel, versions.len()),
        Hit::Go,
        t,
        |i, on, room| {
            let v = &versions[i];
            let change = length_vs_now(v.words() as i64 - now_words);
            kit::row(on, &when_label(v.when), &change, room.saturating_sub(1), t)
        },
    );

    // What changed between that version and now.
    let line = Style::default().fg(t.border);
    for y in page.y..page.bottom() {
        f.render_widget(Span::styled("│", line), Rect::new(page.x - 2, y, 1, 1));
    }
    let gone = Style::default()
        .fg(t.warn)
        .add_modifier(Modifier::CROSSED_OUT);
    let new = Style::default()
        .fg(t.accent)
        .add_modifier(Modifier::UNDERLINED);
    let mut lines = vec![
        Line::from(vec![
            Span::styled("gone since", gone),
            Span::styled("   ", dim),
            Span::styled("new since", new),
        ]),
        Line::default(),
    ];
    let room = page.height.saturating_sub(HEAD) as usize;
    if pieces
        .iter()
        .all(|p| matches!(p, grimoire_core::history::Piece::Same(_)))
    {
        lines[0] = Line::styled("Just as the scene is now, word for word.", dim);
    }
    // Opens where the first change is, and never past the end of the text.
    let top = (first_change.saturating_sub(2) + *scroll).min(body.len().saturating_sub(room));
    let len = body.len();
    lines.extend(body.into_iter().skip(top).take(room));
    f.render_widget(Paragraph::new(lines), page);
    kit::thumb(f, page, top, len, t);
}

/// The columns the list of versions takes, and the rows over the words.
const LIST_W: u16 = 38;
const HEAD: u16 = 2;

/// A kept version's length against the scene now, in 16 columns or fewer:
/// "6 words shorter", "1,204 words longer", "12,345 shorter", "same length".
pub(super) fn length_vs_now(delta: i64) -> String {
    let n = thousands(delta.unsigned_abs() as usize);
    let (way, one) = match delta {
        0 => return "same length".into(),
        d if d < 0 => ("shorter", "word"),
        _ => ("longer", "word"),
    };
    let plural = if delta.unsigned_abs() == 1 {
        one.to_string()
    } else {
        format!("{one}s")
    };
    let long = format!("{n} {plural} {way}");
    if long.chars().count() <= 16 {
        long
    } else {
        format!("{n} {way}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_version_says_how_its_length_compares_with_now() {
        assert_eq!(length_vs_now(0), "same length");
        assert_eq!(length_vs_now(-6), "6 words shorter");
        assert_eq!(length_vs_now(1), "1 word longer");
        assert_eq!(length_vs_now(12), "12 words longer");
        assert_eq!(length_vs_now(-12_345), "12,345 shorter");
        for d in [-99_999i64, -999, 7, 99_999] {
            assert!(length_vs_now(d).chars().count() <= 16, "{d}");
        }
    }
}
