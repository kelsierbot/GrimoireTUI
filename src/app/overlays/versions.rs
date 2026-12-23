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
            Key::PageDown | Key::PageUp | Key::Char(' ') => {
                read_on_key(key, scroll, self.reads.get())
            }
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
    let same = "Just as the scene is now, word for word.";
    draw_changes(
        f,
        app,
        page,
        (body, first_change, changed(&pieces)),
        ["gone since", "new since", same],
        *scroll,
        t,
    );
}

/// Is there anything different at all?
pub(super) fn changed(pieces: &[grimoire_core::history::Piece]) -> bool {
    pieces
        .iter()
        .any(|p| !matches!(p, grimoire_core::history::Piece::Same(_)))
}

/// What's different between two versions of a scene, laid out by
/// [`diff_lines`], under the words for its two marks. It opens where the
/// first change is; `scroll` is how far somebody has read on from there,
/// down or up.
pub(super) fn draw_changes(
    f: &mut Frame,
    app: &App,
    page: Rect,
    (body, first, changed): (Vec<Line>, usize, bool),
    [gone, new, same]: [&str; 3],
    scroll: isize,
    t: &Theme,
) {
    let marks = if changed {
        let struck = Style::default().fg(t.warn);
        let under = Style::default().fg(t.accent);
        Line::from(vec![
            Span::styled(gone, struck.add_modifier(Modifier::CROSSED_OUT)),
            Span::raw("   "),
            Span::styled(new, under.add_modifier(Modifier::UNDERLINED)),
        ])
    } else {
        Line::styled(same, Style::default().fg(t.dim))
    };
    f.render_widget(marks, kit::line_of(page, 0));
    let text = kit::below(page, HEAD);
    let (len, room) = (body.len(), text.height as usize);
    let last = len.saturating_sub(room);
    let opens = first.saturating_sub(2).min(last);
    app.reads
        .set((-(opens as isize), last as isize - opens as isize));
    let top = (opens as isize + scroll).clamp(0, last as isize) as usize;
    let shown: Vec<Line> = body.into_iter().skip(top).take(room).collect();
    f.render_widget(Paragraph::new(shown), text);
    kit::thumb(f, text, top, len, t);
}

/// The keys that read on in a text with changes, never past either end.
pub(super) fn read_on_key(key: Key, scroll: &mut isize, (up, down): (isize, isize)) {
    let by = match key {
        Key::Down | Key::Char('j') => 3,
        Key::Up | Key::Char('k') => -3,
        Key::PageDown | Key::Char(' ') => 10,
        Key::PageUp => -10,
        Key::Home => up - down,
        Key::End => down - up,
        _ => 0,
    };
    *scroll = ((*scroll).clamp(up, down) + by).clamp(up, down);
}

/// The columns the list of versions takes, and the rows over the words.
const LIST_W: u16 = 38;
pub(super) const HEAD: u16 = 2;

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
