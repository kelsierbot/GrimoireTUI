//! Naming a new thing, renaming one, and the delete prompt.

use super::*;

impl App {
    pub(super) fn on_create_key(&mut self, key: Key) {
        let Overlay::Create { plan, buf, fresh } = &mut self.overlay else {
            return;
        };
        if name_key(buf, fresh, &mut self.caret, key) {
            return;
        }
        match key {
            Key::Enter => {
                let (plan, name) = (plan.clone(), buf.clone());
                self.overlay = Overlay::None;
                self.finish_create(plan, name);
            }
            Key::Esc => self.overlay = Overlay::None,
            _ => {}
        }
    }

    pub(super) fn on_rename_key(&mut self, key: Key) {
        let Overlay::Rename {
            path, buf, fresh, ..
        } = &mut self.overlay
        else {
            return;
        };
        if name_key(buf, fresh, &mut self.caret, key) {
            return;
        }
        match key {
            Key::Enter => {
                let (path, name) = (path.clone(), buf.clone());
                self.overlay = Overlay::None;
                self.finish_rename(path, name);
            }
            Key::Esc => self.overlay = Overlay::None,
            _ => {}
        }
    }

    /// Only `y` deletes. Enter is the fold key two rows up and the
    /// fingers know it — it must not be able to destroy a chapter.
    pub(super) fn on_confirm_key(&mut self, key: Key) {
        let Overlay::Confirm {
            path,
            name,
            permanent,
            holds,
            ..
        } = &mut self.overlay
        else {
            return;
        };
        match key {
            Key::Char('y') | Key::Char('Y') => {
                let (path, name, permanent) = (path.clone(), name.clone(), *permanent);
                let holds = std::mem::take(holds);
                self.overlay = Overlay::None;
                self.finish_delete(path, name, permanent, holds);
            }
            Key::Esc | Key::Enter | Key::Char('n') | Key::Char('N') | Key::Char('q') => {
                self.overlay = Overlay::None;
                self.msg = "kept it".into();
            }
            _ => {}
        }
    }
}

/// The keys a name box takes. A suggested name starts selected (`fresh`):
/// typing replaces it, `Backspace` or `Delete` clears it, and an arrow,
/// `Home` or `End` keeps it to mend.
fn name_key(buf: &mut String, fresh: &mut bool, caret: &mut Option<usize>, key: Key) -> bool {
    if std::mem::take(fresh) {
        match key {
            Key::Char(c) if !c.is_control() => buf.clear(),
            Key::Backspace | Key::Delete => {
                buf.clear();
                *caret = None;
                return true;
            }
            // Enter, Esc and the rest act on the name as it stands.
            Key::Left | Key::Right | Key::Home | Key::End => {}
            _ => {
                *fresh = true;
                return false;
            }
        }
        *caret = None;
    }
    line::edit(buf, caret, key, 60, |_| true)
}

pub(super) fn draw_create(f: &mut Frame, app: &App, area: Rect, t: &Theme) {
    let Overlay::Create { plan, buf, fresh } = &app.overlay else {
        return;
    };
    kit::Ask {
        title: &format!("NEW {}", plan.noun.to_uppercase()),
        says: &format!("It goes {}.", plan.place),
        buf,
        // A name can wait: the order in the outline names it till then.
        ghost: "a name, or leave it empty for now",
        // A suggested name is picked, because typing replaces it.
        picked: *fresh,
        foot: if *fresh {
            "type to change it   Enter create   Esc cancel"
        } else {
            "Enter create   Esc cancel"
        },
        ..Default::default()
    }
    .draw(f, app, area, t);
}

pub(super) fn draw_rename(f: &mut Frame, app: &App, area: Rect, t: &Theme) {
    let Overlay::Rename {
        buf, fresh, noun, ..
    } = &app.overlay
    else {
        return;
    };
    kit::Ask {
        title: &format!("RENAME {}", noun.to_uppercase()),
        says: "It keeps its place in the book. The file on disk is renamed to match.",
        buf,
        ghost: "a new name",
        // The old name is picked, because typing replaces it.
        picked: *fresh,
        foot: if *fresh {
            "type a new name   Enter rename   Esc cancel"
        } else {
            "Enter rename   Esc cancel"
        },
        ..Default::default()
    }
    .draw(f, app, area, t);
}

pub(super) fn draw_confirm(f: &mut Frame, app: &App, area: Rect, t: &Theme) {
    let Overlay::Confirm {
        path,
        name,
        noun,
        words,
        permanent,
        holds,
    } = &app.overlay
    else {
        return;
    };
    let emptying = !holds.is_empty();
    // What goes with it, its conflict copies too, and which.
    let copies = if path.is_file() && !*permanent {
        grimoire_core::sync::copies_of(path)
    } else {
        Vec::new()
    };
    let mut toll = match words {
        0 => "Nothing is written in it yet".to_string(),
        1 => "1 word goes with it".to_string(),
        n => format!("{} go with it", count(*n, "word")),
    };
    match copies.as_slice() {
        [] => {}
        [(_, c)] => toll += &format!(", and its {}", c.source.label()),
        more => toll += &format!(", and its {} conflict copies", more.len()),
    }
    toll.push('.');
    let fate = if emptying {
        "This is for good: nothing in it can be brought back."
    } else if *permanent {
        "It's in the Trash already, so this is for good."
    } else {
        "It moves to the Trash, where u brings it back."
    };
    let width = 60;
    let room = (width - kit::EDGES) as usize;
    let warn = Style::default().fg(t.warn);
    let quiet = Style::default().fg(if *permanent { t.warn } else { t.dim });
    let mut lines: Vec<Line> = Vec::new();
    for (words, style) in [(toll.as_str(), warn), (fate, quiet)] {
        lines.extend(
            wrap_words(words, room)
                .into_iter()
                .map(|l| Line::styled(l, style)),
        );
    }
    let title = if emptying {
        "EMPTY THE TRASH".to_string()
    } else {
        format!("DELETE {}", noun.to_uppercase())
    };
    let body = kit::Sheet {
        title: &title,
        says: &format!("Delete {name}?"),
        foot: if *permanent {
            "y delete for good   Esc keep it"
        } else {
            "y delete   Esc keep it"
        },
        width,
        rows: lines.len() as u16,
    }
    .open(f, app, area, t);
    f.render_widget(Paragraph::new(lines), body);
}
