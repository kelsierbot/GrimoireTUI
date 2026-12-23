//! A scene's details, or a notebook entry's, in one box: what the corkboard
//! shows on its card, plus the word target, whether it goes in exports, and
//! the other names the notebook knows someone by. All of it is the scene's
//! frontmatter, written the way it's written by hand.

use super::*;
use grimoire_core::cork::STATUSES;

/// The rows of a Details box, in order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Field {
    Status,
    Pov,
    Synopsis,
    Target,
    InExports,
    Aliases,
}

/// Whether a row is typed on, and not one of a few to choose from.
pub(super) fn typed_in(field: &Field) -> bool {
    !matches!(field, Field::Status | Field::InExports)
}

impl App {
    /// Details for the scene being written, or the scene or note the
    /// outline is on.
    pub fn open_details(&mut self) {
        let idx = if self.focus == Focus::Editor {
            self.open
        } else {
            self.visible.get(self.sel).copied()
        };
        let Some(idx) = idx.filter(|&i| self.project.nodes[i].kind == Kind::Scene) else {
            self.msg = "details are for a scene or a note · pick one in the outline".into();
            return;
        };
        let n = &self.project.nodes[idx];
        let get = |k: &str| n.meta(k).unwrap_or_default();
        let fields = if n.in_manuscript {
            vec![
                Field::Status,
                Field::Pov,
                Field::Synopsis,
                Field::Target,
                Field::InExports,
            ]
        } else if around_the_story(n) {
            vec![Field::InExports]
        } else {
            vec![Field::Aliases, Field::Synopsis]
        };
        let aliases = n
            .front
            .as_deref()
            .map(grimoire_core::codex::aliases)
            .unwrap_or_default()
            .join(", ");
        self.overlay = Overlay::Details {
            path: n.path.clone(),
            sel: 0,
            fields,
            status: n.status.clone().unwrap_or_default(),
            pov: get("pov"),
            synopsis: get("synopsis"),
            target: line::in_threes(&get("target")),
            compile: n.compile,
            aliases,
        };
    }

    pub(super) fn on_details_key(&mut self, key: Key) {
        let Overlay::Details {
            sel,
            fields,
            status,
            pov,
            synopsis,
            target,
            compile,
            aliases,
            ..
        } = &mut self.overlay
        else {
            return;
        };
        let field = fields[*sel];
        let text = match field {
            Field::Pov => Some(pov),
            Field::Synopsis => Some(synopsis),
            Field::Aliases => Some(aliases),
            _ => None,
        };
        match key {
            Key::Up | Key::BackTab => {
                *sel = (*sel + fields.len() - 1) % fields.len();
                self.caret = None;
            }
            Key::Down | Key::Tab => {
                *sel = (*sel + 1) % fields.len();
                self.caret = None;
            }
            Key::Enter => self.save_details(),
            Key::Esc => {
                self.overlay = Overlay::None;
                self.msg = "details left as they were".into();
            }
            Key::Left | Key::Right | Key::Char(' ') if field == Field::Status => {
                let at = STATUSES
                    .iter()
                    .position(|s| s.eq_ignore_ascii_case(status.trim()));
                let n = STATUSES.len();
                let next = match (at, key) {
                    (None, _) => 0,
                    (Some(i), Key::Left) => (i + n - 1) % n,
                    (Some(i), _) => (i + 1) % n,
                };
                *status = STATUSES[next].to_string();
            }
            Key::Left | Key::Right | Key::Char(' ') if field == Field::InExports => {
                *compile = !*compile;
            }
            _ if field == Field::Target => {
                line::number(target, &mut self.caret, key, 7, &mut false);
            }
            _ => {
                if let Some(t) = text {
                    line::edit(t, &mut self.caret, key, 500, |_| true);
                }
            }
        }
    }

