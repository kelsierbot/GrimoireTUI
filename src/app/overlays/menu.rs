//! The Esc menu: the way to everything for somebody who knows no keys. The
//! groups stand at the left, what's in the one that's picked at the right, and
//! along the bottom one sentence says what the highlighted row does. Typing a
//! word looks for it. Ctrl-K takes its names from the same table, so a thing
//! is called the same wherever it's found.

use super::*;
use crate::app::click::Hit;
use crate::palette::{Item, Sub};
use crate::text::width;
use std::time::{Duration, Instant};

/// A letter that moves in the menu and may have been the first of a word.
#[derive(Debug, Clone, Copy)]
pub struct Led {
    letter: char,
    /// Pressed twice, it was a move.
    alone: bool,
    at: Instant,
}

impl App {
    /// The left column: the search, the groups, and the way out.
    pub fn menu(&self) -> Vec<Item> {
        let m = self.mod_label();
        let mut rows = vec![Item::new("Find anything…", Action::FindAnything).key(format!("{m}K"))];
        // Only while there's something to settle: it can't wait.
        let conflicts = self.conflicts().len();
        if conflicts > 0 {
            let settle = Item::new("Settle conflicts…", Action::Conflicts);
            rows.push(settle.is(conflicts.to_string()));
        }
        rows.extend(Sub::ALL.map(|sub| Item::new(sub.name(), Action::Submenu(sub))));
        rows.push(Item::new("Quit Grimoire", Action::Quit).key(format!("{m}Q")));
        rows
    }

    /// What a group offers right now.
    pub fn submenu(&self, sub: Sub) -> Vec<Item> {
        let mut rows = self.group(sub);
        rows.retain(|item| self.offered(&item.action));
        rows
    }

