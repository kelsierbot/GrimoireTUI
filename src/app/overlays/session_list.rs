//! Writing sessions: turning them on, the list, what changed in one of them,
//! and bringing a scene back the way it was then.

use super::*;
use crate::app::Then;
use crate::app::click::Hit;
use grimoire_core::project::split_frontmatter;
use grimoire_core::sessions::{Change, ChangeKind, Session};
use ratatui::crossterm::event::KeyCode;

/// The columns the list and the changes take, where there's room.
const WIDE: u16 = 92;

impl App {
    pub(super) fn on_sessions_off_key(&mut self, key: Key) {
        match key {
            Key::Enter | Key::Char('y' | 'Y') => {}
            Key::Esc | Key::Char('n' | 'N' | 'q') => {
                self.overlay = Overlay::None;
                return;
            }
            _ => return,
        }
        self.overlay = Overlay::None;
        self.commit_saves();
        self.save_resume(true);
        match sessions::enable(&self.project.root) {
            Ok(()) => {
                self.sessions_on = true;
                self.open_sessions();
                self.msg =
                    "writing sessions are on · each one is kept when you close the book".into();
            }
            Err(e) => self.msg = format!("couldn't turn writing sessions on: {e}"),
        }
    }

    pub(super) fn on_sessions_key(&mut self, key: Key) {
        let Overlay::Sessions {
            list, sel, changes, ..
        } = &mut self.overlay
        else {
            return;
        };
        if let Some((which, items, csel)) = changes {
            if list_nav(key, csel, items.len(), LIST) {
                return;
            }
            match key {
                Key::Enter | Key::Right | Key::Char('l') => {
                    if let (Some(s), Some(c)) =
                        (list.get(*which).cloned(), items.get(*csel).cloned())
                    {
                        self.open_session_diff(&s, &c);
                    }
                }
                Key::Esc | Key::Left | Key::Char('h') => *changes = None,
                _ => {}
            }
            return;
        }
        if list_nav(key, sel, list.len(), LIST) {
            return;
        }
        match key {
            Key::Enter | Key::Right | Key::Char('l') => {
                if let Some(s) = list.get(*sel) {
                    match sessions::changes(&self.project.root, &s.hash) {
                        Ok(mut items) => {
                            // The story first, then the notebook, as in the outline.
                            items.sort_by_key(|c| !c.path.starts_with("manuscript"));
                            *changes = Some((*sel, items, 0));
                        }
                        Err(e) => self.msg = format!("couldn't read that session: {e}"),
                    }
                }
            }
            Key::Char('s') => {
                self.overlay = Overlay::None;
                if let Some(label) = self.save_session() {
                    self.msg = format!("kept: {label}");
                }
                self.open_sessions();
            }
            Key::Esc | Key::Char('q') => self.overlay = Overlay::None,
            _ => {}
        }
    }

    /// What changed in one scene or note in that session.
    fn open_session_diff(&mut self, s: &Session, c: &Change) {
        let root = &self.project.root;
        let read = |hash: String, path: &Path| {
            let text = sessions::file_at(root, &hash, path).ok().flatten()?;
            let path = path.to_path_buf();
            Some(Then { hash, path, text })
        };
        let from = match &c.kind {
            ChangeKind::Renamed { from } => from,
            _ => &c.path,
        };
        let was = read(format!("{}^", s.hash), from);
        let then = read(s.hash.clone(), &c.path);
        let Some(last) = then.as_ref().or(was.as_ref()) else {
            self.msg = "couldn't read that scene from the session".into();
            return;
        };
        let words = |t: Option<&Then>| t.map_or(String::new(), |t| split_frontmatter(&t.text).1);
        let diff = Overlay::SessionDiff {
            title: last.title(),
            says: if is_start(s) {
                "The way it was when you turned writing sessions on.".into()
            } else {
                format!("What you changed in this one: {}.", s.label)
            },
            before: words(was.as_ref()),
            after: words(then.as_ref()),
            scroll: 0,
            back: [then, was],
        };
        // The list as it stands, to come back to: the same session, the same
        // scene in it.
        self.sessions_back = Some(std::mem::replace(&mut self.overlay, diff));
    }

    pub(super) fn on_session_diff_key(&mut self, key: Key) {
        let ends = self.reads.get();
        let Overlay::SessionDiff { scroll, back, .. } = &mut self.overlay else {
            return;
        };
        let [then, was] = back;
        let picked = match key {
            Key::Enter => then.clone().or_else(|| was.clone()),
            Key::Char('b') if then.is_some() => was.clone(),
            Key::Esc | Key::Left | Key::Char('h' | 'q') => {
                self.overlay = self.sessions_back.take().unwrap_or(Overlay::None);
                return;
            }
            _ => {
                versions::read_on_key(key, scroll, ends);
                return;
            }
        };
        if let Some(version) = picked {
            self.bring_back(&version);
        }
    }