    fn save_details(&mut self) {
        let Overlay::Details {
            path,
            status,
            pov,
            synopsis,
            target,
            compile,
            aliases,
            fields,
            ..
        } = std::mem::replace(&mut self.overlay, Overlay::None)
        else {
            return;
        };
        let Some(idx) = self.project.nodes.iter().position(|n| n.path == path) else {
            self.msg = "that scene isn't there any more".into();
            return;
        };
        let title = self.project.nodes[idx].title.clone();
        let saved = self.change_details(idx, format!("the details of {title}"), |node| {
            let mut changed = false;
            for f in &fields {
                changed |= match f {
                    Field::Status => set(node, "status", &status),
                    Field::Pov => set(node, "pov", &pov),
                    Field::Synopsis => set(node, "synopsis", &synopsis),
                    Field::Target => {
                        let was = line::in_threes(node.meta("target").unwrap_or_default().trim());
                        was != target && set(node, "target", &target.replace(',', ""))
                    }
                    Field::InExports if node.compile != compile => {
                        node.set_meta("compile", if compile { "true" } else { "false" });
                        node.compile = compile;
                        true
                    }
                    Field::InExports => false,
                    Field::Aliases => {
                        let was = node
                            .front
                            .as_deref()
                            .map(grimoire_core::codex::aliases)
                            .unwrap_or_default();
                        let list: Vec<String> = aliases
                            .split(',')
                            .map(|a| a.trim().to_string())
                            .filter(|a| !a.is_empty())
                            .collect();
                        // As the box showed them: a name with a comma in it is
                        // left alone until somebody types here.
                        let new = aliases.trim() != was.join(", ") && was != list;
                        if new {
                            node.set_meta_list("aliases", &list);
                        }
                        new
                    }
                };
            }
            changed
        });
        if saved {
            if fields.contains(&Field::Aliases) {
                self.rebuild_codex();
            }
            self.msg = format!("{title} · details saved");
        }
    }
}

/// A page of the finished book that isn't the story: a title page, thanks.
fn around_the_story(n: &project::Node) -> bool {
    matches!(
        n.area,
        project::Area::FrontMatter | project::Area::BackMatter
    )
}

/// Write one line of what's known about a scene, only when it says something
/// new: a key that nobody set isn't added. Says whether it did.
pub(super) fn set(node: &mut project::Node, key: &str, now: &str) -> bool {
    let new = node.meta(key).unwrap_or_default().trim() != now.trim();
    if new {
        node.set_meta(key, now);
    }
    new
}

pub(super) fn draw_details(f: &mut Frame, app: &App, area: Rect, t: &Theme) {
    let Overlay::Details {
        path,
        sel,
        fields,
        status,
        pov,
        synopsis,
        target,
        compile,
        aliases,
    } = &app.overlay
    else {
        return;
    };
    let node = app.project.nodes.iter().find(|n| &n.path == path);
    let title = node.map(|n| n.title.to_uppercase()).unwrap_or_default();
    let scene = node.is_none_or(|n| n.in_manuscript);
    let page = node.is_some_and(around_the_story);
    let (kind, says) = if scene {
        (
            "SCENE",
            "What you know about this scene. Fill in what helps, and leave the rest.",
        )
    } else if page {
        (
            "PAGE",
            "Does this page go into the finished book, or not yet?",
        )
    } else {
        ("NOTE", "What the notebook knows about this note.")
    };
    let rows = fields
        .iter()
        .map(|field| match field {
            Field::Status => kit::Row {
                label: "How far along",
                value: kit::Value::OneOf(
                    &STATUSES,
                    STATUSES
                        .iter()
                        .position(|s| s.eq_ignore_ascii_case(status.trim())),
                ),
                about: "The corkboard shows it on the scene's card, and “Next scene still in draft” goes by it.",
            },
            Field::Pov => kit::Row {
                label: "Point of view",
                value: kit::Value::words(pov, "a name"),
                about: "Whose eyes the scene is seen through. The corkboard can show one person's scenes.",
            },
            Field::Synopsis => kit::Row {
                label: if scene { "What happens" } else { "In a line" },
                value: kit::Value::words(synopsis, "one line"),
                about: if scene {
                    "One line about the scene. It's the text on its card on the corkboard."
                } else {
                    "Who or what this is, kept at the top of the note's own file."
                },
            },
            Field::Target => kit::Row {
                label: "Word goal",
                value: kit::Value::number(target, "words"),
                about: "How long you mean the scene to be. The top of the page shows how far along it is.",
            },
            Field::InExports => kit::Row {
                label: "When you export",
                value: kit::Value::yes_no(*compile, &["goes in", "left out"]),
                about: if page {
                    "A page that's left out stays here, and no reader gets to see it."
                } else {
                    "A scene that's left out stays here in the book, and only here."
                },
            },
            Field::Aliases => kit::Row {
                label: "Other names",
                value: kit::Value::words(aliases, "Wren, the keeper"),
                about: "Put commas between them. These light up on the page too, and lead here.",
            },
        })
        .collect();
    kit::Form {
        title: &format!("{kind} DETAILS · {title}"),
        says,
        rows,
        sel: *sel,
        enter: "save",
        esc: "cancel",
        width: 78,
    }
    .draw(f, app, area, t);
}