    /// Everything a group can hold, in the book's own words: it offers a new
    /// act if that is what this book calls its parts.
    pub fn group(&self, sub: Sub) -> Vec<Item> {
        let m = self.mod_label();
        let row = |name: &str, action: Action| Item::new(name, action);
        let on = |on: bool| if on { "on" } else { "off" };
        match sub {
            Sub::Write => vec![
                row(
                    if self.focus_mode {
                        "Leave focus mode"
                    } else {
                        "Focus mode"
                    },
                    Action::FocusMode,
                )
                .key(format!("{m}D")),
                if self.sprint.is_some() {
                    row("Stop the sprint", Action::EndSprint)
                } else {
                    row("Start a sprint…", Action::StartSprint)
                },
                row(
                    if self.pomo.running() {
                        "Pause the timer"
                    } else {
                        "Start the timer"
                    },
                    Action::Timer,
                )
                .key("F2"),
                row("Reset the timer", Action::TimerReset).key("F3"),
                row("Read aloud", Action::ReadAloud),
                row("Open a scene beside…", Action::BesidePicker).key("v"),
                row("Look up the name here", Action::OpenCodex).key(format!("{m}O")),
                row("Italic", Action::Italic).key(format!("{m}I")),
                row("Bold", Action::Bold).key(format!("{m}B")),
                row("Music player…", Action::MusicPlayer).key("F7"),
            ],
            Sub::Revise => vec![
                row("Find & replace…", Action::FindInScene).key(format!("{m}F")),
                row("Search the whole book…", Action::FindInBook).key("/"),
                row("Notes to yourself…", Action::NotesList).key(format!("{m}T")),
                row("Next note to yourself", Action::NextTk),
                row("Next scene still in draft", Action::NextDraft),
                row("Show repeated words", Action::EchoWords).is(on(self.echo_on)),
                row("Check names…", Action::CheckNames),
                row("Scene history…", Action::History).key("H"),
            ],
            Sub::Outline => {
                let part = self.project.meta.part_noun();
                // In the notebook, a new scene is a character or a note.
                let pick = self.visible.get(self.sel).copied();
                let scene = create::plan(&self.project, &self.parents, pick, New::Scene)
                    .map_or("scene".to_string(), |plan| plan.noun);
                vec![
                    row("Restore from the Trash", Action::Restore).key("u"),
                    row(&format!("New {scene}…"), Action::NewScene).key("n"),
                    row("New chapter…", Action::NewChapter).key("c"),
                    row(&format!("New {}…", part.to_lowercase()), Action::NewPart).key("p"),
                    row("New folder…", Action::NewFolder).key("N"),
                    row("Rename…", Action::Rename).key("r"),
                    row("Scene details…", Action::Details).key("i"),
                    row("Move up", Action::MoveUp).key("K"),
                    row("Move down", Action::MoveDown).key("J"),
                    row("Delete…", Action::Delete).key("d"),
                    row("Corkboard…", Action::Corkboard).key("b"),
                ]
            }
            Sub::Progress => vec![
                row("Goals…", Action::Goals),
                row("Progress…", Action::Progress),
                row("Writing sessions…", Action::Sessions),
                row("Save this session now", Action::SaveSession),
            ],
            Sub::Export => vec![
                row("Export for readers…", Action::Export),
                row("Manuscript look…", Action::ManuscriptLook),
                row("Paperback look…", Action::PaperbackLook),
                row("Ebook details…", Action::EbookDetails),
                row("Author details…", Action::AuthorDetails),
                row("One Markdown file", Action::Compile),
                row("One-page map of the book", Action::ProjectMap),
            ],
            Sub::Books => vec![
                row("Start a new book…", Action::NewBook),
                row("Open another book…", Action::OpenBook),
                row("Bring in a draft…", Action::BringInDraft),
                row("Rename this book…", Action::RenameBook),
                row("Where this book is kept…", Action::WhereKept),
                row("Save a copy", Action::SaveCopy),
                row("Move writing history out…", Action::MoveHistoryOut),
            ],
            Sub::Settings => vec![
                row("Themes…", Action::Themes)
                    .is(self.theme.name.clone())
                    .key("F9"),
                row("Music", Action::MusicToggle).is(on(self.music.enabled)),
                row("Music source…", Action::MusicSource).is(self.music.source.label()),
                row("Check spelling", Action::Spellcheck).is(on(self.spell_on)),
                row("Spelling", Action::SpellingLanguage).is(self.spell_lang.name()),
                row("Words spellcheck was taught…", Action::TaughtWords),
                row("Line width", Action::LineWidth).is(match self.line_width {
                    0 => "the whole pane".to_string(),
                    w => format!("{w} columns"),
                }),
                row("Outline icons", Action::Icons).is(on(self.icons_on)),
                row("Keep the line in the middle", Action::Typewriter).is(on(self.typewriter)),
                row("Reading voice…", Action::Voices),
            ],
            Sub::Help => vec![
                row("Help…", Action::Help).key("F1"),
                row("Every key…", Action::HelpTopic("keys")),
                row("About Grimoire…", Action::About),
                row("License…", Action::License),
                row("Donate…", Action::Donate),
            ],
        }
    }

    /// Rows that couldn't do anything right now aren't offered: nothing to
    /// play with the music off, nothing to read aloud with no scene open.
    fn offered(&self, action: &Action) -> bool {
        let writing = self.open.is_some();
        match action {
            Action::MusicPlayer => self.music.enabled,
            Action::FocusMode => writing || self.focus_mode,
            Action::BesidePicker
            | Action::ReadAloud
            | Action::FindInScene
            | Action::Italic
            | Action::Bold
            | Action::OpenCodex
            | Action::NextTk => writing,
            Action::EchoWords => writing || self.echo_on,
            Action::TimerReset => self.pomo.running() || self.pomo.elapsed() > Duration::ZERO,
            // Details are a scene's or a note's: the one being written, or
            // the one highlighted in the outline (where `i` opens them).
            Action::Details => {
                writing
                    || self
                        .visible
                        .get(self.sel)
                        .is_some_and(|&i| self.project.nodes[i].kind == Kind::Scene)
            }
            // What's in the Trash comes back. It doesn't move about in there,
            // and nothing new starts there.
            Action::Restore => self.selection_in_trash(),
            Action::MoveUp
            | Action::MoveDown
            | Action::NewScene
            | Action::NewChapter
            | Action::NewPart => !self.selection_in_trash(),
            // In the manuscript a folder is a chapter or a part, and those
            // have rows of their own.
            Action::NewFolder => {
                !self.selection_in_trash()
                    && self
                        .visible
                        .get(self.sel)
                        .is_some_and(|&i| self.project.nodes[i].area != Area::Manuscript)
            }
            Action::History => writing || !self.visible.is_empty(),
            // Only while a synced book still keeps its history inside it.
            Action::MoveHistoryOut => self.history_in_book && self.cloud.is_some(),
            _ => true,
        }
    }