    /// Bring a scene back the way it was: into the scene it is today,
    /// wherever that has gone and whatever it's called now, or into the book
    /// again if it isn't there any more.
    fn bring_back(&mut self, then: &Then) {
        if !self.commit_saves() {
            return;
        }
        let root = self.project.root.clone();
        let now = match sessions::where_now(&root, &then.hash, &then.path) {
            Ok(rel) => rel.map(|rel| root.join(rel)),
            Err(e) => {
                self.msg = format!("couldn't look for it in the book: {e:#}");
                return;
            }
        };
        let here = |p: &PathBuf| self.project.nodes.iter().any(|n| &n.path == p);
        match now.filter(here) {
            Some(path) if fs::read_to_string(&path).is_ok_and(|now| now == then.text) => {
                self.msg = "it's just as it was then already".into();
            }
            Some(path) => {
                self.overlay = Overlay::None;
                self.sessions_back = None;
                self.restore_version(&path, &then.text);
            }
            None => self.put_back(then),
        }
    }

    /// A scene that isn't in the book any more comes back as a scene.
    fn put_back(&mut self, then: &Then) {
        let before = self.project.total_words();
        let root = &self.project.root;
        let path = match grimoire_core::project::bring_back(root, &then.path, &then.text) {
            Ok(path) => path,
            Err(e) => {
                self.msg = format!("couldn't bring it back: {e:#}");
                return;
            }
        };
        self.overlay = Overlay::None;
        self.sessions_back = None;
        self.undo_stash.remove(&path);
        let title = then.title();
        self.record(TreeStep::Created {
            what: format!("bring back {title}"),
            path: path.clone(),
            trashed: None,
        });
        if let Err(e) = self.reload_tree() {
            self.msg = format!("it's back, but couldn't re-read the tree: {e}");
            return;
        }
        // Words from another day aren't today's.
        self.keep_today(before);
        if let Some(i) = self.project.nodes.iter().position(|n| n.path == path) {
            self.reveal(i);
            self.open_scene(i);
            self.focus = Focus::Editor;
        }
        // Undo is this, until something is typed.
        self.replace_undoable = true;
        let m = self.mod_label();
        self.msg = format!("{title} is back in the book · {m}Z takes it out again");
    }
}

/// The first one is the book as it was, not a session yet.
fn is_start(s: &Session) -> bool {
    s.label == sessions::FIRST_LABEL
}

/// What a session is called in these boxes.
fn name_of(s: &Session) -> &str {
    if is_start(s) {
        "The book when you turned this on"
    } else {
        &s.label
    }
}

/// What's at that path of the book now, by its title.
fn title_at<'a>(app: &'a App, rel: &Path) -> Option<&'a str> {
    let path = app.project.root.join(rel);
    let node = app.project.nodes.iter().find(|n| n.path == path)?;
    Some(&node.title)
}

/// What became of a scene in a session, in a few words.
fn what_changed(c: &Change) -> String {
    let (was, now) = (c.words_before, c.words_after);
    let name = grimoire_core::titles::of_file;
    match &c.kind {
        ChangeKind::Added => format!("new · {}", count(now, "word")),
        ChangeKind::Deleted => format!("removed · {}", count(was, "word")),
        ChangeKind::Renamed { from } if was == now => {
            let same = name(from) == name(&c.path);
            if same { "moved" } else { "renamed" }.into()
        }
        _ if now > was => format!("{} added", count(now - was, "word")),
        _ if now < was => format!("{} cut", count(was - now, "word")),
        _ => "revised".into(),
    }
}

pub(super) fn draw_sessions_off(f: &mut Frame, app: &App, area: Rect, t: &Theme) {
    let body = kit::Sheet {
        title: "WRITING SESSIONS",
        says: "Grimoire can keep how the whole book stood each time you stop writing. Look back at any evening, see what you wrote and what you cut, and bring a scene back.",
        foot: "Enter turn it on for this book   Esc not now",
        width: 72,
        rows: 6,
    }
    .open(f, app, area, t);
    let label = format!(
        "Tuesday evening · {} Two · 1,240 words",
        app.project.meta.part_label
    );
    let like = Line::styled(
        "Each one is named like a line in a diary:",
        Style::default().fg(t.dim),
    );
    f.render_widget(like, kit::line_of(body, 0));
    let label = Line::styled(label, Style::default().fg(t.accent));
    f.render_widget(label, kit::line_of(body, 1));
    let how = "It uses Git, which is on this computer already. Everything stays here, outside the book's folder, and only for you.";
    kit::nothing(f, kit::below(body, 3), how, t);
}

