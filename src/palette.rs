//! The command palette: one box that finds any action, scene, note or theme
//! by typing a few letters of its name, and shows the key that does the same
//! thing, so using it teaches the shortcuts. What's in the menu is found here
//! under the very same name.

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
    /// The menu's own rows: open the palette, and go into one of its groups.
    FindAnything,
    Submenu(Sub),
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
    /// A whole novel that isn't theirs, to look around in.
    Example,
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

/// The menu's groups, each a short list of its own, in the order a book goes:
/// written, revised, put in order, finished, sent out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sub {
    Write,
    Revise,
    Outline,
    Progress,
    Export,
    Books,
    Settings,
    Help,
}

impl Sub {
    pub const ALL: [Sub; 8] = [
        Sub::Write,
        Sub::Revise,
        Sub::Outline,
        Sub::Progress,
        Sub::Export,
        Sub::Books,
        Sub::Settings,
        Sub::Help,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Sub::Write => "Write",
            Sub::Revise => "Revise",
            Sub::Outline => "Outline",
            Sub::Progress => "Goals & progress",
            Sub::Export => "Export",
            Sub::Books => "Books",
            Sub::Settings => "Settings",
            Sub::Help => "Help",
        }
    }
}

/// A row of the menu.
#[derive(Debug, Clone, PartialEq)]
pub struct Item {
    pub name: String,
    /// How it stands now: "on", "72 columns".
    pub is: String,
    /// The key that does the same. A lone letter is the outline's: on the
    /// page it's only a letter.
    pub key: String,
    pub action: Action,
}

impl Item {
    pub fn new(name: impl Into<String>, action: Action) -> Item {
        Item {
            name: name.into(),
            is: String::new(),
            key: String::new(),
            action,
        }
    }

    pub fn key(self, key: impl Into<String>) -> Item {
        Item {
            key: key.into(),
            ..self
        }
    }

    pub fn is(self, is: impl Into<String>) -> Item {
        Item {
            is: is.into(),
            ..self
        }
    }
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
    /// Other words that find it: what other programs call it, and what this
    /// one used to.
    pub also: &'static str,
    pub action: Action,
}

impl Entry {
    fn new(label: impl Into<String>, key: &str, action: Action) -> Entry {
        Entry {
            label: label.into(),
            detail: String::new(),
            key: key.into(),
            also: other_words(&action),
            action,
        }
    }

    fn detail(self, detail: impl Into<String>) -> Entry {
        Entry {
            detail: detail.into(),
            ..self
        }
    }
}