    /// Esc on the desk: the menu, with writing in front.
    pub fn open_menu(&mut self) {
        self.menu_led = None;
        self.overlay = Overlay::Menu {
            sel: self.door_to(Sub::Write),
        };
    }

    /// The row of the left column that is this group.
    fn door_to(&self, sub: Sub) -> usize {
        self.menu()
            .iter()
            .position(|row| row.action == Action::Submenu(sub))
            .unwrap_or(0)
    }

    /// Where the menu is: the row of the left column, the group that shows at
    /// the right, and the row picked in there, once you've gone in.
    fn menu_at(&self) -> Option<(usize, Option<Sub>, Option<usize>)> {
        match &self.overlay {
            Overlay::Menu { sel } => {
                let doors = self.menu();
                let sel = (*sel).min(doors.len() - 1);
                let sub = match doors[sel].action {
                    Action::Submenu(sub) => Some(sub),
                    _ => None,
                };
                Some((sel, sub, None))
            }
            Overlay::Sub { sub, sel } => {
                let last = self.submenu(*sub).len().saturating_sub(1);
                Some((self.door_to(*sub), Some(*sub), Some((*sel).min(last))))
            }
            _ => None,
        }
    }

    /// The highlighted row's action, while the menu is up.
    pub fn menu_highlight(&self) -> Option<Action> {
        let (door, sub, row) = self.menu_at()?;
        let item = match (sub, row) {
            (Some(sub), Some(row)) => self.submenu(sub).into_iter().nth(row),
            _ => self.menu().into_iter().nth(door),
        };
        item.map(|i| i.action)
    }

    pub(super) fn on_menu_key(&mut self, key: Key) {
        let Some((door, sub, row)) = self.menu_at() else {
            return;
        };
        if self.look_for(key) {
            return;
        }
        // The list can shrink while the menu is up (a conflict settles
        // itself): the row is counted again each time.
        let len = match (sub, row) {
            (Some(sub), Some(_)) => self.submenu(sub).len(),
            _ => self.menu().len(),
        };
        let mut sel = row.unwrap_or(door);
        let moved = list_nav(key, &mut sel, len, RING);
        if let Some(at) = self.overlay.row_mut() {
            *at = sel;
        }
        if moved {
            return;
        }
        let run = matches!(key, Key::Enter | Key::Char(' '));
        let on = matches!(key, Key::Right | Key::Char('l'));
        match (sub, row) {
            // In a group: do it, or go back to the groups.
            (Some(sub), Some(_)) => match key {
                Key::Esc | Key::Left | Key::Char('h') | Key::Tab | Key::BackTab => {
                    self.overlay = Overlay::Menu { sel: door };
                }
                // An arrow only ever goes in or out: it never does anything.
                _ if run => self.run_row(sub, sel),
                _ => {}
            },
            (Some(sub), None) if run || on || key == Key::Tab => {
                self.overlay = Overlay::Sub { sub, sel: 0 };
            }
            // The search, the conflicts and the way out: only Enter, so an
            // arrow to the right never quits.
            (None, _) if run => {
                if let Some(item) = self.menu().into_iter().nth(sel) {
                    self.run_action(item.action);
                }
            }
            _ if key == Key::Esc => self.overlay = Overlay::None,
            _ => {}
        }
    }

