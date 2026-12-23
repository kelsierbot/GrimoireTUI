//! Conflict copies — Grimoire's own and every sync app's — listed, and each
//! settled with both versions side by side: take the copy, keep the scene,
//! or keep both. Nothing is deleted; every choice undoes with Ctrl-Z.

use super::*;
use crate::app::click::Hit;
use grimoire_core::project::Settle;

/// The ways to settle one, in the order they're offered. Where the scene
/// itself is gone there's no both to keep.
const CHOICES: [Settle; 3] = [Settle::TakeCopy, Settle::KeepOriginal, Settle::KeepBoth];

fn ways(app: &App, copy: &Path) -> &'static [Settle] {
    let here = |i: usize| app.project.nodes[i].path == copy;
    let copy = (0..app.project.nodes.len()).find(|&i| here(i));
    match copy.and_then(|i| app.original_of(i)) {
        Some(_) => &CHOICES,
        None => &CHOICES[..2],
    }
}

/// Whose copy it is: "Dropbox copy".
fn label_of(app: &App, copy: usize) -> &str {
    let of = app.project.nodes[copy].copy_of.as_ref();
    of.map_or("copy", |c| c.source.label())
}

/// What its scene is called, or the copy itself where that's gone.
fn title_of(app: &App, copy: usize) -> &str {
    &app.project.nodes[app.original_of(copy).unwrap_or(copy)].title
}

impl App {
    /// Every conflict copy in the book (the trash's don't count).
    pub fn conflicts(&self) -> Vec<usize> {
        (0..self.project.nodes.len())
            .filter(|&i| self.project.nodes[i].copy_of.is_some() && !self.project.in_trash(i))
            .collect()
    }

    /// The scene a copy is a copy of, if it's in the tree.
    pub(crate) fn original_of(&self, copy: usize) -> Option<usize> {
        let n = &self.project.nodes[copy];
        let of = n.copy_of.as_ref()?;
        let want = n.path.with_file_name(format!("{}.md", of.original));
        self.project.nodes.iter().position(|m| m.path == want)
    }

    pub fn open_conflicts(&mut self) {
        self.flush();
        if self.conflicts().is_empty() {
            self.msg = "no conflicts · every scene has one version".into();
            return;
        }
        self.overlay = Overlay::Conflicts { sel: 0 };
    }

    pub(super) fn on_conflicts_key(&mut self, key: Key) {
        let list = self.conflicts();
        let Overlay::Conflicts { sel } = &mut self.overlay else {
            return;
        };
        if list_nav(key, sel, list.len(), LIST) {
            return;
        }
        match key {
            Key::Enter => {
                if let Some(&copy) = list.get(*sel) {
                    self.show_conflict(copy);
                }
            }
            Key::Esc => self.overlay = Overlay::None,
            _ => {}
        }
    }

    /// Open the scene, show the copy beside it, and ask.
    fn show_conflict(&mut self, copy: usize) {
        let path = self.project.nodes[copy].path.clone();
        if let Some(orig) = self.original_of(copy) {
            if self.open != Some(orig) {
                self.reveal(orig);
                self.open_scene(orig);
            }
            if self.side_room {
                self.close_codex();
                self.beside = Some(BesidePane {
                    path: path.clone(),
                    scroll: 0,
                });
            }
        } else {
            // Its original is gone: show the copy itself.
            self.reveal(copy);
            self.open_scene(copy);
        }
        self.overlay = Overlay::Settle {
            original_seen: self
                .original_of(copy)
                .and_then(|i| self.project.nodes[i].seen),
            copy_seen: self.project.nodes[copy].seen,
            copy: path,
            sel: 0,
        };
    }

    pub(super) fn on_settle_key(&mut self, key: Key) {
        let ways = match &self.overlay {
            Overlay::Settle { copy, .. } => ways(self, copy),
            _ => return,
        };
        let Overlay::Settle {
            copy,
            sel,
            original_seen,
            copy_seen,
        } = &mut self.overlay
        else {
            return;
        };
        if list_nav(key, sel, ways.len(), RING) {
            return;
        }
        let pick = match key {
            Key::Enter => Some(*sel),
            Key::Char(c @ '1'..='3') => Some(c as usize - '1' as usize),
            _ => None,
        };
        let copy = copy.clone();
        if let Some(i) = pick {
            let seen = (*original_seen, *copy_seen);
            if let Some(&how) = ways.get(i) {
                self.settle_copy(copy, how, seen);
            }
            return;
        }
        if key == Key::Esc {
            self.close_beside_of(&copy);
            self.overlay = Overlay::Conflicts { sel: 0 };
        }
    }

