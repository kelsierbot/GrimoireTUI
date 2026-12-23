//! Words that couldn't be saved last time, offered back on launch.

use super::*;

/// What can become of them. No letters here: only Enter decides.
const CHOICES: [kit::Choice; 3] = [
    kit::Choice {
        name: "Put them back",
        key: None,
        about: "Each scene gets these words. What it says now goes into its history.",
    },
    kit::Choice {
        name: "Keep the saved versions",
        key: None,
        about: "The scenes stay as they are. These words go to the Trash, where you can still read them.",
    },
    kit::Choice {
        name: "Decide later",
        key: None,
        about: "They wait, and Grimoire asks again when you next open the book.",
    },
];

/// The most scenes named one by one.
const NAMED: usize = 8;

impl App {
    pub(super) fn on_recover_key(&mut self, key: Key) {
        let Overlay::Recover { items, sel } = &mut self.overlay else {
            return;
        };
        if list_nav(key, sel, CHOICES.len(), LIST) {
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
                self.msg = "your words wait · Grimoire asks again next time".into();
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
            "kept the saved versions · the recovered words are in the Trash".into()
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
    let wide = area.width.saturating_sub(2).min(74);
    let ways = kit::choices_rows(&CHOICES, wide.saturating_sub(kit::EDGES));
    // The choices first: a short window names fewer of the scenes.
    let spare = area.height.saturating_sub(ways + 9).max(1) as usize;
    let named = match items.len() {
        n if n <= NAMED.min(spare) => n,
        _ => NAMED.min(spare).saturating_sub(1),
    };
    let more = items.len() - named;
    let rows = (named + usize::from(more > 0)) as u16;
    let body = kit::Sheet {
        title: "RECOVERED WORDS",
        says: "Grimoire closed last time before these words were saved. They're safe. What should happen with them?",
        foot: "↑↓ choose   Enter do it   Esc decide later",
        width: wide,
        rows: rows + 1 + ways,
    }
    .open(f, app, area, t);
    for (n, it) in items.iter().take(named).enumerate() {
        let words = count(it.recovered_words, "word");
        // Deleted or renamed since, there's no saved version to weigh these
        // against.
        let mut about = if it.scene.exists() {
            format!("{words}, {} saved", thousands(it.saved_words))
        } else {
            format!("{words}, scene gone")
        };
        if let Some(when) = it.when {
            let when = when_label(chrono::DateTime::<chrono::Local>::from(when));
            about = format!("{about} · {when}");
        }
        let line = kit::row(false, &it.title, &about, body.width as usize, t);
        f.render_widget(line, kit::line_of(body, n as u16));
    }
    if more > 0 {
        let line = Line::styled(format!("  and {more} more"), Style::default().fg(t.dim));
        f.render_widget(line, kit::line_of(body, named as u16));
    }
    kit::choices(f, app, kit::below(body, rows + 1), *sel, &CHOICES, t);
}