    fn run_row(&mut self, sub: Sub, sel: usize) {
        let Some(item) = self.submenu(sub).into_iter().nth(sel) else {
            return;
        };
        // A setting that's switched stays in its group, so the change shows
        // on its row.
        let stay = item.action.is_setting_toggle();
        self.run_action(item.action);
        if stay && self.overlay == Overlay::None {
            self.overlay = Overlay::Sub { sub, sel };
        }
    }

    /// Typing in the menu looks for what's typed. h, j, k and l move, as they
    /// do in every list; one of them right before another letter was the
    /// start of a word.
    fn look_for(&mut self, key: Key) -> bool {
        const PAUSE: Duration = Duration::from_secs(1);
        let led = self.menu_led.take().filter(|l| l.at.elapsed() < PAUSE);
        let Key::Char(c) = key else {
            return false;
        };
        if matches!(c, 'h' | 'j' | 'k' | 'l') {
            self.menu_led = Some(Led {
                letter: c,
                alone: led.is_none(),
                at: Instant::now(),
            });
            return false;
        }
        if c != '/' && !c.is_alphanumeric() {
            return false;
        }
        self.open_palette();
        if let Overlay::Palette { query, .. } = &mut self.overlay
            && c != '/'
        {
            query.extend(led.filter(|l| l.alone).map(|l| l.letter));
            query.push(c);
        }
        true
    }

    /// A click on a row of the left column: a group shows what it holds, the
    /// others do what they say.
    pub(in crate::app) fn click_door(&mut self, i: usize) {
        self.overlay = Overlay::Menu { sel: i };
        if let Some((_, None, _)) = self.menu_at() {
            self.on_menu_key(Key::Enter);
        }
    }

    /// A click on a row at the right does it.
    pub(in crate::app) fn click_inside(&mut self, i: usize) {
        if let Some((_, Some(sub), _)) = self.menu_at() {
            self.overlay = Overlay::Sub { sub, sel: i };
            self.run_row(sub, i);
        }
    }
}