    fn close_beside_of(&mut self, copy: &Path) {
        if self.beside.as_ref().is_some_and(|b| b.path == copy) {
            self.close_beside();
        }
    }

    /// Settle the copy at `copy` the way chosen, and make it one undo step.
    pub(crate) fn settle_copy(
        &mut self,
        copy: PathBuf,
        how: Settle,
        displayed: (Option<Fingerprint>, Option<Fingerprint>),
    ) {
        self.flush();
        if !self.commit_saves() {
            return;
        }
        let Some(ci) = self.project.nodes.iter().position(|n| n.path == copy) else {
            self.overlay = Overlay::None;
            self.msg = "that copy isn't there any more".into();
            return;
        };
        let label = label_of(self, ci).to_string();
        let title = title_of(self, ci).to_string();
        let gone = self.original_of(ci).is_none();
        let seen = displayed.0;
        let Some(of) = &self.project.nodes[ci].copy_of else {
            self.overlay = Overlay::None;
            return;
        };
        let original_path = copy.with_file_name(format!("{}.md", of.original));
        if (Fingerprint::read(&original_path), Fingerprint::read(&copy)) != displayed {
            self.overlay = Overlay::Conflicts { sel: 0 };
            if self.reload_tree().is_ok()
                && let Some(index) = self
                    .project
                    .nodes
                    .iter()
                    .position(|n| n.path == copy && n.copy_of.is_some())
            {
                self.show_conflict(index);
            }
            self.msg = "A version changed. Compare the current scenes and choose again.".into();
            return;
        }
        let root = self.project.root.clone();
        self.close_beside_of(&copy);
        let done = match project::settle_compared(&root, &copy, how, seen, displayed.1) {
            Ok(done) => done,
            Err(e) => {
                self.overlay = Overlay::None;
                self.msg = format!("Couldn't finish settling: {e}");
                return;
            }
        };
        self.follow_many(&done.moves);
        let m = self.mod_label();
        let (what, said) = match how {
            Settle::TakeCopy if gone => (
                format!("put the {label} of {title} in its place"),
                format!("the {label} is the scene now · {m}Z undoes it"),
            ),
            Settle::KeepOriginal if gone => (
                format!("send the {label} of {title} to the Trash"),
                format!("the {label} is in the Trash · {m}Z undoes it"),
            ),
            Settle::TakeCopy => (
                format!("take the {label} of {title}"),
                format!(
                    "{title} has the {label}'s words now, and its own are in its history (H) · {m}Z undoes it"
                ),
            ),
            Settle::KeepOriginal => (
                format!("keep {title} over its {label}"),
                format!("kept {title} as it was · the {label} is in the Trash · {m}Z undoes it"),
            ),
            Settle::KeepBoth => (
                format!("keep both versions of {title}"),
                format!(
                    "kept both · the {label} is a scene of its own, right after it · {m}Z undoes it"
                ),
            ),
        };
        let kept = done.kept.clone();
        self.record(TreeStep::Settled {
            what,
            moves: done.moves,
            texts: done.texts,
            links: done.links,
        });
        if let Err(e) = self.reload_tree() {
            self.overlay = Overlay::None;
            self.msg = format!("settled, but couldn't re-read the tree: {e}");
            return;
        }
        if let Some(i) = kept.and_then(|k| self.project.nodes.iter().position(|n| n.path == k)) {
            self.reveal(i);
        }
        // More to settle: back to the list; otherwise done.
        self.overlay = if done.warning.is_some() || self.conflicts().is_empty() {
            Overlay::None
        } else {
            Overlay::Conflicts { sel: 0 }
        };
        self.msg = done.warning.unwrap_or(said);
    }
}