pub(super) fn draw_sessions(f: &mut Frame, app: &App, area: Rect, t: &Theme) {
    let Overlay::Sessions {
        list,
        sel,
        pending,
        backup,
        changes,
    } = &app.overlay
    else {
        return;
    };
    if let Some((which, items, csel)) = changes {
        if let Some(s) = list.get(*which) {
            draw_one_session(f, app, area, (s, items, *csel), t);
        }
        return;
    }
    let over = 1 + u16::from(pending.is_some());
    let body = kit::Sheet {
        title: "WRITING SESSIONS",
        says: "How the whole book stood each time you stopped writing, newest first.",
        foot: if pending.is_some() {
            "↑↓ choose   Enter what changed   s keep this one now   Esc close"
        } else {
            "↑↓ choose   Enter what changed   Esc close"
        },
        width: WIDE,
        rows: over + list.len().clamp(1, 24) as u16,
    }
    .open(f, app, area, t);
    let room = body.width as usize;
    let head = kit::heading_with(&count(list.len(), "session"), backup, room, t);
    f.render_widget(head, kit::line_of(body, 0));
    if let Some(now) = pending {
        let at = kit::line_of(body, 1);
        f.render_widget(kit::row(false, now, "now, not kept yet", room, t), at);
        app.lands(at, kit::press(KeyCode::Char('s')));
    }
    let rows = kit::below(body, over);
    if list.is_empty() {
        let words = "None yet. The first one is kept when you close the book.";
        kit::nothing(f, rows, words, t);
        return;
    }
    kit::list(
        f,
        app,
        rows,
        (*sel, list.len()),
        Hit::Row,
        t,
        |i, on, room| kit::row(on, name_of(&list[i]), &when_label(list[i].when), room, t),
    );
}

/// The scenes and notes one session changed.
fn draw_one_session(
    f: &mut Frame,
    app: &App,
    area: Rect,
    (s, items, sel): (&Session, &[Change], usize),
    t: &Theme,
) {
    let body = kit::Sheet {
        title: "WRITING SESSIONS",
        says: if is_start(s) {
            "Every scene and note, the way it was that day."
        } else {
            "The scenes and notes you worked on in this one."
        },
        foot: "↑↓ choose   Enter see the changes   Esc back to the sessions",
        width: WIDE,
        rows: 1 + items.len().clamp(1, 24) as u16,
    }
    .open(f, app, area, t);
    let head = kit::heading_with(name_of(s), &when_label(s.when), body.width as usize, t);
    f.render_widget(head, kit::line_of(body, 0));
    let rows = kit::below(body, 1);
    if items.is_empty() {
        kit::nothing(f, rows, "No scene or note changed in this one.", t);
        return;
    }
    kit::list(
        f,
        app,
        rows,
        (sel, items.len()),
        Hit::Row,
        t,
        |i, on, room| {
            let c = &items[i];
            let name = title_at(app, &c.path)
                .map_or_else(|| grimoire_core::titles::of_file(&c.path), String::from);
            let chapter = c.path.parent().and_then(|p| title_at(app, p));
            let what = if is_start(s) {
                count(c.words_after, "word")
            } else {
                what_changed(c)
            };
            let about = chapter.map_or(what.clone(), |ch| format!("{ch} · {what}"));
            kit::row(on, &name, &about, room, t)
        },
    );
}

pub(super) fn draw_session_diff(f: &mut Frame, app: &App, area: Rect, t: &Theme) {
    let Overlay::SessionDiff {
        title,
        says,
        before,
        after,
        scroll,
        back,
    } = &app.overlay
    else {
        return;
    };
    let wide = area.width.saturating_sub(4).min(WIDE);
    let pieces = grimoire_core::history::diff(before, after);
    let room = wide.saturating_sub(kit::EDGES) as usize;
    let (body, first) = diff_lines(&pieces, room, t);
    let page = kit::Sheet {
        title: &format!("WRITING SESSIONS · {}", title.to_uppercase()),
        says,
        foot: match back {
            [Some(_), Some(_)] => {
                "↑↓ read on   Enter bring it back   b as it was before   Esc back"
            }
            _ => "↑↓ read on   Enter bring it back   Esc back",
        },
        width: wide,
        rows: (body.len() as u16).clamp(6, 30) + versions::HEAD,
    }
    .open(f, app, area, t);
    let same = "The words didn't change in this one.";
    versions::draw_changes(
        f,
        app,
        page,
        (body, first, versions::changed(&pieces)),
        ["cut then", "written then", same],
        *scroll,
        t,
    );
}