/// What a menu row does, in a sentence for somebody who has never seen the
/// thing it's about, and the help topic with the rest.
pub fn about_row(action: &Action, part: &str) -> (String, &'static str) {
    let (says, topic): (&str, &str) = match action {
        Action::FindAnything => (
            "Type a few letters of a scene, a note, a setting, or anything Grimoire can do.",
            "getting-started",
        ),
        Action::Conflicts => (
            "A sync left two copies of a scene that disagree. Pick which words to keep.",
            "sync",
        ),
        Action::Submenu(sub) => match sub {
            Sub::Write => (
                "What helps while the words are coming: a quiet page, a sprint, a timer, a voice that reads back.",
                "writing",
            ),
            Sub::Revise => (
                "Find and change words, your notes to yourself, and every older version of a scene.",
                "revision",
            ),
            Sub::Outline => (
                "Make, name, move and delete scenes and chapters. The letters at the right work in the outline too.",
                "outline",
            ),
            Sub::Progress => (
                "Your goals, your words each week, and every time you sat down to write.",
                "sprints",
            ),
            Sub::Export => (
                "Turn the book into a Word file, a PDF, an ebook or a paperback.",
                "compile",
            ),
            Sub::Books => (
                "Start a new book, open another one, bring in a draft, or keep a copy of this one.",
                "books",
            ),
            Sub::Settings => (
                "Colours, music, spelling, and how the page looks.",
                "settings",
            ),
            Sub::Help => (
                "How everything works, in plain words, and who made it.",
                "getting-started",
            ),
        },
        Action::Quit => (
            "Everything is saved first. Next time, the book opens right where you left it.",
            "getting-started",
        ),

        Action::FocusMode => (
            "Hides everything but the page. The same key brings it all back, and Esc still opens this menu.",
            "focus",
        ),
        Action::StartSprint => (
            "So many words in so many minutes. The bottom row keeps count.",
            "sprints",
        ),
        Action::EndSprint => ("Ends the sprint now.", "sprints"),
        Action::Timer => (
            "Twenty-five minutes of writing, then five of rest: the Pomodoro. Again pauses it.",
            "pomodoro",
        ),
        Action::TimerReset => ("Sets the timer back to the start.", "pomodoro"),
        Action::ReadAloud => (
            "Reads the scene out loud from where you are. The ear catches what the eye skips.",
            "revision",
        ),
        Action::BesidePicker => (
            "Shows another scene next to this one, to read from while you write.",
            "beside",
        ),
        Action::OpenCodex => (
            "With the cursor on a name from your notebook, opens that character or place beside the page.",
            "notebook",
        ),
        Action::Italic => (
            "The selected words, or the word at the cursor. Again takes it off. In the file it's *one star* on each side.",
            "writing",
        ),
        Action::Bold => (
            "The selected words, or the word at the cursor. Again takes it off. In the file it's **two stars** on each side.",
            "writing",
        ),
        Action::MusicPlayer => (
            "What's playing and what comes next, your playlists, and a search.",
            "music",
        ),

        Action::FindInScene => (
            "Look for words in this scene, and replace them if you like. Press its key twice for the whole book.",
            "find",
        ),
        Action::FindInBook => (
            "Look for words in every scene and note, and replace them everywhere if you like.",
            "find",
        ),
        Action::NotesList => (
            "All you marked to come back to: %% notes %% in the text, and TK, the mark for “still to come”.",
            "notes",
        ),
        Action::NextTk => (
            "Jumps to the next note you left yourself, or the next TK. After the last one it starts at the top.",
            "notes",
        ),
        Action::NextDraft => (
            "Opens the next scene that isn't marked revised or done yet.",
            "revision",
        ),
        Action::EchoWords => (
            "Lights up a word you've used again too soon, like “the lamp… the lamp” a line apart.",
            "revision",
        ),
        Action::CheckNames => (
            "Finds names spelled two ways, like Oren and Orin, so a character stays the same person all through.",
            "notebook",
        ),
        Action::History => (
            "Every saved version of this scene, to compare with now or to bring back.",
            "history",
        ),

        Action::NewScene => (
            "At the end of the chapter or section you're in. You name it first.",
            "outline",
        ),
        Action::NewChapter => (
            "At the end of the {part} you're in, already named for you.",
            "outline",
        ),
        Action::NewPart => (
            "A new {part} at the end of the book, to hold chapters of its own.",
            "outline",
        ),
        Action::NewFolder => (
            "A folder beside the one you're on, to keep notes together.",
            "outline",
        ),
        Action::Rename => (
            "A new name for the scene or folder you're on. Its file is renamed to match.",
            "outline",
        ),
        Action::Details => (
            "How far along it is, through whose eyes, what happens, how long it should be, and if it goes in exports.",
            "outline",
        ),
        Action::MoveUp => (
            "Up one place. At the top of a chapter, a scene crosses into the one before.",
            "outline",
        ),
        Action::MoveDown => (
            "Down one place. At the bottom of a chapter, a scene crosses into the next.",
            "outline",
        ),
        Action::Delete => (
            "It goes to the Trash at the bottom of the outline. From the Trash, it goes for good. It asks first.",
            "outline",
        ),
        Action::Restore => ("Puts it back where it was, words and all.", "outline"),
        Action::Corkboard => (
            "Every scene as a card on a board: see the whole book at once, move scenes, note what happens in each.",
            "corkboard",
        ),

        Action::Goals => (
            "How many words the book is aiming for, a day to be done by, and what makes a good day.",
            "sprints",
        ),
        Action::Progress => (
            "Your words each week, your pace lately, and roughly when you'll reach your goal. No streaks.",
            "sprints",
        ),
        Action::Sessions => (
            "Every time you sat down to write, like a diary: when, where, how many words, and what changed.",
            "sessions",
        ),
        Action::SaveSession => (
            "Keeps this sitting in your writing sessions now, instead of when you quit.",
            "sessions",
        ),

        Action::Export => (
            "A Word file, a PDF, an ebook or a paperback, ready to send or to print.",
            "compile",
        ),
        Action::ManuscriptLook => (
            "How the manuscript looks: the font, the paper, the spacing and the chapter headings.",
            "compile",
        ),
        Action::PaperbackLook => (
            "How the printed book looks: the page size, the font and the size of the text.",
            "paperback",
        ),
        Action::EbookDetails => (
            "What a shop asks about the ebook: a cover, a description, an ISBN and so on.",
            "paperback",
        ),
        Action::AuthorDetails => (
            "Your name and how to reach you, for the manuscript's title page.",
            "compile",
        ),
        Action::Compile => (
            "The whole book as one plain Markdown file, in its exports folder.",
            "compile",
        ),
        Action::ProjectMap => (
            "Writes project.md: every part, chapter and scene with its words, on one page.",
            "compile",
        ),

        Action::NewBook => (
            "A novel, a short story or an empty book. This one is saved first, and stays where it is.",
            "books",
        ),
        Action::OpenBook => (
            "Another book you've written in, or one from any folder. This one is saved first.",
            "books",
        ),
        Action::BringInDraft => (
            "A Word file, Markdown or plain text becomes a new book. Your file stays as it is.",
            "books",
        ),
        Action::RenameBook => (
            "Changes the title on the book and its exports. Its folder keeps its name.",
            "books",
        ),
        Action::WhereKept => (
            "Which folder this book is, and whether it's synced or copied anywhere. Open it, or move it.",
            "books",
        ),
        Action::SaveCopy => (
            "The whole book as one .zip with today's date, to keep safe or to send. Any Grimoire opens it again.",
            "books",
        ),
        Action::MoveHistoryOut => (
            "Moves this book's writing history out of the synced folder, where sync can't damage it.",
            "sessions",
        ),

        Action::Themes => (
            "Each one shows as you move through the list. Esc puts the old one back.",
            "themes",
        ),
        Action::MusicToggle => (
            "Music while you write, in a pane of its own. Off until you want it.",
            "music",
        ),
        Action::MusicSource => (
            "Where music comes from: YouTube Music, Spotify, Jellyfin or Plex.",
            "music",
        ),
        Action::Spellcheck => (
            "Underlines words that might be misspelt as you write.",
            "spelling",
        ),
        Action::SpellingLanguage => (
            "American, British, Canadian or Australian English. Each press tries the next.",
            "spelling",
        ),
        Action::TaughtWords => (
            "Every word you told spellcheck to leave alone. Take one back and it's underlined again.",
            "spelling",
        ),
        Action::LineWidth => (
            "How long a line of prose can run. Each press tries the next width.",
            "settings",
        ),
        Action::Icons => (
            "A little symbol beside each row of the outline.",
            "settings",
        ),
        Action::Typewriter => (
            "In focus mode, the line you're writing stays near the middle of the screen, like paper in a typewriter.",
            "focus",
        ),
        Action::Voices => (
            "Who reads aloud: a natural Piper voice if you have one, or your computer's own.",
            "revision",
        ),

        Action::Help => (
            "Everything Grimoire does, in plain words. Type to search it.",
            "getting-started",
        ),
        Action::HelpTopic("keys") => ("Every key there is, by the place it works in.", "keys"),
        Action::About => (
            "Which version this is, and who made it: Catfinity Studios, makers of Catfinity.",
            "getting-started",
        ),
        Action::License => (
            "Free to use, even for work you sell. Credit is all it asks.",
            "license",
        ),
        Action::Donate => (
            "Grimoire is free. A tip on Ko-fi helps it keep growing, and is never required.",
            "getting-started",
        ),
        _ => ("", "getting-started"),
    };
    (says.replace("{part}", part), topic)
}

