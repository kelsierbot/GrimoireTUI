//! Words that couldn't be saved last time, offered back on launch.

use super::*;

impl App {
    pub(super) fn on_recover_key(&mut self, key: Key) {
        let Overlay::Recover { items, sel } = &mut self.overlay else {
            return;
        };
        if list_nav(key, sel, RECOVER_CHOICES.len(), LIST) {
            return;
        }
        let choice = *sel;
        match key {
            Key::Enter if choice < 2 => {
                let items = std::mem::take(items);
                self.overlay = Overlay::None;
                if choice == 0 {
                    self.restore_recovered(&items);
                } else {
                    self.keep_the_saved(&items);
                }
            }
            Key::Enter | Key::Esc => {
                self.overlay = Overlay::None;
                self.msg = "left for now · offered again next time".into();
            }
            _ => {}
        }
    }

    /// Put recovered words back in their scenes. Of two copies of one scene
    /// the newest goes back and the older one to the Trash, and so do words
    /// whose scene is gone (deleted or renamed elsewhere): there they can be
    /// read, copied from or restored. A copy that can't be put anywhere just
    /// now stays, to be offered again.
    fn restore_recovered(&mut self, items: &[recovery::Pending]) {
        let root = self.project.root.clone();
        let mut restored = Vec::new();
        let (mut older, mut gone, mut left) = (0, 0, 0);
        for (k, it) in items.iter().enumerate() {
            let idx = self.project.nodes.iter().position(|n| n.path == it.scene);
            if let Some(i) = idx
                && !items[k + 1..].iter().any(|next| next.scene == it.scene)
            {
                let n = &mut self.project.nodes[i];
                if n.read_only || n.disk.unavailable.is_some() {
                    left += 1;
                    continue;
                }
                let (front, body) = project::split_frontmatter(&it.text);
                n.front = front;
                if self.open == Some(i) {
                    self.editor.set_text(&body);
                }
                n.body = body;
                self.mark_changed(i);
                self.recovery.took(it);
                restored.push(i);
                continue;
            }
            match recovery::to_trash(&root, it) {
                Ok(_) if idx.is_some() => older += 1,
                Ok(_) => gone += 1,
                Err(_) => left += 1,
            }
        }
        let saved = self.commit_saves() && !restored.iter().any(|&i| self.project.nodes[i].dirty);
        if older + gone > 0 {
            let _ = self.reload_tree();
        }
        // A save that didn't work has said why.
        if !saved {
            return;
        }
        let s = |n: usize| if n == 1 { "" } else { "s" };
        let mut said = Vec::new();
        match (restored.len(), gone) {
            (0, 0) => {}
            (0, n) => said.push(format!(
                "kept the words of {n} scene{} that {} gone · they're in the Trash",
                s(n),
                if n == 1 { "is" } else { "are" }
            )),
            (r, 0) => said.push(format!(
                "restored {r} scene{} · the saved version is in its history",
                s(r)
            )),
            (r, n) => said.push(format!(
                "restored {r} scene{} · {n} more whose scene is gone {} in the Trash",
                s(r),
                if n == 1 { "is" } else { "are" }
            )),
        }
        if older > 0 {
            said.push(format!(
                "{older} older cop{} in the Trash",
                if older == 1 { "y is" } else { "ies are" }
            ));
        }
        if left > 0 {
            said.push(still_kept(left));
        }
        self.msg = said.join(" · ");
    }

    /// The saved versions it is. The recovered copies are set aside, not
    /// destroyed: in the Trash they can still be opened and copied from.
    fn keep_the_saved(&mut self, items: &[recovery::Pending]) {
        let root = self.project.root.clone();
        let left = items
            .iter()
            .filter(|it| recovery::to_trash(&root, it).is_err())
            .count();
        let reloaded = self.reload_tree();
        self.msg = if left > 0 {
            format!("kept the saved versions · {}", still_kept(left))
        } else if let Err(e) = reloaded {
            format!("couldn't re-read the tree: {e}")
        } else {
            "kept the saved versions · the recovered words are in the trash".into()
        };
    }
}

/// Copies that couldn't go where they were meant to.
fn still_kept(n: usize) -> String {
    let (copies, are) = if n == 1 {
        ("copy", "is")
    } else {
        ("copies", "are")
    };
    format!("{n} recovered {copies} couldn't be moved just now and {are} offered again next time")
}

pub(super) fn draw_recover(f: &mut Frame, app: &App, area: Rect, t: &Theme) {
    let Overlay::Recover { items, sel } = &app.overlay else {
        return;
    };
    let h = (items.len() as u16).min(8) + 10;
    let box_area = centred(area, 70, h);
    f.render_widget(Clear, box_area);
    let block = pane_block("RECOVERED WORDS", true, t);
    let inner = block.inner(box_area);
    f.render_widget(block, box_area);
    let dim = Style::default().fg(t.dim);
    let mut lines = vec![
        Line::from(Span::styled(
            " These changes were never saved last time. They're safe:",
            Style::default().fg(t.text),
        )),
        Line::from(""),
    ];
    for it in items.iter().take(8) {
        let when = it.when.map(|w| {
            let dt: chrono::DateTime<chrono::Local> = w.into();
            format!(" · {}", when_label(dt))
        });
        lines.push(Line::from(vec![
            Span::styled(" · ", Style::default().fg(t.dim)),
            Span::styled(it.title.clone(), Style::default().fg(t.accent)),
            Span::styled(
                if it.scene.exists() {
                    format!(
                        "  {} words kept, {} in the saved version{}",
                        thousands(it.recovered_words),
                        thousands(it.saved_words),
                        when.unwrap_or_default()
                    )
                } else {
                    // Deleted or renamed since: there's no saved version
                    // to weigh these against.
                    format!(
                        "  {} words kept, and its scene is gone{}",
                        thousands(it.recovered_words),
                        when.unwrap_or_default()
                    )
                },
                dim,
            ),
        ]));
    }
    if items.len() > 8 {
        lines.push(Line::from(Span::styled(
            format!("   and {} more", items.len() - 8),
            dim,
        )));
    }
    lines.push(Line::from(""));
    for (i, choice) in crate::app::RECOVER_CHOICES.iter().enumerate() {
        let on = i == *sel;
        lines.push(Line::from(vec![
            Span::styled(
                if on { " ▸ " } else { "   " },
                Style::default().fg(t.accent),
            ),
            Span::styled(
                choice.to_string(),
                if on {
                    Style::default().fg(t.accent).add_modifier(Modifier::BOLD)
                } else {
                    Style::default().fg(t.text)
                },
            ),
        ]));
    }
    lines.push(Line::from(""));
    lines.push(Line::from(vec![
        Span::styled(" ↑↓", key_style(t)),
        Span::styled(" choose   ", dim),
        Span::styled("↵", key_style(t)),
        Span::styled(" do it   ", dim),
        Span::styled("esc", key_style(t)),
        Span::styled(" decide later", dim),
    ]));
    f.render_widget(Paragraph::new(lines), inner);
}