/// What else a writer might call it.
fn other_words(action: &Action) -> &'static str {
    match action {
        Action::FocusMode => "distraction free zen full screen fullscreen hide",
        Action::StartSprint | Action::EndSprint => "word sprints race timed",
        Action::Timer => "pomodoro clock break start pause",
        Action::TimerReset => "pomodoro clock restart",
        Action::ReadAloud => "text to speech tts listen hear out loud narrate",
        Action::BesidePicker => "split two scenes side by side reference compare",
        Action::OpenCodex => "codex notebook character place note under cursor open",
        Action::Italic => "italics emphasis slanted",
        Action::Bold => "strong heavy",
        Action::MusicPlayer => "songs playlists queue radio",
        Action::FindInScene => "search scene",
        Action::FindInBook => "find everywhere all scenes replace project",
        Action::NotesList => "tks todo comments annotations reminders placeholders",
        Action::NextTk => "tk todo placeholder jump",
        Action::NextDraft => "unfinished unrevised jump",
        Action::EchoWords => "echo echoes repetition overused twice",
        Action::CheckNames => "near miss spellings consistency characters typos drifted",
        Action::History => "versions snapshots older drafts recover go back",
        Action::Details => "status pov point of view synopsis target properties metadata exports",
        Action::NewScene | Action::NewChapter | Action::NewFolder => "add create insert",
        Action::NewPart => "add create insert act part book section",
        Action::Rename => "title change name",
        Action::Delete => "remove trash bin throw away",
        Action::Restore => "undelete recover bring back put",
        Action::MoveUp => "reorder rearrange earlier",
        Action::MoveDown => "reorder rearrange later",
        Action::Corkboard => "index cards board storyboard plan plot",
        Action::Goals => "word target deadline daily finish date aim",
        Action::Progress => "statistics stats word count pace chart graph",
        Action::Sessions => "diary git log sittings versions",
        Action::SaveSession => "git commit snapshot",
        Action::Export => {
            "word docx pdf epub ebook kindle print paperback publish submit manuscript compile share"
        }
        Action::ManuscriptLook => {
            "format font paper headings spacing standard shunn compile layout"
        }
        Action::PaperbackLook => "print page trim size font margins layout interior",
        Action::EbookDetails => "epub kindle cover description isbn blurb metadata publisher",
        Action::AuthorDetails => "byline pen address agent contact email name",
        Action::Compile => "compile to text plain md",
        Action::ProjectMap => "project map summary contents update",
        Action::NewBook => "novel story project create begin",
        Action::OpenBook => "switch recent library project folder",
        Action::BringInDraft => "import word docx markdown text manuscript open file",
        Action::RenameBook => "title",
        Action::WhereKept => "folder location path files disk sync move find",
        Action::SaveCopy => "backup zip archive duplicate save as send",
        Action::MoveHistoryOut => "git sync",
        Action::Themes => "colours colors dark light mode appearance skin",
        Action::MusicToggle => "songs sound player play",
        Action::MusicSource => "spotify youtube jellyfin plex setup",
        Action::Spellcheck => "spellcheck spelling typos underline misspelled",
        Action::SpellingLanguage => "language english dictionary british american",
        Action::TaughtWords => "dictionary ignored learned added personal custom",
        Action::SpellingSuggestions => "fix correct typo word",
        Action::LineWidth => "column margins page text wide narrow",
        Action::Icons => "tree symbols glyphs",
        Action::Typewriter => "typewriter scrolling centre center",
        Action::Voices => "speech tts piper speaker",
        Action::Help => "manual guide how to about",
        Action::HelpTopic("keys") => "keyboard shortcuts hotkeys bindings cheat sheet",
        Action::About => "help version credits catfinity",
        Action::License => "licence copyright terms",
        Action::Example => "sample demo tutorial tour learn try alice wonderland",
        Action::Donate => "kofi ko-fi tip support chip in",
        Action::Quit => "exit close leave",
        Action::Conflicts => "sync copies merge",
        _ => "",
    }
}