/// The box, and its left column.
const MENU_W: u16 = 74;
const DOORS_W: u16 = 23;
/// The longest group has this many rows: the box keeps one height, so it
/// stays put while you look through it.
const ROWS: u16 = 10;
/// Rows for what the highlighted row does.
const SAYS: u16 = 2;

pub(super) fn draw_menu(f: &mut Frame, app: &App, area: Rect, t: &Theme) {
    let Some((door, sub, row)) = app.menu_at() else {
        return;
    };
    let doors = app.menu();
    let quits = doors.get(door).is_some_and(|d| d.action == Action::Quit);
    // Everything but the search, and a row of air before the way out.
    let rows = ROWS.max(doors.len() as u16);
    // Side by side when there's room, one after the other when there isn't.
    let wide = area.width >= 64;
    let title = match (sub, row) {
        (Some(sub), Some(_)) if !wide => format!("GRIMOIRE › {}", sub.name().to_uppercase()),
        _ => "GRIMOIRE".to_string(),
    };
    let body = kit::Sheet {
        title: &title,
        says: "",
        foot: match row {
            Some(_) => "↑↓ choose   Enter do it   type to find   Esc back",
            None if quits => "↑↓ choose   Enter quit   type to find   Esc close",
            None => "↑↓ choose   Enter open   type to find   Esc close",
        },
        width: MENU_W,
        rows: 2 + rows + 1 + SAYS,
    }
    .open(f, app, area, t);
    if body.height == 0 {
        return;
    }
    let frame = Rect {
        x: body.x.saturating_sub(kit::EDGES / 2),
        width: body.width + kit::EDGES,
        ..body
    };
    // A short window gives up the sentence first, then the search field.
    let says = body.height > rows + SAYS;
    let search = body.height > rows + SAYS + 2 || (!says && body.height > rows + 1);
    let mut list = body;
    if search {
        draw_search(f, app, kit::line_of(body, 0), (door == 0, &doors[0]), t);
        kit::hairline(f, frame, body.y + 1, t);
        list = kit::below(list, 2);
    }
    if says {
        list.height -= SAYS + 1;
        kit::hairline(f, frame, list.bottom(), t);
        let words = app
            .menu_highlight()
            .map(|a| about_row(&a, &app.project.meta.part_noun().to_lowercase()).0)
            .unwrap_or_default();
        for (i, l) in wrap_words(&words, body.width as usize)
            .into_iter()
            .take(SAYS as usize)
            .enumerate()
        {
            let at = Rect::new(body.x, list.bottom() + 1 + i as u16, body.width, 1);
            f.render_widget(Span::styled(l, Style::default().fg(t.text)), at);
        }
    }
    if !wide {
        match (sub, row) {
            (Some(sub), Some(_)) => draw_group(f, app, list, (sub, row), t),
            _ => draw_doors(f, app, list, (door, false), t),
        }
        return;
    }
    let left = Rect {
        width: DOORS_W,
        ..list
    };
    draw_doors(f, app, left, (door, row.is_some()), t);
    // The line between the columns, joined to the ones above and below.
    let line = Style::default().fg(t.border);
    let x = left.right();
    let mut upright = |y: u16, glyph: &'static str| {
        let at = Rect::new(x, y, 1, 1).intersection(f.area());
        f.render_widget(Span::styled(glyph, line), at);
    };
    (list.y..list.bottom()).for_each(|y| upright(y, "│"));
    if search {
        upright(list.y - 1, "┬");
    }
    if says {
        upright(list.bottom(), "┴");
    }
    let right = Rect {
        x: x + 2,
        width: body.right().saturating_sub(x + 2),
        ..list
    };
    match sub {
        Some(sub) => draw_group(f, app, right, (sub, row), t),
        None => {
            let art = crate::ui::BOOK_ART.len() as u16;
            if right.height >= art {
                let at = Rect {
                    y: right.y + (right.height - art) / 2,
                    height: art,
                    ..right
                };
                crate::ui::draw_book_art(f, at, t, app.frame);
            }
        }
    }
}

