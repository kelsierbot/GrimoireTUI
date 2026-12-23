//! The command palette: one box that finds any action, scene, note or theme
//! by typing a few letters of its name, and shows the key that does the same
//! thing — so using it teaches the shortcuts.

use grimoire_core::project::Kind;

/// Everything the palette can do. Scenes and notes are opened by path.
#[derive(Debug, Clone, PartialEq)]
pub enum Action {
    NewScene,
    NewChapter,
    NewPart,
    NewFolder,
    Rename,
    Delete,
    MoveUp,
    MoveDown,
    History,
    Save,
    Undo,
    Redo,
    FindInScene,
    FindInBook,
    CheckNames,
    Corkboard,
    OpenCodex,
    Spellcheck,
    Icons,
    SpellingSuggestions,
    Export,
    /// The submission manuscript's look (format, paper, headings…).
    ManuscriptLook,
    /// The paperback's pages (size, font, what stands between scenes).
    PaperbackLook,
    /// What a shop asks about the ebook (cover, description, ISBN…).
    EbookDetails,
    /// The byline, and what the title page says about reaching them.
    AuthorDetails,
    Sessions,
    SaveSession,
    ProjectMap,
    Compile,
    Themes,
    Theme(String),
    MusicToggle,
    MusicPlayer,
    MusicSource,
    PlayPause,
    NextTrack,
    PrevTrack,
    Timer,
    TimerReset,
    NotesList,
    /// Every conflict copy in the book, to settle.
    Conflicts,
    NextTk,
    NextDraft,
    EchoWords,
    StartSprint,
    EndSprint,
    Menu,
    Quit,
    /// The menu's own rows: open the palette, and go into one of its groups
    /// and back out.
    FindAnything,
    Submenu(Sub),
    MenuBack,
    FocusMode,
    /// Pick a scene to show beside the one being written.
    BesidePicker,
    Beside(std::path::PathBuf),
    LineWidth,
    Typewriter,
    /// An older book keeps its writing history in `.git` inside it: move it
    /// to this machine's data folder, where no sync client can damage it.
    MoveHistoryOut,
    /// The help, on the topic for wherever you are — or on this one.
    Help,
    HelpTopic(&'static str),
    About,
    Donate,
    License,
    Open(std::path::PathBuf),
    /// A whole new book, beside the one that's open, and switch to it.
    RenameBook,
    NewBook,
    /// Switch to another book: a recent one, or one in a folder you name.
    OpenBook,
    /// A draft from elsewhere (Word, Markdown, text) as a new book.
    BringInDraft,
    /// Words each week, the pace lately, and when the goal comes.
    Progress,
    /// Read the scene aloud from the cursor, a sentence at a time.
    ReadAloud,
    /// The book's word goal and a day's, with presets.
    Goals,
    /// The scene's or note's details.
    Details,
    /// Which English spellcheck knows: the next one.
    SpellingLanguage,
    /// Italics or bold on the selection, or off again.
    Italic,
    Bold,
    Paste,
    SelectAll,
    /// Take what's selected in the Trash back where it was.
    Restore,
    /// Which voice reads aloud.
    Voices,
    TaughtWords,
    /// Where the book's folder is, and what can be done with it.
    WhereKept,
    /// The whole book as one file.
    SaveCopy,
    OpenBookAt(std::path::PathBuf),
}

/// The menu's groups, each a short list of its own one level down.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sub {
    /// Making, renaming and deleting scenes, chapters and parts.
    Book,
    /// Focus mode, sprints, notes and the rest of what helps mid-scene.
    Writing,
    Settings,
    /// The help, About, the license and Donate.
    Help,
}