/// Everything available right now, actions first in the order they're most
/// often wanted, then scenes and notes in book order, then themes.
pub fn entries(app: &crate::app::App) -> Vec<Entry> {
    let m = app.mod_label();
    let mut v = Vec::new();
    // What can't wait, and what the outline's pick asks for, come first.
    let conflicts = app.conflicts().len();
    if conflicts > 0 {
        let n = crate::text::count(conflicts, "scene");
        let e = Entry::new("Settle conflicts…", "", Action::Conflicts);
        v.push(e.detail(format!("{n} to settle")));
    }
    let restore = app.selection_in_trash();
    for sub in Sub::ALL {
        for item in app.group(sub) {
            let now = match item.action {
                Action::Restore => restore,
                Action::MusicPlayer => app.music.enabled,
                Action::MoveHistoryOut => app.history_in_book,
                _ => true,
            };
            if !now {
                continue;
            }
            let detail = if item.is.is_empty() {
                sub.name().to_string()
            } else {
                format!("{} · {}", sub.name(), item.is)
            };
            let first = item.action == Action::Restore;
            let e = Entry::new(item.name, &item.key, item.action).detail(detail);
            if first {
                v.insert(usize::from(conflicts > 0), e);
            } else {
                v.push(e);
            }
        }
    }
    v.extend([
        Entry::new("Undo", &format!("{m}Z"), Action::Undo),
        Entry::new("Redo", &format!("{m}Y"), Action::Redo),
        Entry::new("Save now", &format!("{m}S"), Action::Save),
        Entry::new("Paste", &format!("{m}V"), Action::Paste),
        Entry::new(
            "Select the whole scene",
            &format!("{m}A"),
            Action::SelectAll,
        ),
        Entry::new(
            "Spelling suggestions for this word",
            "F8",
            Action::SpellingSuggestions,
        ),
    ]);
    // The other books, by name, so switching is a few letters away.
    for root in app.other_books() {
        let title = crate::books::title(&root);
        let place = crate::books::pretty(&root);
        let open = Action::OpenBookAt(root);
        v.push(Entry::new(format!("Open the book {title}"), "", open).detail(place));
    }
    if app.music.enabled {
        v.extend([
            Entry::new("Play / pause", "F5", Action::PlayPause),
            Entry::new("Next track", "F6", Action::NextTrack),
            Entry::new("Previous track", "F4", Action::PrevTrack),
        ]);
    }
    v.extend([
        Entry::new("Menu", "Esc", Action::Menu),
        Entry::new("Quit Grimoire", &format!("{m}Q"), Action::Quit),
    ]);
    // Every help topic, so "help sync" goes straight to it.
    for t in crate::help::TOPICS {
        let topic = Action::HelpTopic(t.id);
        v.push(Entry::new(format!("Help: {}", t.name), "", topic).detail("help"));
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
        let what = grimoire_core::create::item_noun(n.area);
        let detail = if trail.is_empty() {
            what.to_string()
        } else {
            format!("{what} · {}", trail.join(" › "))
        };
        v.push(Entry::new(n.title.clone(), "", Action::Open(n.path.clone())).detail(detail));
    }

    for t in crate::theme::presets() {
        v.push(Entry::new(t.name.clone(), "", Action::Theme(t.name)).detail("theme"));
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

/// How well `query` matches the other words for something: each of its words
/// has to be the start of one of them. No letters picked out here and there:
/// so many words hold any few letters somewhere. A sign or a small word
/// ("Notes & TKs", "find in this scene") asks for nothing by itself.
fn score_words(query: &str, words: &str) -> Option<i32> {
    const SMALL: [&str; 11] = [
        "a", "an", "and", "for", "in", "my", "of", "on", "the", "this", "to",
    ];
    let between = |c: char| !c.is_alphanumeric();
    let query = query.to_lowercase();
    let mut asked: Vec<&str> = query.split(between).filter(|w| !w.is_empty()).collect();
    if asked.iter().any(|w| !SMALL.contains(w)) {
        asked.retain(|w| !SMALL.contains(w));
    }
    let mut total = 0;
    for word in &asked {
        words.split(between).find(|w| w.starts_with(word))?;
        total += 12 + 9 * (word.chars().count() as i32 - 1);
    }
    (!asked.is_empty()).then_some(total)
}

/// Whether `query` is the very key that does it: "n" asks for a new scene,
/// "f9" for the themes.
fn is_key(query: &str, key: &str) -> bool {
    let query = query.trim();
    match key.chars().count() {
        0 => false,
        1 => query == key,
        _ => query.eq_ignore_ascii_case(key),
    }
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
    let asked = query.trim().to_lowercase();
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
            // The words other programs use give way to the names used here.
            let also = score_words(query, &format!("{} {}", e.label.to_lowercase(), e.also))
                .map(|s| s - 15);
            let key = is_key(query, &e.key).then_some(1000);
            // Its whole name: "music" is the row Music before the player.
            let whole = if e.label.trim_end_matches('…').to_lowercase() == asked {
                20
            } else {
                0
            };
            let found = name.max(after).max(before).max(also).max(key);
            found.map(|s| (s + whole - help, i, e))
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