/// The field on top, to say that typing works: it opens Ctrl-K.
fn draw_search(f: &mut Frame, app: &App, at: Rect, (on, item): (bool, &Item), t: &Theme) {
    kit::Field {
        buf: "",
        ghost: &item.name,
        active: on,
        ..Default::default()
    }
    .draw(f, at, t);
    let key_w = width(&item.key) as u16;
    if at.width > key_w + 20 {
        let key = Rect::new(at.right() - key_w - 1, at.y, key_w, 1);
        f.render_widget(Span::styled(item.key.clone(), key_style(t)), key);
    }
    app.lands(at, Hit::Door(0));
}

fn draw_doors(f: &mut Frame, app: &App, at: Rect, (sel, inside): (usize, bool), t: &Theme) {
    let room = at.width as usize;
    let mut rows = Vec::new();
    for (i, item) in app.menu().iter().enumerate().skip(1) {
        if item.action == Action::Quit {
            rows.push((None, Line::default()));
        }
        let mut line = item_line(i == sel && !inside, item, room, t);
        // The group you're in keeps its light while the keys are inside it.
        if i == sel && inside {
            line.spans[1].style = Style::default().fg(t.accent);
        } else if item.action == Action::Conflicts && i != sel {
            line.spans[1].style = Style::default().fg(t.warn);
        }
        rows.push((Some(i), line));
    }
    kit::groups(f, app, at, sel, rows, Hit::Door, t);
}