/// How much longer or shorter the copy is than its scene, in words.
fn difference(app: &App, copy: usize) -> String {
    let Some(orig) = app.original_of(copy) else {
        return "its scene is gone".into();
    };
    let words = |i: usize| app.project.nodes[i].words();
    let (theirs, ours) = (words(copy), words(orig));
    let by = count(theirs.abs_diff(ours), "word");
    match theirs.cmp(&ours) {
        std::cmp::Ordering::Equal => "same length".into(),
        std::cmp::Ordering::Greater => format!("{by} longer"),
        std::cmp::Ordering::Less => format!("{by} shorter"),
    }
}

fn modified(app: &App, i: usize) -> String {
    std::fs::metadata(&app.project.nodes[i].path)
        .and_then(|m| m.modified())
        .map(|t| when_label(chrono::DateTime::<chrono::Local>::from(t)))
        .unwrap_or_default()
}

pub(super) fn draw_conflicts(f: &mut Frame, app: &App, area: Rect, t: &Theme) {
    let Overlay::Conflicts { sel } = &app.overlay else {
        return;
    };
    let list = app.conflicts();
    let body = kit::Sheet {
        title: "SETTLE CONFLICTS",
        says: "Two devices wrote in the same scene, so there are two versions of it. Both are safe: nothing goes away until you choose, and you can undo it after.",
        foot: "↑↓ choose   Enter see both   Esc close",
        width: 84,
        rows: list.len().clamp(1, 14) as u16,
    }
    .open(f, app, area, t);
    if list.is_empty() {
        kit::nothing(f, body, "All settled.", t);
        return;
    }
    kit::list(
        f,
        app,
        body,
        (*sel, list.len()),
        Hit::Row,
        t,
        |k, on, room| {
            let i = list[k];
            let name = format!("{} · {}", title_of(app, i), label_of(app, i));
            let about = format!("{} · {}", modified(app, i), difference(app, i));
            kit::row(on, &name, &about, room, t)
        },
    );
}

pub(super) fn draw_settle(f: &mut Frame, app: &App, area: Rect, t: &Theme) {
    let Overlay::Settle { copy, sel, .. } = &app.overlay else {
        return;
    };
    let Some(ci) = app.project.nodes.iter().position(|n| &n.path == copy) else {
        return;
    };
    let label = label_of(app, ci);
    let here = app.original_of(ci).is_some();
    let side = app.beside.as_ref().is_some_and(|b| &b.path == copy);
    let by = difference(app, ci);
    let says = match (here, side) {
        (true, true) => format!("Your scene is on the left, the {label} on the right ({by})."),
        (true, false) => format!("There's a {label} of this scene ({by})."),
        (false, _) => {
            format!("This is the {label}. The scene it was a copy of isn't in the book any more.")
        }
    };
    let take = format!("Take the {label}");
    let way = |key, name, about| kit::Choice {
        name,
        key: Some(key),
        about,
    };
    let ways = if here {
        vec![
            way(
                '1',
                &take,
                "Its words become the scene. The scene's own words go into its history.",
            ),
            way(
                '2',
                "Keep the scene as it is",
                "The copy goes to the Trash.",
            ),
            way(
                '3',
                "Keep both",
                "The copy becomes a scene of its own, right after this one.",
            ),
        ]
    } else {
        vec![
            way(
                '1',
                "Make it the scene",
                "It takes the place and the name of the one that's gone.",
            ),
            way(
                '2',
                "Send it to the Trash",
                "You can still read it there, or bring it back.",
            ),
        ]
    };
    // Low on the screen, so both versions stay readable above it.
    let w = area.width.saturating_sub(4).min(84) - kit::EDGES.min(area.width.saturating_sub(4));
    let page = Rect::new(
        area.x + (area.width - w) / 2,
        area.y,
        w,
        area.height.saturating_sub(1),
    );
    let body = kit::Sheet {
        title: &format!("SETTLE · {}", title_of(app, ci).to_uppercase()),
        says: &says,
        foot: "↑↓ choose   Enter do it   Esc back",
        rows: kit::choices_rows(&ways, w),
        ..Default::default()
    }
    .open_low(f, app, area, page, t);
    kit::choices(f, app, body, *sel, &ways, t);
}