impl Action {
    /// Switches a setting on or off (or steps it) rather than going anywhere:
    /// chosen from Settings, the menu stays open to show the new state.
    pub fn is_setting_toggle(&self) -> bool {
        matches!(
            self,
            Action::MusicToggle
                | Action::SpellingLanguage
                | Action::Spellcheck
                | Action::Icons
                | Action::LineWidth
                | Action::Typewriter
        )
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    /// What it's called: "New chapter", "Gravel".
    pub label: String,
    /// Where or what it is, shown dim: "Act One › Chapter Two", "scene".
    pub detail: String,
    /// The shortcut that does the same thing, if there is one.
    pub key: String,
    pub action: Action,
}

impl Entry {
    fn new(label: impl Into<String>, key: &str, action: Action) -> Entry {
        Entry {
            label: label.into(),
            detail: String::new(),
            key: key.into(),
            action,
        }
    }
}

/// Everything available right now, actions first in the order they're most
/// often wanted, then scenes and notes in book order, then themes.
pub fn entries(app: &crate::app::App) -> Vec<Entry> {
    let m = app.mod_label();
    let part = app.project.meta.part_noun();
    let mut v = vec![
        Entry::new("Find in this scene", &format!("{m}F"), Action::FindInScene),
        Entry::new("Find in the whole book", "/", Action::FindInBook),
        Entry::new("New scene", "n", Action::NewScene),
        Entry::new("New chapter", "c", Action::NewChapter),
        Entry::new(format!("New {part}"), "p", Action::NewPart),
        Entry::new("New folder", "N", Action::NewFolder),
        Entry::new("Rename book", "", Action::RenameBook),
        Entry::new("Start a new book", "", Action::NewBook),
        Entry::new("Open another book", "", Action::OpenBook),
        Entry::new(
            "Bring in a draft (Word, Markdown or text)",
            "",
            Action::BringInDraft,
        ),
        Entry::new("Rename", "r", Action::Rename),
        Entry::new("Delete (to the trash)", "d", Action::Delete),
        Entry::new("Move up", "Alt ↑", Action::MoveUp),
        Entry::new("Move down", "Alt ↓", Action::MoveDown),
        Entry::new("Scene history", "H", Action::History),
        Entry::new(
            if app.focus_mode {
                "Leave focus mode"
            } else {
                "Focus mode"
            },
            &format!("{m}D"),
            Action::FocusMode,
        ),
        Entry::new("Open a scene beside this one…", "v", Action::BesidePicker),
        Entry::new(
            match app.line_width {
                0 => "Line width: the whole pane (change)".to_string(),
                w => format!("Line width: {w} columns (change)"),
            },
            "",
            Action::LineWidth,
        ),
        Entry::new(
            if app.typewriter {
                "Turn typewriter scrolling off"
            } else {
                "Turn typewriter scrolling on"
            },
            "",
            Action::Typewriter,
        ),
        Entry::new("Undo", &format!("{m}Z"), Action::Undo),
        Entry::new("Redo", &format!("{m}Y"), Action::Redo),
        Entry::new("Save now", &format!("{m}S"), Action::Save),
        Entry::new("Paste", &format!("{m}V"), Action::Paste),
        Entry::new(
            "Select the whole scene",
            &format!("{m}A"),
            Action::SelectAll,
        ),
        Entry::new("Italic (on or off)", &format!("{m}I"), Action::Italic),
        Entry::new("Bold (on or off)", &format!("{m}B"), Action::Bold),
        Entry::new("Corkboard", "b", Action::Corkboard),
        Entry::new("Notes & TKs", &format!("{m}T"), Action::NotesList),
        Entry::new("Next TK (or note)", "", Action::NextTk),
        Entry::new("Next scene still in draft", "", Action::NextDraft),
        Entry::new("Read aloud from here", "", Action::ReadAloud),
        Entry::new(
            "Scene details (status, POV, synopsis, target, in exports)",
            "i",
            Action::Details,
        ),
        Entry::new(
            "Goals: the book's word goal and each day's",
            "",
            Action::Goals,
        ),
        Entry::new("Reading voice", "", Action::Voices),
        Entry::new(
            "Progress: words each week, and when you'll reach your goal",
            "",
            Action::Progress,
        ),
        Entry::new(
            if app.echo_on {
                "Turn echo words off"
            } else {
                "Turn echo words on: spot a word used twice, close together"
            },
            "",
            Action::EchoWords,
        ),
        if app.sprint.is_some() {
            Entry::new("Stop the sprint", "", Action::EndSprint)
        } else {
            Entry::new("Start a sprint…", "", Action::StartSprint)
        },
        Entry::new(
            "Open the note for the name under the cursor",
            &format!("{m}O"),
            Action::OpenCodex,
        ),
        Entry::new(
            "Check names for near-miss spellings",
            "",
            Action::CheckNames,
        ),
        Entry::new(
            if app.spell_on {
                "Turn spellcheck off"
            } else {
                "Turn spellcheck on"
            },
            "",
            Action::Spellcheck,
        ),
        Entry::new(
            if app.icons_on {
                "Turn tree icons off"
            } else {
                "Turn tree icons on"
            },
            "",
            Action::Icons,
        ),
        Entry::new(
            format!("Spelling: {} (change)", app.spell_lang.name()),
            "",
            Action::SpellingLanguage,
        ),
        Entry::new(
            "Where this book is kept (its folder, copies, moving it)",
            "",
            Action::WhereKept,
        ),
        Entry::new(
            "Save a copy of this book (one file to keep or send)",
            "",
            Action::SaveCopy,
        ),
        Entry::new(
            "Words spellcheck was taught (take one back)",
            "",
            Action::TaughtWords,
        ),
        Entry::new(
            "Spelling suggestions for this word",
            "F8",
            Action::SpellingSuggestions,
        ),
        Entry::new("Export for readers (Word, PDF, EPUB)", "", Action::Export),
        Entry::new(
            "Manuscript look (format, paper, headings)",
            "",
            Action::ManuscriptLook,
        ),
        Entry::new(
            "Paperback look (page size, font, text size)",
            "",
            Action::PaperbackLook,
        ),
        Entry::new(
            "Ebook details (cover, description, ISBN)",
            "",
            Action::EbookDetails,
        ),
        Entry::new(
            "Author details (your name and how to reach you)",
            "",
            Action::AuthorDetails,
        ),
        Entry::new("Writing sessions", "", Action::Sessions),
        Entry::new("Save this session now", "", Action::SaveSession),
        Entry::new("Update project map", "", Action::ProjectMap),
        Entry::new("Compile manuscript (Markdown)", "", Action::Compile),
        Entry::new("Themes", "F9", Action::Themes),
        Entry::new(
            if app.music.enabled {
                "Turn music off"
            } else {
                "Turn music on"
            },
            "",
            Action::MusicToggle,
        ),
    ];
    if app.selection_in_trash() {
        v.insert(
            0,
            Entry::new("Restore from the Trash", "u", Action::Restore),
        );
    }
    if app.history_in_book {
        v.push(Entry::new(
            "Move writing history out of the synced folder",
            "",
            Action::MoveHistoryOut,
        ));
    }
    // Only while there's something to settle.
    let conflicts = app.conflicts().len();
    if conflicts > 0 {
        v.insert(
            0,
            Entry::new(
                format!(
                    "Settle conflicts ({conflicts} cop{})",
                    if conflicts == 1 { "y" } else { "ies" }
                ),
                "",
                Action::Conflicts,
            ),
        );
    }
    // The other books, by name, so switching is a few letters away.
    for root in app.other_books() {
        let mut e = Entry::new(
            format!("Open the book {}", crate::books::title(&root)),
            "",
            Action::OpenBookAt(root.clone()),
        );
        e.detail = crate::books::pretty(&root);
        v.push(e);
    }
    if app.music.enabled {
        v.extend([
            Entry::new("Music player", "F7", Action::MusicPlayer),
            Entry::new("Music source", "", Action::MusicSource),
            Entry::new("Play / pause", "F5", Action::PlayPause),
            Entry::new("Next track", "F6", Action::NextTrack),
            Entry::new("Previous track", "F4", Action::PrevTrack),
        ]);
    }
    v.extend([
        Entry::new("Start or pause the timer", "F2", Action::Timer),
        Entry::new("Reset the timer", "F3", Action::TimerReset),
        Entry::new("Menu", "Esc", Action::Menu),
        Entry::new("Help", "F1", Action::Help),
        Entry::new("About Grimoire", "", Action::About),
        Entry::new("Donate (Ko-fi)", "", Action::Donate),
        Entry::new("License", "", Action::License),
        Entry::new("Quit", &format!("{m}Q"), Action::Quit),
    ]);
    // Every help topic, so "help sync" goes straight to it.
    for t in crate::help::TOPICS {
        v.push(Entry {
            label: format!("Help: {}", t.name),
            detail: "help".into(),
            key: String::new(),
            action: Action::HelpTopic(t.id),
        });
    }

    // Scenes and notes, by name, with where they live.
    let p = &app.project;
    for (i, n) in p.nodes.iter().enumerate() {
        if n.kind != Kind::Scene || p.in_trash(i) {
            continue;
        }
        let mut trail = Vec::new();
        let mut up = app.parents[i];
        while let Some(pi) = up {
            if p.nodes[pi].kind == Kind::Container {
                trail.push(p.nodes[pi].title.clone());
            }
            up = app.parents[pi];
        }
        trail.reverse();
        let what = match n.area {
            grimoire_core::project::Area::Manuscript => "scene",
            grimoire_core::project::Area::FrontMatter
            | grimoire_core::project::Area::BackMatter
            | grimoire_core::project::Area::Format => "document",
            grimoire_core::project::Area::Templates => "sheet",
            _ => "note",
        };
        let detail = if trail.is_empty() {
            what.to_string()
        } else {
            format!("{what} · {}", trail.join(" › "))
        };
        v.push(Entry {
            label: n.title.clone(),
            detail,
            key: String::new(),
            action: Action::Open(n.path.clone()),
        });
    }

    for t in crate::theme::presets() {
        v.push(Entry {
            label: t.name.clone(),
            detail: "theme".into(),
            key: String::new(),
            action: Action::Theme(t.name),
        });
    }
    v
}

/// How well `query` matches `text`, or None if it doesn't. Each word of the
/// query must appear in order as a run of letters; matching at the start of a
/// word, matching consecutive letters and matching early all score higher.
pub fn score(query: &str, text: &str) -> Option<i32> {
    let text: Vec<char> = text.to_lowercase().chars().collect();
    let mut pos = 0usize;
    let mut total = 0i32;
    for word in query.to_lowercase().split_whitespace() {
        let word: Vec<char> = word.chars().collect();
        let mut best: Option<(i32, usize)> = None;
        // Try every place this word could start, keep the best.
        for start in pos..text.len() {
            if text[start] != word[0] {
                continue;
            }
            let mut ti = start;
            let mut s = 0i32;
            let mut last = None;
            let mut ok = true;
            for &wc in &word {
                while ti < text.len() && text[ti] != wc {
                    ti += 1;
                }
                if ti >= text.len() {
                    ok = false;
                    break;
                }
                let at_word_start = ti == 0 || !text[ti - 1].is_alphanumeric();
                s += if at_word_start { 12 } else { 1 };
                if last.is_some_and(|l: usize| l + 1 == ti) {
                    s += 8;
                }
                last = Some(ti);
                ti += 1;
            }
            if !ok {
                break;
            }
            s -= (start as i32) / 4;
            if best.is_none_or(|(b, _)| s > b) {
                best = Some((s, ti));
            }
        }
        let (s, end) = best?;
        total += s;
        pos = end;
    }
    Some(total)
}

/// The entries matching `query`, best first. An empty query keeps the
/// natural order.
pub fn filter(all: &[Entry], query: &str) -> Vec<Entry> {
    if query.trim().is_empty() {
        return all
            .iter()
            .filter(|e| {
                !matches!(
                    e.action,
                    Action::Open(_) | Action::Theme(_) | Action::HelpTopic(_)
                )
            })
            .cloned()
            .collect();
    }
    let mut scored: Vec<(i32, usize, &Entry)> = all
        .iter()
        .enumerate()
        .filter_map(|(i, e)| {
            // The name matters most; where it lives can still find it, read
            // either way round ("gravel chapter two", "chapter two gravel").
            let name = score(query, &e.label);
            let after = score(query, &format!("{} {}", e.label, e.detail)).map(|s| s - 20);
            let before = score(query, &format!("{} {}", e.detail, e.label)).map(|s| s - 20);
            // A help topic gives way to what it explains: "sprint" starts
            // one, "help sprint" reads about it.
            let help = if matches!(e.action, Action::HelpTopic(_)) {
                30
            } else {
                0
            };
            name.max(after).max(before).map(|s| (s - help, i, e))
        })
        .collect();
    scored.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    scored.into_iter().map(|(_, _, e)| e.clone()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn e(label: &str, action: Action) -> Entry {
        Entry::new(label, "", action)
    }

    #[test]
    fn a_few_letters_of_each_word_find_it() {
        assert!(score("new ch", "New chapter").is_some());
        assert!(score("nch", "New chapter").is_some());
        assert!(
            score("chapter new", "New chapter").is_none(),
            "words keep their order"
        );
        assert!(score("xyz", "New chapter").is_none());
    }

    #[test]
    fn word_starts_beat_letters_buried_in_the_middle() {
        let all = vec![
            e("Turn music on", Action::MusicToggle),
            e("New chapter", Action::NewChapter),
            e("Scene history", Action::History),
        ];
        let got = filter(&all, "new ch");
        assert_eq!(got[0].action, Action::NewChapter);
        let got = filter(&all, "hist");
        assert_eq!(got[0].action, Action::History);
    }

    #[test]
    fn a_scene_is_found_by_where_it_lives_too() {
        let mut gravel = e("Gravel", Action::Open("a.md".into()));
        gravel.detail = "scene · Act One › Chapter Two".into();
        let all = vec![e("Move up", Action::MoveUp), gravel];
        let got = filter(&all, "chapter two gravel");
        assert!(matches!(got[0].action, Action::Open(_)));
        assert_eq!(filter(&all, "gravel").len(), 1);
    }

    #[test]
    fn an_empty_query_lists_actions_not_every_scene() {
        let all = vec![
            e("Save now", Action::Save),
            e("Gravel", Action::Open("a.md".into())),
            e("Nord", Action::Theme("Nord".into())),
        ];
        let got = filter(&all, "  ");
        assert_eq!(got.len(), 1);
        assert_eq!(got[0].action, Action::Save);
    }
}