fn draw_group(f: &mut Frame, app: &App, at: Rect, (sub, sel): (Sub, Option<usize>), t: &Theme) {
    let rows = app.submenu(sub);
    kit::list(
        f,
        app,
        at,
        (sel.unwrap_or(0), rows.len()),
        Hit::Inside,
        t,
        |i, on, room| {
            let mut item = rows[i].clone();
            // The outline's letters, anywhere but in the outline's own group.
            if sub != Sub::Outline && item.key.chars().count() == 1 {
                item.key = format!("{}{IN_OUTLINE}", item.key);
            }
            item_line(on && sel.is_some(), &item, room, t)
        },
    );
}

/// A lone letter is a key in the outline and a letter everywhere else.
const IN_OUTLINE: &str = " in the outline";

/// A key as it's shown at the right of a row, with where it works.
pub(super) fn key_spans(key: &str, t: &Theme) -> Vec<Span<'static>> {
    let (key, place) = match key.strip_suffix(IN_OUTLINE) {
        Some(letter) => (letter, IN_OUTLINE),
        None => (key, ""),
    };
    vec![
        Span::styled(key.to_string(), key_style(t)),
        Span::styled(place, Style::default().fg(t.dim)),
    ]
}

/// A row: its name, how it stands, and the key that does the same.
fn item_line(on: bool, item: &Item, room: usize, t: &Theme) -> Line<'static> {
    let gap = if item.is.is_empty() || item.key.is_empty() {
        ""
    } else {
        "  "
    };
    // A cell of air at the end, so nothing touches the edge of the highlight.
    let right = width(&item.is) + gap.len() + width(&item.key) + 1;
    let left = room.saturating_sub(2 + right);
    let name = crate::text::pad(&item.name, left);
    let is = if item.is == "off" { t.dim } else { t.text };
    let mut spans = vec![
        kit::mark(on, t),
        Span::styled(name, kit::name_style(on, t)),
        Span::styled(format!("{}{gap}", item.is), Style::default().fg(is)),
    ];
    spans.extend(key_spans(&item.key, t));
    spans.push(Span::raw(" "));
    Line::from(spans).style(kit::picked(on, t))
}
