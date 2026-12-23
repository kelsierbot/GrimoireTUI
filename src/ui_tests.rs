//! The whole desk, driven the way a writer drives it: keys go through the same
//! routing as the running app (`on_key`), and every press is followed by a
//! real frame drawn into ratatui's test backend, so what's asserted is what
//! would be on screen. Each test gets a book of its own in a temp dir, and
//! nothing reads or writes ~/.config.

use super::*;
use crate::app::Setup;
use crate::palette::Sub;
use grimoire_core::recovery;
use grimoire_core::settings::Settings;
use grimoire_core::spell;
use ratatui::Terminal;
use ratatui::backend::TestBackend;
use ratatui::style::Modifier;
use std::fs;
use unicode_segmentation::UnicodeSegmentation;

mod keeping;

struct Desk {
    app: App,
    term: Terminal<TestBackend>,
    armed: bool,
    left: bool,
    root: PathBuf,
}

/// A new book, scaffolded like `grimoire new`. `seen` makes it look opened
/// before, so it launches on its first scene rather than the guide.
/// What Grimoire keeps outside a book goes to a folder of the tests' own,
/// never to that of whoever runs them.
fn own_data() -> PathBuf {
    static SET: std::sync::Once = std::sync::Once::new();
    let dir = std::env::temp_dir().join(format!("grimoire-ui-data-{}", std::process::id()));
    SET.call_once(|| grimoire_core::paths::set_data_dir(dir.clone()));
    dir
}

fn book(tag: &str, seen: bool) -> PathBuf {
    own_data();
    let name = format!("grimoire-ui-{tag}-{}", std::process::id());
    let root = std::env::temp_dir().join(&name).join(&name);
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).unwrap();
    project::scaffold(&root).unwrap();
    if seen {
        fs::create_dir_all(root.join(".grimoire")).unwrap();
        fs::write(root.join(".grimoire/progress.toml"), "").unwrap();
    }
    root
}

fn first_scene(root: &Path) -> PathBuf {
    let mut ch = root.join("manuscript");
    for _ in 0..2 {
        let mut dirs: Vec<PathBuf> = fs::read_dir(&ch)
            .unwrap()
            .map(|e| e.unwrap().path())
            .filter(|p| p.is_dir())
            .collect();
        dirs.sort();
        ch = dirs[0].clone();
    }
    ch.join("01-Scene-One.md")
}

impl Desk {
    fn open(root: PathBuf, w: u16, h: u16) -> Desk {
        let setup = Setup {
            music: music::Config::default(),
            theme: theme::default_theme(),
            settings: Settings::default(),
            background: false,
        };
        let app = App::with(Project::load(&root).unwrap(), setup).unwrap();
        let mut d = Desk {
            app,
            term: Terminal::new(TestBackend::new(w, h)).unwrap(),
            armed: false,
            left: false,
            root,
        };
        d.draw();
        d
    }

    fn draw(&mut self) {
        let app = &mut self.app;
        self.term.draw(|f| ui::draw(f, app)).unwrap();
    }

    fn resize(&mut self, w: u16, h: u16) {
        self.term.backend_mut().resize(w, h);
        self.draw();
    }

    fn press(&mut self, k: KeyEvent) {
        if on_key(&mut self.app, k, &mut self.armed) {
            self.left = true;
        }
        self.draw();
    }

    fn key(&mut self, code: KeyCode) {
        self.press(KeyEvent::new(code, KeyModifiers::NONE));
    }

    /// A left click, the way the running program takes one.
    fn click(&mut self, x: u16, y: u16) {
        if let Some(k) = self.app.on_click(x, y) {
            self.press(k);
        }
        self.draw();
    }

    /// Where `words` are on the screen: the last place, as a box lies over
    /// the desk.
    fn place(&self, words: &str) -> Option<(u16, u16)> {
        let buf = self.term.backend().buffer();
        let want: Vec<&str> = words.graphemes(true).collect();
        let at = |x: u16, y: u16| {
            let mut x = x;
            want.iter().all(|g| {
                let there = x < buf.area.width && buf[(x, y)].symbol() == *g;
                x += crate::text::width(g).max(1) as u16;
                there
            })
        };
        (0..buf.area.height)
            .rev()
            .flat_map(|y| (0..buf.area.width).map(move |x| (x, y)))
            .find(|&(x, y)| at(x, y))
    }

    fn click_on(&mut self, words: &str) {
        let Some((x, y)) = self.place(words) else {
            panic!("{words:?} is not on the screen:\n{}", self.screen());
        };
        self.click(x, y);
    }

    fn keys(&mut self, codes: &[KeyCode]) {
        for &c in codes {
            self.key(c);
        }
    }

    fn ctrl(&mut self, c: char) {
        self.press(KeyEvent::new(KeyCode::Char(c), KeyModifiers::CONTROL));
    }

    fn typed(&mut self, s: &str) {
        for c in s.chars() {
            self.key(KeyCode::Char(c));
        }
    }

    fn rows(&self) -> Vec<String> {
        let buf = self.term.backend().buffer();
        (0..buf.area.height)
            .map(|y| {
                (0..buf.area.width)
                    .map(|x| buf[(x, y)].symbol())
                    .collect::<String>()
            })
            .collect()
    }

    /// The whole screen, to print when a test finds it wrong.
    fn screen(&self) -> String {
        self.rows().join("\n")
    }

    fn shows(&self, s: &str) -> bool {
        self.rows().iter().any(|r| r.contains(s))
    }

    fn status(&self) -> String {
        self.rows().last().cloned().unwrap_or_default()
    }

    /// The whole screen as running text, for a message that may lie over
    /// several rows.
    fn said(&self) -> String {
        let rows = self.rows().join(" ");
        rows.split_whitespace().collect::<Vec<_>>().join(" ")
    }

    fn menu_open(&self) -> bool {
        matches!(self.app.overlay, Overlay::Menu { .. })
    }

    /// Down the menu screen that's up to the row starting `label`, and ↵.
    fn choose(&mut self, label: &str) {
        for _ in 0..40 {
            if self.shows(&format!("▸ {label}")) {
                self.key(KeyCode::Enter);
                return;
            }
            self.key(KeyCode::Down);
        }
        panic!("no {label} row:\n{}", self.rows().join("\n"));
    }
}

impl Drop for Desk {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
        if let Some(parent) = self.root.parent()
            && parent.file_name() == self.root.file_name()
        {
            let _ = fs::remove_dir(parent);
        }
    }
}

// ---- Esc and the menu ---------------------------------------------------

#[test]
fn esc_from_the_tree_opens_the_menu_and_esc_closes_it() {
    let mut d = Desk::open(book("esc-tree", true), 120, 35);
    assert_eq!(d.app.focus, Focus::Tree);
    d.key(KeyCode::Esc);
    assert!(d.menu_open());
    assert!(d.shows("Quit Grimoire"));
    d.key(KeyCode::Esc);
    assert_eq!(d.app.overlay, Overlay::None);
    assert!(!d.shows("Quit Grimoire"));
    assert_eq!(d.app.focus, Focus::Tree);
}

#[test]
fn closing_the_menu_leaves_you_in_the_editor() {
    let mut d = Desk::open(book("esc-editor", true), 120, 35);
    d.key(KeyCode::Tab);
    assert_eq!(d.app.focus, Focus::Editor);
    d.key(KeyCode::Esc);
    assert!(d.menu_open());
    d.key(KeyCode::Esc);
    assert_eq!(d.app.overlay, Overlay::None);
    assert_eq!(d.app.focus, Focus::Editor);
    assert!(d.status().contains("Ctrl-D focus mode"), "{}", d.status());
}

#[test]
fn esc_clears_a_selection_before_it_opens_the_menu() {
    let mut d = Desk::open(book("esc-sel", true), 120, 35);
    d.key(KeyCode::Tab);
    d.typed("Some words");
    // Drag across the first word, as with the mouse.
    let r = d.app.rect_editor;
    d.click(r.x, r.y);
    d.app.on_drag(r.x + 4, r.y);
    d.draw();
    assert!(d.app.editor.has_selection());
    d.key(KeyCode::Esc);
    assert!(!d.app.editor.has_selection());
    assert!(!d.menu_open());
    d.key(KeyCode::Esc);
    assert!(d.menu_open());
}

#[test]
fn quit_grimoire_saves_and_leaves() {
    let root = book("quit", true);
    let scene = first_scene(&root);
    let mut d = Desk::open(root, 120, 35);
    d.key(KeyCode::Tab);
    d.typed("Zyx marker");
    d.key(KeyCode::Esc);
    // Up from the first row wraps to the last: Quit Grimoire.
    d.key(KeyCode::Up);
    assert!(d.shows("▸ Quit Grimoire"));
    d.key(KeyCode::Enter);
    assert!(d.left, "Enter on Quit Grimoire leaves");
    let saved = fs::read_to_string(&scene).unwrap();
    assert!(saved.contains("Zyx marker"), "{saved}");
}

#[test]
fn the_menu_acts_on_the_scene_being_written() {
    let mut d = Desk::open(book("menu-target", true), 120, 35);
    // The tree's cursor wanders off to Scene Three; then back to writing.
    d.keys(&[KeyCode::Down, KeyCode::Down]);
    d.key(KeyCode::Tab);
    d.key(KeyCode::Esc);
    d.choose("This book");
    d.choose("Delete…");
    match &d.app.overlay {
        Overlay::Confirm { name, .. } => assert_eq!(name, "Scene One"),
        other => panic!("expected the delete prompt, got {other:?}"),
    }
}

#[test]
fn the_first_menu_is_short_and_the_rest_is_one_step_down() {
    let d = Desk::open(book("menu-rows", true), 120, 35);
    let labels = |rows: Vec<(String, palette::Action)>| -> Vec<String> {
        rows.into_iter().map(|(l, _)| l).collect()
    };
    let top = labels(d.app.menu());
    assert!(top.len() <= 10, "{top:?}");
    for want in [
        "Find anything…",
        "This book",
        "Writing tools",
        "Export…",
        "Start a new book…",
        "Open another book…",
        "Settings",
        "Help & about",
    ] {
        assert!(
            top.iter().any(|l| l.starts_with(want)),
            "no {want} in {top:?}"
        );
    }
    assert!(top.last().unwrap().starts_with("Quit Grimoire"));
    let writing = labels(d.app.submenu(Sub::Writing));
    for want in [
        "Focus mode",
        "Open a scene beside…",
        "Notes & TKs…",
        "Next scene still in draft",
        "Turn echo words on",
        "Start a sprint…",
    ] {
        assert!(
            writing.iter().any(|l| l.starts_with(want)),
            "no {want} in {writing:?}"
        );
    }
    assert!(
        !writing.iter().any(|l| l.contains("Music player")),
        "music is off"
    );
    for sub in [Sub::Book, Sub::Writing, Sub::Settings, Sub::Help] {
        assert_eq!(labels(d.app.submenu(sub)).last().unwrap(), "Back");
    }
}

#[test]
fn every_menu_row_says_what_it_does_and_has_a_help_topic() {
    let d = Desk::open(book("menu-about", true), 120, 35);
    let mut rows = d.app.menu();
    for sub in [Sub::Book, Sub::Writing, Sub::Settings, Sub::Help] {
        rows.extend(d.app.submenu(sub));
    }
    for (label, action) in rows {
        let (says, topic) = crate::app::overlays::about_row(&action, "part");
        assert!(!says.is_empty(), "{label} says nothing");
        assert!(!says.contains('—'), "{label}: no em dashes");
        assert_eq!(
            crate::help::TOPICS[crate::help::index(topic)].id,
            topic,
            "{label}"
        );
    }
}

#[test]
fn the_highlighted_row_explains_itself_and_question_mark_opens_its_page() {
    let mut d = Desk::open(book("menu-explain", true), 120, 35);
    d.key(KeyCode::Tab);
    d.key(KeyCode::Esc);
    d.choose("Writing tools");
    for _ in 0..10 {
        if d.shows("▸ Turn echo words on") {
            break;
        }
        d.key(KeyCode::Down);
    }
    assert!(
        d.shows("like \"the lamp… the lamp\""),
        "{}",
        d.rows().join("\n")
    );
    d.key(KeyCode::Char('?'));
    assert_eq!(help_topic(&d), Some("revision"));
    d.key(KeyCode::Esc);
    assert!(
        matches!(
            d.app.overlay,
            Overlay::Sub {
                sub: Sub::Writing,
                ..
            }
        ),
        "closing the help comes back to the group"
    );
}

#[test]
fn settings_and_back_again() {
    let mut d = Desk::open(book("settings", true), 120, 35);
    d.key(KeyCode::Esc);
    let at = d
        .app
        .menu()
        .iter()
        .position(|(_, a)| *a == palette::Action::Submenu(Sub::Settings))
        .unwrap();
    for _ in 0..at {
        d.key(KeyCode::Down);
    }
    d.key(KeyCode::Enter);
    assert!(matches!(
        d.app.overlay,
        Overlay::Sub {
            sub: Sub::Settings,
            ..
        }
    ));
    assert!(d.shows("Line width: 72 columns"));
    assert!(d.shows("typewriter scrolling"));
    d.key(KeyCode::Esc);
    assert_eq!(d.app.overlay, Overlay::Menu { sel: at });
}

#[test]
fn a_short_terminal_scrolls_the_menu_to_quit() {
    let mut d = Desk::open(book("short", true), 80, 16);
    d.key(KeyCode::Esc);
    assert!(d.shows("Find anything"));
    assert!(d.shows("esc close"), "the key hints stay in view");
    d.key(KeyCode::Up);
    assert!(d.shows("▸ Quit Grimoire"));
}

#[test]
fn the_palette_runs_the_same_actions() {
    let mut d = Desk::open(book("palette", true), 120, 35);
    d.ctrl('k');
    assert!(matches!(d.app.overlay, Overlay::Palette { .. }));
    d.typed("focus mode");
    d.key(KeyCode::Enter);
    assert!(d.app.focus_mode);
}

// ---- the status bar ------------------------------------------------------

#[test]
fn at_80_columns_the_status_bar_leads_with_esc() {
    let mut d = Desk::open(book("status80", true), 80, 24);
    assert!(d.status().contains("Esc menu"), "tree: {}", d.status());
    d.key(KeyCode::Tab);
    assert!(d.status().contains("Esc menu"), "editor: {}", d.status());
}

/// Wherever you are and however narrow the window, the last thing on the
/// screen is what Esc does, with the help beside it.
#[test]
fn the_way_out_is_always_in_the_corner() {
    let mut d = Desk::open(book("corner", true), 200, 50);
    d.key(KeyCode::Tab);
    d.typed("The lamp was lit.");
    d.ctrl('s');
    for w in [44, 60, 80, 100, 120, 200] {
        d.resize(w, 30);
        for focus in [Focus::Tree, Focus::Editor, Focus::Clearing] {
            d.app.focus = focus;
            d.draw();
            let row = d.status();
            assert!(row.trim_end().ends_with("F1 help  Esc menu"), "{w}: {row}");
        }
        d.app.focus = Focus::Editor;
        d.ctrl('a');
        let row = d.status();
        assert!(row.trim_end().ends_with("Esc unselect"), "{w}: {row}");
        d.key(KeyCode::Esc);
        d.ctrl('d');
        let row = d.status();
        assert!(row.trim_end().ends_with("Esc menu"), "{w}: {row}");
        d.ctrl('d');
    }
}

#[test]
fn a_hint_on_the_bottom_row_is_a_key_to_click() {
    let mut d = Desk::open(book("hint-click", true), 180, 40);
    d.click_on("Ctrl-K find anything");
    assert!(matches!(d.app.overlay, Overlay::Palette { .. }));
    d.key(KeyCode::Esc);
    d.click_on("Tab to the page");
    assert_eq!(d.app.focus, Focus::Editor);
    d.click_on("Ctrl-D focus mode");
    assert!(d.app.focus_mode);
    d.click_on("Ctrl-D leave focus mode");
    assert!(!d.app.focus_mode);
    d.click_on("Shift-Tab to the outline");
    assert_eq!(d.app.focus, Focus::Tree);
    d.click_on("F1 help");
    assert_eq!(help_topic(&d), Some("outline"));
    d.key(KeyCode::Esc);
    d.click_on("Esc menu");
    assert!(d.menu_open());
}

/// A message is never cut in the middle: one too long for the row is laid
/// over the rows above it, and the numbers and the keys stay where they are.
#[test]
fn a_long_message_is_read_whole_and_a_click_puts_it_away() {
    let mut d = Desk::open(book("long-message", true), 80, 24);
    let said = "brought in The Salt Road: 12 chapters, 36 scenes, 10,151 words, \
                and one picture that had to stay behind. Your own file is as it was.";
    d.app.msg = said.into();
    d.draw();
    assert!(d.said().contains(said), "{}", d.screen());
    let row = d.status();
    assert!(row.contains("0 of 80,000 words"), "{row}");
    assert!(row.trim_end().ends_with("F1 help  Esc menu"), "{row}");
    assert!(!row.contains("F10"), "nothing is left out: {row}");
    d.click_on("picture that had");
    assert!(d.app.msg.is_empty(), "put away");
    assert!(!d.said().contains("picture that had"));
    // A short one stays on the row, and a scene that couldn't be saved is
    // said beside it, not instead of it.
    d.key(KeyCode::Tab);
    d.typed("lamp");
    d.app.msg = "copied 4 words".into();
    d.app.save_state = crate::app::SaveState::Failed("no room on the disk".into());
    d.draw();
    let row = d.status();
    assert!(row.contains("● 1 not saved  copied 4 words"), "{row}");
}

/// In a narrow window whole things go, the ones that matter least first.
/// What isn't saved is never one of them.
#[test]
fn a_narrow_window_keeps_what_matters_most() {
    let mut d = Desk::open(book("narrow-row", true), 160, 40);
    d.key(KeyCode::Tab);
    d.typed("lamp");
    d.app.save_state = crate::app::SaveState::Failed("no room on the disk".into());
    d.draw();
    let row = d.status();
    for part in ["1 of 80,000 words", "───", "1 today", "● 1 not saved"] {
        assert!(row.contains(part), "{part}: {row}");
    }
    d.resize(60, 24);
    let row = d.status();
    assert!(row.contains("1 of 80,000 words  "), "{row}");
    assert!(!row.contains("───"), "the bar goes first: {row}");
    d.resize(38, 24);
    let row = d.status();
    assert!(row.contains("● 1 not saved"), "{row}");
    assert!(!row.contains("words"), "{row}");
}

// ---- notes beside the scene ------------------------------------------------

fn with_wren(tag: &str) -> Desk {
    let root = book(tag, true);
    fs::write(
        root.join("characters/wren.md"),
        "---\ntitle: Wren\n---\nA courier.\n",
    )
    .unwrap();
    let mut d = Desk::open(root, 120, 35);
    d.key(KeyCode::Tab);
    d.typed("Wren");
    d.key(KeyCode::Left);
    d.ctrl('o');
    assert!(d.app.codex.is_some(), "Ctrl-O on a name opens its note");
    assert!(d.shows("A courier."));
    d
}

#[test]
fn esc_closes_an_open_note_from_the_editor() {
    let mut d = with_wren("note-esc");
    assert_eq!(d.app.focus, Focus::Editor);
    assert!(d.status().contains("Esc close note"), "{}", d.status());
    d.key(KeyCode::Esc);
    assert!(d.app.codex.is_none());
    assert!(!d.menu_open(), "the first Esc only closes the note");
    d.key(KeyCode::Esc);
    assert!(d.menu_open());
}

#[test]
fn ctrl_o_again_puts_the_note_away() {
    let mut d = with_wren("note-toggle");
    d.ctrl('o');
    assert!(d.app.codex.is_none());
}

// ---- focus mode ------------------------------------------------------------

#[test]
fn focus_mode_hides_the_panes_and_comes_back() {
    let mut d = Desk::open(book("focus", true), 120, 35);
    assert!(d.shows("Manuscript"), "the tree is up");
    d.key(KeyCode::Tab);
    d.ctrl('d');
    assert!(d.app.focus_mode);
    assert!(!d.shows("Manuscript"), "the tree is hidden");
    assert!(!d.shows("clearing"), "so is the clearing");
    // Tab can't reach what isn't there.
    d.key(KeyCode::Tab);
    assert_eq!(d.app.focus, Focus::Editor);
    // Esc still opens the menu, and closing it goes back to focus mode.
    d.key(KeyCode::Esc);
    assert!(d.menu_open());
    d.key(KeyCode::Esc);
    assert!(d.app.focus_mode);
    d.ctrl('d');
    assert!(!d.app.focus_mode);
    assert!(d.shows("Manuscript"));
}

// ---- a new book --------------------------------------------------------------

#[test]
fn a_book_never_opened_starts_on_its_guide() {
    let d = Desk::open(book("guide", false), 120, 35);
    let open = d.app.open.expect("something is open");
    assert_eq!(d.app.project.nodes[open].area, project::Area::Format);
    assert!(d.status().contains("a new book"), "{}", d.status());
}

#[test]
fn a_book_opened_before_starts_on_its_first_scene() {
    let d = Desk::open(book("no-guide", true), 120, 35);
    let open = d.app.open.expect("something is open");
    assert_eq!(d.app.project.nodes[open].title, "Scene One");
}

#[test]
fn an_empty_scene_says_how_to_start() {
    let d = Desk::open(book("cue", true), 120, 35);
    assert!(d.shows("Tab or click to write"), "cue on an empty scene");
}

// ---- notes in the prose ----------------------------------------------------

#[test]
fn notes_and_tks_are_left_out_of_the_count() {
    let root = book("notes-count", true);
    let scene = first_scene(&root);
    let text = fs::read_to_string(&scene).unwrap();
    fs::write(
        &scene,
        format!("{text}One two %% three four %% five TK six.\n"),
    )
    .unwrap();
    let d = Desk::open(root, 120, 35);
    assert_eq!(d.app.project.total_words(), 4);
}

// ---- recovered words ---------------------------------------------------------

/// No safe place at all: neither in the book nor on this computer.
fn no_recovery(root: &Path) {
    fs::write(recovery::dir(root), "blocked").unwrap();
    let here = recovery::away_dir(root);
    fs::create_dir_all(here.parent().unwrap()).unwrap();
    let _ = fs::remove_dir_all(&here);
    fs::write(here, "blocked").unwrap();
}

/// Words a desk couldn't save before it went, as a crash leaves them.
fn left_behind(root: &Path, scene: &Path, body: &str) {
    let mut p = Project::load(root).unwrap();
    let i = p.nodes.iter().position(|n| n.path == scene).unwrap();
    p.nodes[i].body = body.into();
    recovery::Keeper::default().keep(&p, i).unwrap();
}

#[test]
fn letters_never_decide_what_happens_to_recovered_words() {
    let root = book("recover", true);
    let scene = first_scene(&root);
    left_behind(&root, &scene, "Words from before.\n");
    let mut d = Desk::open(root.clone(), 120, 35);
    assert!(matches!(d.app.overlay, Overlay::Recover { .. }));
    for c in ['n', 'N', 'y', 'q', 'x'] {
        d.key(KeyCode::Char(c));
        assert!(
            matches!(d.app.overlay, Overlay::Recover { .. }),
            "{c} must not decide"
        );
    }
    let project = Project::load(&root).unwrap();
    assert_eq!(recovery::pending(&project).len(), 1, "still recoverable");
    // Enter on the first choice restores them.
    d.key(KeyCode::Enter);
    assert_eq!(d.app.overlay, Overlay::None);
    let saved = fs::read_to_string(&scene).unwrap();
    assert!(saved.contains("Words from before."), "{saved}");
}

#[test]
fn deciding_later_keeps_the_recovered_words() {
    let root = book("recover-later", true);
    let scene = first_scene(&root);
    left_behind(&root, &scene, "Later words.\n");
    let mut d = Desk::open(root.clone(), 120, 35);
    d.key(KeyCode::Esc);
    assert_eq!(d.app.overlay, Overlay::None);
    let project = Project::load(&root).unwrap();
    assert_eq!(recovery::pending(&project).len(), 1);
}

// ---- lists ------------------------------------------------------------------

#[test]
fn moving_through_themes_previews_each_and_esc_puts_yours_back() {
    let mut d = Desk::open(book("themes", true), 120, 35);
    let mine = d.app.theme.name.clone();
    d.key(KeyCode::F(9));
    assert!(matches!(d.app.overlay, Overlay::Themes { .. }));
    d.key(KeyCode::Down);
    assert_ne!(d.app.theme.name, mine, "the next theme shows at once");
    d.key(KeyCode::Char('k'));
    assert_eq!(d.app.theme.name, mine);
    d.key(KeyCode::Up);
    assert_ne!(d.app.theme.name, mine, "and it goes round the list");
    d.key(KeyCode::Esc);
    assert_eq!(d.app.theme.name, mine);
}

// ---- themes ---------------------------------------------------------------

/// Every colour that words are drawn in, anywhere on the desk.
fn inks(d: &Desk) -> Vec<(ratatui::style::Color, ratatui::style::Color)> {
    let mut v: Vec<_> = d
        .term
        .backend()
        .buffer()
        .content
        .iter()
        .filter(|c| c.symbol().chars().all(char::is_alphanumeric))
        .map(|c| (c.fg, c.bg))
        .collect();
    v.sort_by_key(|c| format!("{c:?}"));
    v.dedup();
    v
}

/// The desk paints no background of its own, so on a white window the words
/// have to be dark ones. They were nearly white until 0.10, on every theme.
#[test]
fn every_word_on_the_desk_reads_on_a_white_window() {
    use ratatui::style::Color;
    let white = Color::Rgb(255, 255, 255);
    let mut desk = Vec::new();
    let mut d = Desk::open(book("white-window", true), 120, 35);
    d.app.window.heard = Some(white);
    for t in theme::presets() {
        if t.is_rainbow() {
            continue;
        }
        d.app.theme = t;
        for open in [None, Some(KeyCode::Esc), Some(KeyCode::F(9))] {
            if let Some(k) = open {
                d.key(k);
            } else {
                d.draw();
            }
            let ground = d.app.colours().ground;
            if open.is_none() {
                desk = inks(&d);
            }
            // Behind a box the desk goes quiet on purpose.
            let quiet = |ink: Color| {
                let back = |was: Color| theme::mix(was, ground, crate::ui::STEP_BACK);
                open.is_some() && desk.iter().any(|(was, _)| back(*was) == ink)
            };
            for (fg, bg) in inks(&d) {
                if quiet(fg) {
                    continue;
                }
                let on = if bg == Color::Reset { white } else { bg };
                let Some(c) = theme::contrast(fg, on) else {
                    continue;
                };
                assert!(
                    c >= 3.0,
                    "{}: words in {fg:?} on {on:?} are only {c:.1}\n{}",
                    d.app.theme.name,
                    d.screen()
                );
            }
            if open.is_some() {
                d.key(KeyCode::Esc);
            }
        }
    }
}

#[test]
fn the_theme_box_says_what_the_window_is_and_lets_you_say_otherwise() {
    use grimoire_core::settings::Window as Said;
    let mut d = Desk::open(book("window-said", true), 100, 35);
    d.key(KeyCode::F(9));
    assert!(d.shows("◂ auto (dark) ▸"), "{}", d.screen());
    let dark = d.app.colours().text;
    d.key(KeyCode::Right);
    d.key(KeyCode::Right);
    assert!(d.shows("◂ light ▸"), "{}", d.screen());
    assert_ne!(d.app.colours().text, dark, "previewed at once");
    d.key(KeyCode::Esc);
    assert_eq!(d.app.window.said, Said::Auto, "Esc puts it back");
    assert_eq!(d.app.colours().text, dark);
}

/// The Mac's Terminal before macOS 26 garbles full colours.
#[test]
fn a_terminal_with_256_colours_is_sent_no_others() {
    use ratatui::style::Color;
    let mut d = Desk::open(book("few-colours", true), 120, 35);
    d.app.window.few_colours = true;
    for t in theme::presets() {
        d.app.theme = t;
        d.draw();
        let full = |c: Color| matches!(c, Color::Rgb(..));
        assert!(
            d.term
                .backend()
                .buffer()
                .content
                .iter()
                .all(|c| !full(c.fg) && !full(c.bg) && !full(c.underline_color)),
            "{}",
            d.app.theme.name
        );
    }
}

fn fg_colours_in_row(d: &Desk, y: u16) -> Vec<ratatui::style::Color> {
    let buf = d.term.backend().buffer();
    let mut v: Vec<ratatui::style::Color> = (0..buf.area.width).map(|x| buf[(x, y)].fg).collect();
    v.sort_by_key(|c| format!("{c:?}"));
    v.dedup();
    v
}

#[test]
fn the_rainbow_theme_paints_its_accent_as_a_spectrum() {
    let mut d = Desk::open(book("rainbow", true), 120, 35);
    d.app.theme = theme::presets()
        .into_iter()
        .find(|t| t.is_rainbow())
        .unwrap();
    d.draw();
    let accent = d.app.theme.accent;
    let buf = d.term.backend().buffer();
    let flat = (0..buf.area.height)
        .flat_map(|y| (0..buf.area.width).map(move |x| (x, y)))
        .filter(|&(x, y)| buf[(x, y)].fg == accent || buf[(x, y)].bg == accent)
        .count();
    assert_eq!(flat, 0, "no cell is left in the flat accent");
    // The focused tree's top border runs through several hues.
    assert!(
        fg_colours_in_row(&d, 0).len() >= 5,
        "the border is one colour"
    );
}

#[test]
fn a_flat_theme_keeps_its_accent() {
    let d = Desk::open(book("flat-accent", true), 120, 35);
    let accent = d.app.theme.accent;
    let buf = d.term.backend().buffer();
    assert_eq!(buf[(0, 0)].fg, accent, "the focused border is the accent");
}

#[test]
fn the_theme_picker_scrolls_on_a_short_terminal() {
    let mut d = Desk::open(book("picker", true), 80, 24);
    d.key(KeyCode::F(9));
    assert!(matches!(d.app.overlay, Overlay::Themes { .. }));
    assert!(d.shows("▸ Grimoire"), "starts at the top");
    assert!(!d.shows("Custom…") && d.shows("┃"), "there's more below");
    // Up from the first wraps to the last: Custom…, with Rainbow above it.
    d.key(KeyCode::Up);
    assert!(d.shows("Custom…"), "the last row scrolled into view");
    assert!(d.shows("Rainbow"));
    let second = &theme::presets()[1].name;
    assert!(!d.shows(second) && d.shows("┃"), "and more above");
    assert_eq!(d.app.theme.name, "Custom", "previewing the custom slot");
    d.key(KeyCode::Up);
    assert_eq!(d.app.theme.name, "Rainbow", "previewed as you move");
    d.key(KeyCode::Esc);
    assert_eq!(d.app.theme.name, "Grimoire", "Esc puts the old theme back");
}

// ---- the book at the top of the tree, and where focus mode is ----------------

#[test]
fn a_tall_tree_is_headed_by_the_spellbook_and_clicks_still_land() {
    let mut d = Desk::open(book("art-tall", true), 120, 42);
    assert!(d.shows("`───────────┴───────────'"), "the book is drawn");
    let rows = d.rows();
    let art = rows.iter().position(|r| r.contains("┴")).unwrap();
    let novel = rows
        .iter()
        .position(|r| r.contains("Novel Format"))
        .unwrap();
    assert!(novel > art, "the tree starts below the book");
    // Clicking Scene Two's row opens Scene Two, not whatever is a book's
    // height further down the list.
    let left = |r: &String| r.chars().take(30).collect::<String>();
    let y = rows
        .iter()
        .position(|r| left(r).contains("Scene Two"))
        .unwrap() as u16;
    let x = rows[y as usize].chars().position(|c| c == 'S').unwrap() as u16;
    d.click(x, y);
    d.draw();
    let open = d.app.open.map(|i| d.app.project.nodes[i].title.clone());
    assert_eq!(open.as_deref(), Some("Scene Two"));
}

#[test]
fn a_short_tree_keeps_its_rows_and_skips_the_book() {
    let d = Desk::open(book("art-short", true), 80, 24);
    assert!(!d.shows("┴───"), "no book on a short terminal");
    assert!(
        d.rows()[1].contains("Novel Format"),
        "the tree starts at the top"
    );
}

#[test]
fn focus_mode_is_named_where_it_can_be_used() {
    let mut d = Desk::open(book("focus-hint", true), 140, 42);
    assert!(
        d.shows("timer · F2 starts it"),
        "the idle timer says what it is, and how it starts"
    );
    d.key(KeyCode::Tab);
    assert_eq!(d.app.focus, Focus::Editor);
    assert!(d.status().contains("Ctrl-D focus mode"), "{}", d.status());
    // Running, the timer is "writing", so "focus" only ever means focus mode.
    d.key(KeyCode::F(2));
    assert!(d.shows("writing · "), "timer label while running");
    assert!(!d.rows().iter().any(|r| r.contains("┌ focus ·")));
}

#[test]
fn the_music_pane_says_its_keys_when_focused() {
    let root = book("music-keys", true);
    let setup = Setup {
        // On but unconfigured: the pane shows, nothing is polled.
        music: music::Config {
            enabled: true,
            ..music::Config::default()
        },
        theme: theme::default_theme(),
        settings: Settings::default(),
        background: false,
    };
    let app = App::with(Project::load(&root).unwrap(), setup).unwrap();
    let mut d = Desk {
        app,
        term: Terminal::new(TestBackend::new(140, 42)).unwrap(),
        armed: false,
        left: false,
        root,
    };
    d.draw();
    assert!(!d.shows("[ prev · space ⏯ · ] next"), "only while focused");
    for _ in 0..5 {
        if d.app.focus == Focus::Music {
            break;
        }
        d.key(KeyCode::Tab);
    }
    assert_eq!(d.app.focus, Focus::Music);
    assert!(
        d.shows("[ prev · space ⏯ · ] next"),
        "the pane's edge names the keys"
    );
    assert!(d.status().contains("[ ] track"), "{}", d.status());
}

// ---- spelling: click a misspelt word ----------------------------------------

/// A book whose first scene reads `body`, open on it with the dictionary
/// loaded (tests start no background work, so it's built here).
fn spelling_desk(tag: &str, body: &str) -> Desk {
    let root = book(tag, true);
    let scene = first_scene(&root);
    let text = fs::read_to_string(&scene).unwrap();
    let front_end = text.find("\n---\n").map(|i| i + 5).unwrap_or(0);
    fs::write(&scene, format!("{}\n{body}\n", &text[..front_end])).unwrap();
    let mut d = Desk::open(root, 120, 35);
    d.app.load_speller_now();
    d.draw();
    d
}

/// Where `needle` is on screen, (x, y), searching right of the tree.
fn at(d: &Desk, needle: &str) -> (u16, u16) {
    for (y, r) in d.rows().iter().enumerate() {
        let chars: Vec<char> = r.chars().collect();
        let n: Vec<char> = needle.chars().collect();
        for x in 31..chars.len().saturating_sub(n.len()) {
            if chars[x..x + n.len()] == n[..] {
                return (x as u16, y as u16);
            }
        }
    }
    panic!("{needle:?} not on screen:\n{}", d.rows().join("\n"));
}

fn click(d: &mut Desk, needle: &str) {
    let (x, y) = at(d, needle);
    d.click(x + 1, y);
    d.draw();
}

fn popup_open(d: &Desk) -> bool {
    matches!(d.app.overlay, Overlay::Spelling { inline: true, .. })
}

fn scene_text(d: &Desk) -> String {
    d.app.editor.text()
}

#[test]
fn clicking_a_misspelt_word_offers_its_fixes_and_one_undo_takes_one_back() {
    let mut d = spelling_desk("spell-fix", "Teh cat sat.");
    click(&mut d, "Teh cat");
    assert!(popup_open(&d), "the popup opens on the word");
    assert!(d.shows("“Teh”"));
    assert!(d.shows("Always ignore (every book)"));
    // "The", in the word's own capitalisation, is on offer; clicking it fixes.
    click(&mut d, "The ");
    assert!(!popup_open(&d));
    assert!(
        scene_text(&d).contains("The cat sat."),
        "{}",
        scene_text(&d)
    );
    let i = d.app.open.unwrap();
    assert!(d.app.project.nodes[i].dirty, "autosave sees the change");
    d.ctrl('z');
    assert!(
        scene_text(&d).contains("Teh cat sat."),
        "one undo takes it back"
    );
}

#[test]
fn right_click_opens_the_same_popup() {
    let mut d = spelling_desk("spell-right", "Teh cat sat.");
    let (x, y) = at(&d, "Teh cat");
    d.app.on_right_click(x + 1, y);
    d.draw();
    assert!(popup_open(&d));
}

#[test]
fn always_ignore_in_this_book_writes_its_list_and_lifts_the_underline() {
    let mut d = spelling_desk("spell-book", "Qwyrk waits.");
    let (x, y) = at(&d, "Qwyrk");
    assert!(
        d.term.backend().buffer()[(x, y)]
            .modifier
            .contains(Modifier::UNDERLINED),
        "underlined to begin with"
    );
    click(&mut d, "Qwyrk");
    click(&mut d, "Always ignore (this book)");
    let list = fs::read_to_string(d.root.join("dictionary.txt")).unwrap_or_default();
    assert!(list.lines().any(|l| l == "Qwyrk"), "{list}");
    d.key(KeyCode::End); // off the word, so it would be underlined again
    let (x, y) = at(&d, "Qwyrk");
    assert!(
        !d.term.backend().buffer()[(x, y)]
            .modifier
            .contains(Modifier::UNDERLINED),
        "no longer underlined"
    );
}

#[test]
fn the_every_book_list_is_kept_and_read_by_the_next_launch() {
    let dir = std::env::temp_dir().join(format!("grimoire-ui-userdict-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    let list = dir.join("dictionary.txt");
    let mut d = spelling_desk("spell-user", "Zorblat waits.");
    d.app.user_dict = Some(list.clone());
    click(&mut d, "Zorblat");
    click(&mut d, "Always ignore (every book)");
    assert!(spell::words_in(&list).contains(&"Zorblat".to_string()));
    // A fresh app — another book, even — accepts it once it reads the list.
    let mut other = spelling_desk("spell-user-2", "Zorblat returns.");
    let line = other
        .app
        .editor
        .lines
        .iter()
        .position(|l| l.contains("Zorblat"))
        .unwrap();
    assert!(
        !other.app.misspellings(line).is_empty(),
        "without the list it's a misspelling"
    );
    other.app.user_dict = Some(list.clone());
    other.app.load_speller_now();
    assert!(
        other.app.misspellings(line).is_empty(),
        "accepted in every book"
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_letter_closes_the_popup_and_is_typed() {
    let mut d = spelling_desk("spell-type", "Teh cat sat.");
    click(&mut d, "Teh cat");
    assert!(popup_open(&d));
    d.key(KeyCode::Char('x'));
    assert!(!popup_open(&d), "typing puts the popup away");
    assert!(
        scene_text(&d).contains('x'),
        "and the letter lands in the prose"
    );
}

#[test]
fn clicking_a_correct_word_or_a_note_opens_nothing() {
    let mut d = spelling_desk("spell-none", "%% Teh %% the cat sat.");
    click(&mut d, "cat sat");
    assert!(!popup_open(&d), "a correct word just places the caret");
    click(&mut d, "Teh %%");
    assert!(!popup_open(&d), "notes aren't prose to correct");
}

#[test]
fn f8_offers_the_same_ways_to_ignore() {
    let mut d = spelling_desk("spell-f8", "Teh cat sat.");
    d.key(KeyCode::Tab);
    d.key(KeyCode::F(8));
    assert!(matches!(
        d.app.overlay,
        Overlay::Spelling { inline: false, .. }
    ));
    assert!(d.shows("Ignore for now"));
    assert!(d.shows("Always ignore (this book)"));
    assert!(d.shows("Always ignore (every book)"));
}

/// Not a test: `GRIMOIRE_SCENE_DUMP=<file> cargo test dump_pomodoro -- --ignored`
/// writes every theme's Pomodoro (idle, midday, night) as JSON cells with
/// their colours, for rendering a contact sheet to look at.
#[test]
#[ignore]
fn dump_pomodoro_previews() {
    let Ok(out) = std::env::var("GRIMOIRE_SCENE_DUMP") else {
        return;
    };
    let frame: u64 = std::env::var("GRIMOIRE_SCENE_FRAME")
        .ok()
        .and_then(|f| f.parse().ok())
        .unwrap_or(0);
    let hex = |c: ratatui::style::Color| match c {
        ratatui::style::Color::Rgb(r, g, b) => format!("{r:02x}{g:02x}{b:02x}"),
        _ => "ffffff".into(),
    };
    let mut themes = Vec::new();
    for t in theme::presets() {
        let mut shots = Vec::new();
        for (label, phase, p) in [
            ("idle", scene::Phase::Idle, 0.0),
            ("writing", scene::Phase::Focus, 0.42),
            ("break", scene::Phase::Break, 0.55),
        ] {
            let g = scene::render(scene::Scenery::for_theme(&t.name), phase, p, false, frame);
            let night = phase == scene::Phase::Break;
            let rows: Vec<Vec<(String, String)>> = g
                .iter()
                .enumerate()
                .map(|(y, row)| {
                    row.iter()
                        .enumerate()
                        .map(|(x, &(ch, ink))| {
                            let mut c = ui::scene_colour(ink, &t, night);
                            if t.is_rainbow() && c == t.accent {
                                c = t.hue(x as f32 * 3.0 + y as f32 * 7.0);
                            }
                            (ch.to_string(), hex(c))
                        })
                        .collect()
                })
                .collect();
            shots.push(serde_json::json!({ "label": label, "rows": rows }));
        }
        themes.push(serde_json::json!({ "name": t.name, "border": hex(t.border), "shots": shots }));
    }
    fs::write(out, serde_json::to_string(&themes).unwrap()).unwrap();
}

// ---- the Pomodoro and the Visualizer ---------------------------------------

#[test]
fn every_theme_draws_its_own_pomodoro_through_the_real_desk() {
    let mut d = Desk::open(book("pomodoro-worlds", true), 140, 42);
    let mut seen: Vec<Vec<String>> = Vec::new();
    for t in theme::presets() {
        d.app.theme = t.clone();
        d.app.pomo.reset();
        d.draw();
        let pane = |d: &Desk| -> Vec<String> {
            let r = d.app.rect_scene;
            let rows = d.rows();
            (r.y..r.y + r.height)
                .map(|y| {
                    rows[y as usize]
                        .chars()
                        .skip(r.x as usize)
                        .take(r.width as usize)
                        .collect()
                })
                .collect()
        };
        let idle = pane(&d);
        assert!(
            !seen.contains(&idle),
            "{} looks like another theme's world",
            t.name
        );
        seen.push(idle);
        // Running, and on to night, across a spread of frames: no panics, and
        // the title keeps its words.
        d.key(KeyCode::F(2));
        for f in (0..300).step_by(37) {
            d.app.frame = f;
            d.draw();
        }
        assert!(d.shows("writing · "), "{}", t.name);
        d.app.pomo.phase = scene::Phase::Break;
        for f in (0..300).step_by(41) {
            d.app.frame = f;
            d.draw();
        }
        assert!(d.shows("break · "), "{}", t.name);
    }
}

#[test]
fn the_pane_switches_between_pomodoro_and_visualizer_and_there_is_no_garden() {
    let mut d = Desk::open(book("two-views", true), 140, 42);
    assert!(
        d.shows("pomodoro visualizer"),
        "the switcher names both views"
    );
    assert_eq!(d.app.pane_mode, scene::Mode::Pomodoro);
    for _ in 0..6 {
        if d.app.focus == Focus::Clearing {
            break;
        }
        d.key(KeyCode::Tab);
    }
    assert_eq!(d.app.focus, Focus::Clearing);
    d.key(KeyCode::Right);
    assert_eq!(d.app.pane_mode, scene::Mode::Visualizer);
    d.key(KeyCode::Right);
    assert_eq!(
        d.app.pane_mode,
        scene::Mode::Pomodoro,
        "two views, round and back"
    );
    d.key(KeyCode::Left);
    assert_eq!(d.app.pane_mode, scene::Mode::Visualizer);
    for word in ["garden", "clearing", "spectrum"] {
        assert!(!d.shows(word), "{word} is still on screen");
    }
}

// ---- the Visualizer names the song -------------------------------------------

/// The left column's text (the tree, then the timer/visualizer pane).
fn left_column(d: &Desk) -> Vec<String> {
    d.rows()
        .iter()
        .map(|r| r.chars().take(crate::ui::LEFT_W as usize).collect())
        .collect()
}

fn playing_a_long_song(d: &mut Desk) {
    d.app.music.state = crate::music::State::Playing(crate::music::Track {
        title: "An Extraordinarily Long Song Title That Keeps On Going".into(),
        artist: "Somebody With A Long Name".into(),
        progress: 40.0,
        duration: 200.0,
        playing: true,
    });
    d.app.pane_mode = crate::scene::Mode::Visualizer;
    d.draw();
}

#[test]
fn the_visualizer_names_the_song_truncated_to_the_pane() {
    // Grimoire writes the song along the bottom; Nord puts it in the title.
    for name in ["Grimoire", "Nord"] {
        let mut d = Desk::open(book(&format!("viz-song-{}", name.len()), true), 120, 42);
        d.app.theme = theme::presets()
            .into_iter()
            .find(|t| t.name == name)
            .unwrap();
        playing_a_long_song(&mut d);
        let col = left_column(&d);
        let row = col
            .iter()
            .find(|r| r.contains("♪ An Extraordinarily"))
            .unwrap_or_else(|| panic!("{name}: the song isn't named:\n{}", col.join("\n")));
        assert!(row.contains('…'), "{name}: cut with an ellipsis: {row}");
        assert!(
            !row.contains("Keeps On Going"),
            "{name}: and cut to fit: {row}"
        );
    }
}

// ---- a custom theme borrows a preset's Pomodoro and Visualizer ------------

/// The Pomodoro/Visualizer pane's glyphs, row by row.
fn pane_glyphs(d: &Desk) -> Vec<String> {
    let r = d.app.rect_scene;
    let buf = d.term.backend().buffer();
    (r.y..r.y + r.height)
        .map(|y| (r.x..r.x + r.width).map(|x| buf[(x, y)].symbol()).collect())
        .collect()
}

/// The pane as a preset draws it in `mode`, for comparing against.
fn preset_pane(name: &str, mode: scene::Mode) -> Vec<String> {
    let mut d = Desk::open(book(&format!("mix-ref-{}", name.len()), true), 120, 35);
    d.app.theme = theme::presets()
        .into_iter()
        .find(|t| t.name == name)
        .unwrap();
    d.app.pane_mode = mode;
    d.draw();
    pane_glyphs(&d)
}

#[test]
fn a_custom_theme_mixes_one_presets_world_with_anothers_visualizer() {
    let mut d = Desk::open(book("mix", true), 120, 35);
    // F9, up from the top wraps to Custom…, Enter edits it.
    d.key(KeyCode::F(9));
    d.key(KeyCode::Up);
    d.key(KeyCode::Enter);
    assert!(matches!(d.app.overlay, Overlay::Custom { .. }));
    assert!(
        d.shows("pomodoro") && d.shows("visualizer"),
        "the pick rows are listed"
    );
    // Down past the twelve swatches to the Pomodoro row: the pane shows it.
    for _ in 0..12 {
        d.key(KeyCode::Down);
    }
    assert_eq!(d.app.pane_mode, scene::Mode::Pomodoro);
    for _ in 0..20 {
        if d.app.theme.world() == "Kanagawa" {
            break;
        }
        d.key(KeyCode::Right);
    }
    assert_eq!(d.app.theme.world(), "Kanagawa");
    assert!(d.shows("◂ Kanagawa ▸"));
    assert_eq!(
        pane_glyphs(&d),
        preset_pane("Kanagawa", scene::Mode::Pomodoro),
        "the pane previews Kanagawa's world"
    );
    // The Visualizer row: the pane switches to it, and ← goes back round.
    d.key(KeyCode::Down);
    assert_eq!(d.app.pane_mode, scene::Mode::Visualizer);
    for _ in 0..25 {
        if d.app.theme.look() == "Synthwave '84" {
            break;
        }
        d.key(KeyCode::Left);
    }
    assert_eq!(d.app.theme.look(), "Synthwave '84");
    assert_eq!(
        pane_glyphs(&d),
        preset_pane("Synthwave '84", scene::Mode::Visualizer),
        "the pane previews Synthwave's visualizer"
    );
    // Hex keys do nothing on a pick row; the colours are untouched.
    let swatches = |t: &theme::Theme| {
        (0..theme::ROLES.len())
            .map(|i| t.role(i))
            .collect::<Vec<_>>()
    };
    let before = swatches(&d.app.theme);
    d.typed("abcdef");
    assert_eq!(swatches(&d.app.theme), before);
    assert_eq!(d.app.theme.name, "Custom");
}

// ---- a book in a synced folder -----------------------------------------------

#[test]
fn a_synced_book_with_history_inside_offers_to_move_it_out() {
    if std::process::Command::new("git")
        .arg("--version")
        .output()
        .is_err()
    {
        eprintln!("skipping: no git");
        return;
    }
    let pid = std::process::id();
    let base = std::env::temp_dir().join(format!("grimoire-ui-synced-{pid}"));
    let _ = fs::remove_dir_all(&base);
    own_data();
    let root = base.join("Dropbox/Salt");
    fs::create_dir_all(&root).unwrap();
    project::scaffold(&root).unwrap();
    fs::create_dir_all(root.join(".grimoire")).unwrap();
    fs::write(root.join(".grimoire/progress.toml"), "").unwrap();
    let ok = std::process::Command::new("git")
        .args(["init", "-q", "."])
        .current_dir(&root)
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .status()
        .is_ok_and(|s| s.success());
    assert!(ok && root.join(".git").is_dir());

    let mut d = Desk::open(root.clone(), 120, 40);
    assert_eq!(d.app.cloud, Some(grimoire_core::cloud::Client::Dropbox));
    assert!(d.app.history_in_book);
    // A real launch says so, once per book.
    d.app.msg.clear();
    d.app.note_where_it_syncs(true);
    assert!(
        d.app
            .msg
            .contains("writing history is inside this Dropbox folder"),
        "{}",
        d.app.msg
    );
    d.app.msg.clear();
    d.app.note_where_it_syncs(true);
    assert_eq!(
        d.app.msg, "in Dropbox · conflicts are caught and kept",
        "only once"
    );
    d.draw();
    d.key(KeyCode::Esc);
    d.choose("This book");
    assert!(d.shows("Move writing history out…"), "offered in the menu");
    d.choose("Move writing history out");
    assert!(!root.join(".git").exists(), "moved out: {}", d.status());
    assert!(!d.app.history_in_book);
    assert!(d.said().contains("moved out"), "{}", d.screen());
    d.key(KeyCode::Esc);
    d.choose("This book");
    assert!(!d.shows("Move writing history out…"), "no longer offered");
    drop(d);
    let _ = fs::remove_dir_all(&base);
}

// ---- conflict copies: shown, named, settled, undone ----------------------

const DROPBOX_COPY: &str = "01-Scene-One (Ada's conflicted copy 2026-09-25).md";

/// A book whose first scene has a Dropbox conflict copy beside it.
fn conflicted(tag: &str) -> (PathBuf, PathBuf, PathBuf) {
    let root = book(tag, true);
    let scene = first_scene(&root);
    fs::write(
        &scene,
        "---\ntitle: \"Scene One\"\n---\n\nThe ferry left at dawn.\n",
    )
    .unwrap();
    let copy = scene.with_file_name(DROPBOX_COPY);
    fs::write(
        &copy,
        "---\ntitle: \"Scene One\"\n---\n\nThe ferry left at noon, from the laptop.\n",
    )
    .unwrap();
    (root, scene, copy)
}

fn in_trash(root: &Path, needle: &str) -> bool {
    fs::read_dir(root.join(".grimoire/trash"))
        .map(|rd| {
            rd.flatten()
                .any(|e| fs::read_to_string(e.path()).is_ok_and(|t| t.contains(needle)))
        })
        .unwrap_or(false)
}

#[test]
fn a_sync_apps_copy_is_named_in_the_tree_and_the_status_bar_warns() {
    let (root, _, _) = conflicted("conflict-badge");
    let d = Desk::open(root, 140, 42);
    assert!(d.shows("Dropbox copy"), "the tree names whose copy it is");
    assert!(d.status().contains("⚠ 1 conflict"), "{}", d.status());
    // and it isn't counted: the book is only the scene's five words
    assert_eq!(d.app.project.total_words(), 5);
}

#[test]
fn settling_takes_the_copy_and_ctrl_z_puts_both_back() {
    let (root, scene, copy) = conflicted("conflict-take");
    let mut d = Desk::open(root.clone(), 140, 42);
    d.app.open_conflicts();
    d.draw();
    assert!(d.shows("SETTLE CONFLICTS"));
    assert!(d.shows("Scene One · Dropbox copy"));
    d.key(KeyCode::Enter);
    assert!(matches!(d.app.overlay, Overlay::Settle { .. }));
    assert!(d.shows("Take the Dropbox copy"));
    assert!(
        d.app.beside.as_ref().is_some_and(|b| b.path == copy),
        "the copy is beside the scene"
    );
    assert!(d.shows("at noon"), "and readable there");
    d.key(KeyCode::Enter); // take it
    assert!(
        fs::read_to_string(&scene)
            .unwrap()
            .contains("from the laptop")
    );
    assert!(!copy.exists() && in_trash(&root, "from the laptop"));
    assert!(!d.status().contains("conflict"), "{}", d.status());
    // Ctrl-Z, straight away from the editor: both versions as they were.
    d.ctrl('z');
    assert!(fs::read_to_string(&scene).unwrap().contains("left at dawn"));
    assert!(copy.exists(), "the copy is back beside it");
    assert!(d.status().contains("⚠ 1 conflict"));
}

#[test]
fn keeping_the_scene_sends_the_copy_to_the_trash_and_back() {
    let (root, scene, copy) = conflicted("conflict-keep");
    let mut d = Desk::open(root.clone(), 140, 42);
    d.app.open_conflicts();
    d.key(KeyCode::Enter);
    d.key(KeyCode::Char('2'));
    assert!(fs::read_to_string(&scene).unwrap().contains("left at dawn"));
    assert!(!copy.exists() && in_trash(&root, "from the laptop"));
    d.ctrl('z');
    assert!(copy.exists());
}

#[test]
fn keeping_both_makes_a_scene_after_it_that_counts() {
    let (root, scene, copy) = conflicted("conflict-both");
    let mut d = Desk::open(root.clone(), 140, 42);
    d.app.open_conflicts();
    d.key(KeyCode::Enter);
    d.key(KeyCode::Char('3'));
    let kept = scene.with_file_name("02-Scene-One-Dropbox-copy.md");
    assert!(kept.exists(), "right after the original");
    assert!(!copy.exists());
    let title = d
        .app
        .project
        .nodes
        .iter()
        .find(|n| n.path == kept)
        .map(|n| n.title.clone());
    assert_eq!(title.as_deref(), Some("Scene One — Dropbox copy"));
    assert_eq!(d.app.project.total_words(), 5 + 8, "and both count now");
    d.ctrl('z');
    assert!(copy.exists() && !kept.exists());
}

#[test]
fn deleting_a_scene_takes_its_copies_to_the_trash_and_undo_brings_all_back() {
    let (root, scene, copy) = conflicted("conflict-delete");
    let mut d = Desk::open(root.clone(), 140, 42);
    // The tree is on the scene; ask to delete it.
    let i = d
        .app
        .project
        .nodes
        .iter()
        .position(|n| n.path == scene)
        .unwrap();
    d.app.reveal(i);
    d.app.focus = Focus::Tree;
    d.key(KeyCode::Char('d'));
    assert!(
        d.shows("and its Dropbox copy"),
        "the prompt says the copy goes too"
    );
    d.key(KeyCode::Char('y'));
    assert!(!scene.exists() && !copy.exists());
    assert!(in_trash(&root, "left at dawn") && in_trash(&root, "from the laptop"));
    d.ctrl('z');
    assert!(scene.exists() && copy.exists(), "one undo brings both back");
}

// ---- files a sync client hasn't delivered -----------------------------------

#[cfg(unix)]
fn set_mode(path: &Path, mode: u32) {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(path, fs::Permissions::from_mode(mode)).unwrap();
}

/// An online-only scene with no connection: the book opens, the row says it
/// can't be read, and typing into it is refused with the reason — nothing is
/// ever written over it.
#[cfg(unix)]
#[test]
fn a_scene_that_cannot_be_read_opens_as_a_row_that_says_so() {
    let root = book("unreadable", true);
    let scene = first_scene(&root);
    let before = fs::read(&scene).unwrap();
    set_mode(&scene, 0o000);
    let mut d = Desk::open(root.clone(), 120, 35);
    assert!(
        d.status().contains("can't be read right now"),
        "{}",
        d.status()
    );
    assert!(d.shows("can't read"), "the row carries the reason");
    d.key(KeyCode::Tab);
    d.typed("x");
    assert!(d.status().contains("can't be edited yet"), "{}", d.status());
    assert_eq!(d.app.project.dirty_count(), 0);
    set_mode(&scene, 0o644);
    assert_eq!(fs::read(&scene).unwrap(), before, "never written");
}

/// A scene that becomes unreadable while it has unsaved words: the save
/// waits (it doesn't fail, and it doesn't write), the words are kept in
/// recovery, and the status bar says it's waiting.
#[cfg(unix)]
#[test]
fn unsaved_words_wait_for_a_file_that_cannot_be_read() {
    let root = book("waiting", true);
    let scene = first_scene(&root);
    let mut d = Desk::open(root.clone(), 120, 35);
    d.key(KeyCode::Tab);
    d.typed("Kept.");
    set_mode(&scene, 0o000);
    assert!(d.app.commit_saves(), "waiting isn't a failure");
    d.draw();
    assert!(d.status().contains("waiting"), "{}", d.status());
    assert!(d.app.msg.contains("can't be saved yet"), "{}", d.app.msg);
    assert_eq!(d.app.project.dirty_count(), 1, "still unsaved, not dropped");
    let rel = scene.strip_prefix(&root).unwrap();
    let kept = root.join(".grimoire/recovery").join(rel);
    assert!(
        fs::read_to_string(&kept).unwrap().contains("Kept."),
        "a copy in recovery"
    );
    set_mode(&scene, 0o644);
    assert!(
        !fs::read_to_string(&scene).unwrap().contains("Kept."),
        "not written while it couldn't be checked"
    );
    // Readable again: the next save goes through.
    d.app.project.nodes[d.app.open.unwrap()].disk.unavailable = None;
    assert!(d.app.commit_saves());
    assert!(fs::read_to_string(&scene).unwrap().contains("Kept."));
}

// ---- export: TKs first, the manuscript's look, the author's details ---------

/// A seen book with words in its first scene, the export dialog open.
fn export_desk(tag: &str, words: &str) -> Desk {
    let root = book(tag, true);
    let scene = first_scene(&root);
    let text = fs::read_to_string(&scene).unwrap();
    fs::write(&scene, format!("{text}\n{words}\n")).unwrap();
    let mut d = Desk::open(root, 120, 40);
    d.app.open_export();
    d.draw();
    d
}

fn export_rows(d: &Desk) -> (usize, usize, usize, usize) {
    let Overlay::Export { parts, .. } = &d.app.overlay else {
        panic!("the export dialog isn't up");
    };
    // Word, PDF, Paperback, EPUB, Markdown; then each part.
    let how_much = 5 + parts.len();
    (how_much, how_much + 1, how_much + 2, how_much + 3)
}

fn go_to(d: &mut Desk, row: usize) {
    for _ in 0..20 {
        if matches!(d.app.overlay, Overlay::Export { sel, .. } if sel == row) {
            return;
        }
        d.key(KeyCode::Down);
    }
    panic!("row {row} not reached");
}

#[test]
fn export_says_what_tks_are_left_before_it_writes_anything() {
    let mut d = export_desk("tk-warn", "She took the TK from her coat.");
    assert!(d.shows("PDF"), "PDF is on offer");
    d.typed("x");
    assert!(d.shows("1 TK is still in the text"), "warned first");
    assert!(d.shows("took the TK from her coat"));
    assert!(!d.root.join("exports").exists(), "nothing written yet");
    d.typed("x");
    assert!(
        (d.shows("✓ exports/") || d.shows("✓ exports\\")),
        "the second x exports anyway"
    );
    assert!(d.shows("1 TK is left in the text"));
    assert!(d.root.join("exports").exists());
}

#[test]
fn the_look_dialog_saves_to_novel_toml_and_goes_back_to_export() {
    let mut d = export_desk("look", "Words.");
    let (_, look, _, _) = export_rows(&d);
    go_to(&mut d, look);
    d.key(KeyCode::Enter);
    assert!(matches!(d.app.overlay, Overlay::Look { .. }));
    assert!(d.shows("MANUSCRIPT LOOK"));
    d.key(KeyCode::Right); // Format: Modern → Classic
    d.key(KeyCode::Down);
    d.key(KeyCode::Right); // Paper: Letter → A4
    d.key(KeyCode::Esc);
    assert!(
        matches!(d.app.overlay, Overlay::Export { .. }),
        "back to the export dialog"
    );
    let toml = fs::read_to_string(d.root.join("novel.toml")).unwrap();
    assert!(
        toml.contains("format = \"classic\"") && toml.contains("paper = \"a4\""),
        "{toml}"
    );
    assert!(toml.contains("part_label"), "the rest of novel.toml stays");
    assert!(d.shows("Classic (Courier) · A4"));
}

#[test]
fn author_details_are_typed_in_and_kept() {
    let mut d = export_desk("author", "Words.");
    let (_, _, author, _) = export_rows(&d);
    assert!(d.shows("not set (the title page wants your name"));
    go_to(&mut d, author);
    d.key(KeyCode::Enter);
    assert!(matches!(d.app.overlay, Overlay::Author { .. }));
    d.key(KeyCode::Down); // legal name
    d.typed("Jane Q Smith");
    for _ in 0..5 {
        d.key(KeyCode::Down); // to email
    }
    d.typed("jane@example.com");
    d.key(KeyCode::Esc);
    assert!(matches!(d.app.overlay, Overlay::Export { .. }));
    assert!(d.shows("Jane Q Smith · jane@example.com"));
    let toml = fs::read_to_string(d.root.join("novel.toml")).unwrap();
    assert!(toml.contains("legal_name = \"Jane Q Smith\""), "{toml}");
    assert!(toml.contains("email = \"jane@example.com\""));
    // A fresh desk reads them back.
    let p = Project::load(&d.root).unwrap();
    assert_eq!(p.meta.contact.legal_name, "Jane Q Smith");
}

#[test]
fn how_much_takes_a_number_and_names_the_sample() {
    let mut d = export_desk("sample", "Words.");
    let (how_much, ..) = export_rows(&d);
    go_to(&mut d, how_much);
    assert!(d.shows("◂ the whole book ▸"));
    d.typed("2");
    assert!(
        d.shows("◂ the first 2 chapters ▸"),
        "typing a number asks for chapters"
    );
    d.key(KeyCode::Right);
    assert!(d.shows("◂ chapters 1-3 ▸"));
    d.key(KeyCode::Right);
    assert!(d.shows("◂ the first 10000 words ▸"));
    d.typed("x");
    assert!(
        d.shows("_First-10000-Words.docx"),
        "the sample's own file name"
    );
}

// ---- the paperback in the export dialog ------------------------------------

#[test]
fn the_export_dialog_offers_a_paperback_and_its_trim() {
    let mut d = Desk::open(book("paperback-row", true), 120, 35);
    d.app.open_export();
    d.draw();
    assert!(d.shows("[ ] Paperback"), "offered, off by default");
    assert!(
        d.shows("◂ 6 × 9 in ▸"),
        "the trim from novel.toml's default"
    );
    d.key(KeyCode::Down);
    d.key(KeyCode::Down);
    assert!(d.status().contains("trim size") || d.shows("←→ trim size"));
    d.key(KeyCode::Right);
    assert!(d.shows("◂ 5 × 8 in ▸"), "→ changes the trim");
    assert!(d.shows("[x] Paperback"), "and ticks it");
    d.key(KeyCode::Left);
    d.key(KeyCode::Left);
    assert!(d.shows("◂ 5.5 × 8.5 in ▸"), "← goes back round");
}

#[test]
fn the_export_dialog_fits_a_short_terminal_and_scrolls_to_the_cursor() {
    // Three parts, a TK to warn about, 80×24: more rows than fit.
    let mut d = export_desk(
        "export-short",
        "She took the TK from her coat.\n\nThe TK was cold.\n\nHe said TK and left.",
    );
    d.term = Terminal::new(TestBackend::new(80, 24)).unwrap();
    d.draw();
    assert!(d.shows("Word document"), "the top shows at first");
    assert!(d.shows("choose"), "the hint row is always there");
    d.typed("x"); // the TK warning adds rows
    assert!(d.shows("still in the text"));
    let Overlay::Export { parts, .. } = &d.app.overlay else {
        panic!("the export dialog isn't up");
    };
    let last = 5 + parts.len() + 3; // the Export button
    go_to(&mut d, last);
    assert!(d.shows("Export to exports/"), "the cursor's row is in view");
    assert!(d.shows("x export") || d.shows("esc close"), "and the hint");
    // Every row can be reached and seen, one at a time, going back up.
    for row in (0..last).rev() {
        d.key(KeyCode::Up);
        assert!(
            matches!(d.app.overlay, Overlay::Export { sel, .. } if sel == row),
            "row {row}"
        );
        assert!(
            d.rows().iter().any(|r| r.contains("▸")),
            "row {row}: the cursor is on screen"
        );
    }
}

#[test]
fn the_rainbow_flows_over_time() {
    let mut d = Desk::open(book("rainbow-flow", true), 120, 35);
    d.app.theme = theme::presets()
        .into_iter()
        .find(|t| t.is_rainbow())
        .unwrap();
    let corner = |d: &Desk| d.term.backend().buffer()[(0, 0)].fg;
    d.draw();
    let before = corner(&d);
    // A quarter of a cycle later the same cell is a different colour.
    std::thread::sleep(std::time::Duration::from_secs_f32(ui::RAINBOW_CYCLE / 4.0));
    d.draw();
    assert_ne!(corner(&d), before, "the border's colour moved");
    // And the phase always stays on the wheel.
    let p = ui::rainbow_phase();
    assert!((0.0..360.0).contains(&p));
}

// ---- help -------------------------------------------------------------------

/// The topic the help is open on, by id; None if it isn't open.
fn help_topic(d: &Desk) -> Option<&'static str> {
    match &d.app.overlay {
        Overlay::Help { sel, .. } => Some(crate::help::TOPICS[*sel].id),
        _ => None,
    }
}

fn reading(d: &Desk) -> bool {
    matches!(d.app.overlay, Overlay::Help { reading: true, .. })
}

#[test]
fn the_menu_has_a_help_row_that_opens_it() {
    let mut d = Desk::open(book("help-menu", true), 120, 35);
    d.key(KeyCode::Esc);
    // Just above Quit, at the bottom: Help & about, then Help first in it.
    for _ in 0..2 {
        d.key(KeyCode::Up); // round from the top: Quit, Help & about
    }
    assert!(d.shows("▸ Help & about"));
    d.key(KeyCode::Enter);
    assert!(d.shows("▸ Help…"), "the menu offers it");
    d.key(KeyCode::Enter);
    assert_eq!(
        help_topic(&d),
        Some("outline"),
        "the topic for the pane it was opened from"
    );
    assert!(d.shows("HELP"));
    // `?` from the menu itself, too.
    d.key(KeyCode::Esc);
    d.key(KeyCode::Esc);
    assert!(d.menu_open());
    d.key(KeyCode::Char('?'));
    assert!(help_topic(&d).is_some());
}

#[test]
fn question_mark_in_the_outline_opens_the_help_on_the_outline() {
    let mut d = Desk::open(book("help-q", true), 120, 35);
    assert_eq!(d.app.focus, Focus::Tree);
    assert!(d.status().contains("F1 help"), "{}", d.status());
    d.key(KeyCode::Char('?'));
    assert_eq!(help_topic(&d), Some("outline"));
    assert!(d.shows("The outline"));
    d.key(KeyCode::Esc);
    assert_eq!(d.app.overlay, Overlay::None, "Esc closes it");
    assert_eq!(d.app.focus, Focus::Tree);
}

#[test]
fn question_mark_on_the_page_is_typed() {
    let mut d = Desk::open(book("help-type", true), 140, 42);
    d.key(KeyCode::Tab);
    // `?` can't be the help here, so the status bar names F1 where it fits.
    assert!(d.status().contains("F1 help"), "{}", d.status());
    d.typed("Who?");
    assert_eq!(d.app.overlay, Overlay::None);
    assert!(scene_text(&d).contains("Who?"), "{}", scene_text(&d));
}

#[test]
fn f1_opens_the_help_from_anywhere_and_closes_it_again() {
    let mut d = Desk::open(book("help-f1", true), 120, 35);
    d.key(KeyCode::F(1));
    assert_eq!(help_topic(&d), Some("outline"));
    d.key(KeyCode::F(1));
    assert_eq!(d.app.overlay, Overlay::None, "F1 again closes it");
    d.key(KeyCode::Tab);
    d.key(KeyCode::F(1));
    assert_eq!(help_topic(&d), Some("writing"));
    assert!(!d.menu_open(), "F1 isn't the menu any more");
    d.key(KeyCode::Esc);
    // Over a dialog: the help, then the dialog again.
    d.app.open_export();
    d.draw();
    d.key(KeyCode::F(1));
    assert_eq!(help_topic(&d), Some("compile"));
    assert!(d.shows("William Shunn"));
    d.key(KeyCode::Esc);
    assert!(
        matches!(d.app.overlay, Overlay::Export { .. }),
        "closing the help goes back to the dialog"
    );
}

/// A desk with music on (nothing polled) and the keys' commands caught.
fn music_desk(tag: &str) -> (Desk, std::sync::mpsc::Receiver<music::Cmd>) {
    music_desk_at(book(tag, true))
}

fn music_desk_at(root: PathBuf) -> (Desk, std::sync::mpsc::Receiver<music::Cmd>) {
    let setup = Setup {
        music: music::Config {
            enabled: true,
            ..music::Config::default()
        },
        theme: theme::default_theme(),
        settings: Settings::default(),
        background: false,
    };
    let mut app = App::with(Project::load(&root).unwrap(), setup).unwrap();
    let rx = app.music.catch_commands();
    let mut d = Desk {
        app,
        term: Terminal::new(TestBackend::new(140, 42)).unwrap(),
        armed: false,
        left: false,
        root,
    };
    d.draw();
    (d, rx)
}

fn focus_on(d: &mut Desk, pane: Focus) {
    for _ in 0..6 {
        if d.app.focus == pane {
            return;
        }
        d.key(KeyCode::Tab);
    }
    panic!("Tab never reached {pane:?}");
}

#[test]
fn each_place_opens_the_help_on_its_own_topic() {
    let open = |d: &mut Desk| {
        d.key(KeyCode::F(1));
        let id = help_topic(d);
        d.key(KeyCode::F(1));
        id
    };
    let (root, _, _) = conflicted("help-where");
    let mut d = Desk::open(root, 140, 42);
    assert_eq!(open(&mut d), Some("outline"));
    d.key(KeyCode::Tab);
    assert_eq!(open(&mut d), Some("writing"));
    d.ctrl('d');
    assert_eq!(open(&mut d), Some("focus"));
    d.ctrl('d');
    focus_on(&mut d, Focus::Clearing);
    assert!(d.status().contains("F1 help"), "{}", d.status());
    assert_eq!(open(&mut d), Some("pomodoro"));
    d.key(KeyCode::Right);
    assert_eq!(d.app.pane_mode, scene::Mode::Visualizer);
    d.key(KeyCode::Char('?'));
    assert_eq!(help_topic(&d), Some("visualizer"));
    d.key(KeyCode::Esc);
    d.key(KeyCode::Left);

    // A scene beside, and settling conflicts.
    d.app.open_beside_picker();
    d.draw();
    d.key(KeyCode::Enter);
    assert!(d.app.beside.is_some(), "{}", d.app.msg);
    focus_on(&mut d, Focus::Beside);
    assert_eq!(open(&mut d), Some("beside"));
    d.app.open_conflicts();
    d.draw();
    assert_eq!(open(&mut d), Some("sync"));

    let mut d = with_wren("help-note");
    focus_on(&mut d, Focus::Codex);
    d.key(KeyCode::Char('?'));
    assert_eq!(help_topic(&d), Some("notebook"));

    let (mut d, _rx) = music_desk("help-music");
    focus_on(&mut d, Focus::Music);
    assert!(d.status().contains("F1 help"), "{}", d.status());
    d.key(KeyCode::Char('?'));
    assert_eq!(help_topic(&d), Some("music"));
}

#[test]
fn typing_searches_every_topic_and_enter_opens_the_first() {
    let mut d = Desk::open(book("help-search", true), 120, 35);
    d.key(KeyCode::F(1));
    assert!(d.shows("The corkboard"), "every topic listed");
    d.typed("shunn");
    assert!(d.shows("search shunn"));
    assert!(d.shows("Compile: the manuscript"));
    assert!(!d.shows("The corkboard"), "topics that don't mention it go");
    assert_eq!(help_topic(&d), Some("compile"));
    // Backspace edits the search.
    d.key(KeyCode::Backspace);
    assert!(d.shows("search shun"));
    d.typed("n");
    d.key(KeyCode::Enter);
    assert!(reading(&d));
    assert!(d.shows("William Shunn"));
    // Esc clears the search first, then closes.
    d.key(KeyCode::Esc);
    assert!(matches!(&d.app.overlay, Overlay::Help { query, .. } if query.is_empty()));
    assert!(d.shows("The corkboard"));
    d.key(KeyCode::Esc);
    assert_eq!(d.app.overlay, Overlay::None);
    // Nothing found says so, and Enter does nothing.
    d.key(KeyCode::F(1));
    d.typed("zzqqxx");
    assert!(d.shows("no topic matches"));
    d.key(KeyCode::Enter);
    assert!(!reading(&d));
}

#[test]
fn find_anything_reaches_every_topic_but_actions_come_first() {
    let mut d = Desk::open(book("help-palette", true), 120, 35);
    let empty = palette::filter(&palette::entries(&d.app), "");
    assert!(
        empty.iter().any(|e| e.action == palette::Action::Help)
            && !empty
                .iter()
                .any(|e| matches!(e.action, palette::Action::HelpTopic(_))),
        "an empty search lists Help, not every topic"
    );
    d.ctrl('k');
    d.typed("sprint");
    d.key(KeyCode::Enter);
    assert!(
        matches!(d.app.overlay, Overlay::Sprint { .. }),
        "\"sprint\" starts one: {:?}",
        d.app.overlay
    );
    d.key(KeyCode::Esc);
    d.ctrl('k');
    d.typed("help sprint");
    d.key(KeyCode::Enter);
    assert_eq!(help_topic(&d), Some("sprints"));
    assert!(reading(&d), "a topic chosen by name opens to read");
    d.key(KeyCode::Esc);
    d.ctrl('k');
    d.typed("help");
    d.key(KeyCode::Enter);
    assert_eq!(
        help_topic(&d),
        Some("outline"),
        "Help on its own: where you are"
    );
}

/// The last line of a topic's words, as the article sets it.
fn last_words(id: &str, width: usize) -> String {
    let t = theme::default_theme();
    let body = crate::help::TOPICS[crate::help::index(id)].body;
    let lines = crate::app::overlays::help_lay_out(body, width, &t);
    let last = lines.iter().rev().find(|l| l.width() > 0).unwrap();
    last.spans
        .iter()
        .map(|s| s.content.as_ref())
        .collect::<String>()
        .trim()
        .to_string()
}

#[test]
fn the_longest_article_pages_down_to_its_last_line() {
    let longest = crate::help::TOPICS
        .iter()
        .max_by_key(|t| t.body.len())
        .unwrap();
    let mut d = Desk::open(book("help-long", true), 80, 24);
    d.app.open_help(Some(longest.id));
    d.draw();
    assert!(reading(&d));
    // The article's column at 80 wide: the box, the list, the margins.
    let width = (80 - 4 - 2) - 30 - 4;
    let end = last_words(longest.id, width);
    assert!(!d.shows(&end), "{end:?} starts below the fold");
    assert!(d.shows("↓ more"));
    for _ in 0..200 {
        if !d.shows("↓ more") {
            break;
        }
        d.key(KeyCode::PageDown);
    }
    assert!(d.shows(&end), "PgDn reaches {end:?}");
    assert!(!d.shows("↓ more"));
    d.key(KeyCode::PageDown);
    assert!(d.shows(&end), "and stops there");
    d.key(KeyCode::Home);
    assert!(!d.shows(&end));
    // The wheel reads on too, wherever the pointer is.
    d.app.on_scroll(40, 10, true);
    d.draw();
    assert!(matches!(d.app.overlay, Overlay::Help { scroll: 3, .. }));
    d.app.on_scroll(40, 10, false);
    d.draw();
    assert!(matches!(d.app.overlay, Overlay::Help { scroll: 0, .. }));
    d.key(KeyCode::End);
    assert!(d.shows(&end));
    d.key(KeyCode::PageUp);
    assert!(!d.shows(&end), "PgUp comes back");
}

#[test]
fn every_topic_fits_and_scrolls_at_80x24_and_120x35() {
    // Set at any width, no line is wider than the column it's set in.
    let t = theme::default_theme();
    for topic in crate::help::TOPICS {
        for width in 12..=120 {
            for line in crate::app::overlays::help_lay_out(topic.body, width, &t) {
                assert!(line.width() <= width, "{} at {width}: {line:?}", topic.id);
            }
        }
    }
    // And every word is there, whole: lines break between words. (Sorted,
    // since a table's key and its words are side by side.)
    for topic in crate::help::TOPICS {
        let words = |text: &str| -> Vec<String> {
            text.split_whitespace()
                .filter(|w| *w != "•")
                .map(String::from)
                .collect()
        };
        let runs = |r: &[crate::help::Run]| r.iter().map(|r| r.text.as_str()).collect::<String>();
        let mut want = Vec::new();
        for b in crate::help::parse(topic.body) {
            use crate::help::Block as B;
            match b {
                B::Heading(_, r) | B::Paragraph(r) | B::Bullet(r) => want.extend(words(&runs(&r))),
                B::Row { head: true, .. } => {}
                B::Row { key, text, .. } => {
                    want.extend(words(&runs(&key)));
                    want.extend(words(&runs(&text)));
                }
            }
        }
        let mut set: Vec<String> = crate::app::overlays::help_lay_out(topic.body, 60, &t)
            .iter()
            .flat_map(|l| {
                words(
                    &l.spans
                        .iter()
                        .map(|s| s.content.as_ref())
                        .collect::<String>(),
                )
            })
            .collect();
        set.sort();
        want.sort();
        assert_eq!(set, want, "{}", topic.id);
    }
    // Drawn, top and bottom, side by side and one at a time, nothing breaks
    // and the box's right edge is never written over.
    for (w, h) in [(80, 24), (120, 35), (60, 20)] {
        let mut d = Desk::open(book(&format!("help-fit{w}"), true), w, h);
        for topic in crate::help::TOPICS {
            d.app.open_help(Some(topic.id));
            d.draw();
            let right = d.rows()[3].chars().rev().nth(2).unwrap();
            assert_eq!(right, '│', "{} at {w}x{h}", topic.id);
            d.key(KeyCode::End);
            assert!(
                !d.shows("↓ more"),
                "{} at {w}x{h}: End is the end",
                topic.id
            );
            let last = d.rows()[h as usize - 4].clone();
            assert!(
                last.trim_end().ends_with("│ │"),
                "{} at {w}x{h}: {last}",
                topic.id
            );
            d.key(KeyCode::F(1));
        }
    }
}

#[test]
fn every_palette_action_is_explained_in_the_help() {
    let words: String = crate::help::TOPICS
        .iter()
        .map(|t| format!("{}\n{}", t.name, t.body))
        .collect::<Vec<_>>()
        .join("\n")
        .to_lowercase()
        .replace(['`', '*'], "");
    // An entry's name without what it says about itself: "Delete (to the
    // trash)" is "delete", "Turn spellcheck off" is "spellcheck".
    let name = |label: &str| {
        let mut n = label.to_lowercase();
        for cut in [" (", " — ", ": "] {
            if let Some(i) = n.find(cut) {
                n.truncate(i);
            }
        }
        let n = n.trim_end_matches('…');
        let n = n.strip_prefix("turn ").unwrap_or(n);
        let n = n
            .strip_suffix(" off")
            .or(n.strip_suffix(" on"))
            .unwrap_or(n);
        n.to_string()
    };
    // Every row, with everything that changes a row's name both ways.
    let (root, _, _) = conflicted("help-coverage");
    let mut d = Desk::open(root, 120, 35);
    let mut missing = Vec::new();
    for on in [false, true] {
        d.app.focus_mode = on;
        d.app.echo_on = on;
        d.app.spell_on = on;
        d.app.icons_on = on;
        d.app.typewriter = on;
        d.app.history_in_book = on;
        d.app.music.enabled = on;
        for e in palette::entries(&d.app) {
            use palette::Action as A;
            if matches!(
                e.action,
                A::Open(_) | A::Theme(_) | A::Beside(_) | A::HelpTopic(_)
            ) {
                continue;
            }
            if !words.contains(&name(&e.label)) {
                missing.push(e.label);
            }
        }
    }
    assert!(missing.is_empty(), "the help never names: {missing:?}");
}

/// A key as "Every key" writes it — `Ctrl-K`, `Alt-↑`, `Shift-Tab`, `PgDn`,
/// `Space`, `F7`, `?` — as the terminal sends it.
fn key_named(name: &str) -> KeyEvent {
    let mut mods = KeyModifiers::NONE;
    let mut rest = name;
    loop {
        if let Some(r) = rest.strip_prefix("Ctrl-") {
            mods |= KeyModifiers::CONTROL;
            rest = r;
        } else if let Some(r) = rest.strip_prefix("Alt-") {
            mods |= KeyModifiers::ALT;
            rest = r;
        } else if let Some(r) = rest.strip_prefix("Shift-") {
            mods |= KeyModifiers::SHIFT;
            rest = r;
        } else {
            break;
        }
    }
    let code = match rest {
        "Esc" => KeyCode::Esc,
        "Enter" => KeyCode::Enter,
        "Tab" if mods.contains(KeyModifiers::SHIFT) => KeyCode::BackTab,
        "Tab" => KeyCode::Tab,
        "Space" => KeyCode::Char(' '),
        "Home" => KeyCode::Home,
        "End" => KeyCode::End,
        "PgUp" => KeyCode::PageUp,
        "PgDn" => KeyCode::PageDown,
        "Backspace" => KeyCode::Backspace,
        "Delete" => KeyCode::Delete,
        "↑" => KeyCode::Up,
        "↓" => KeyCode::Down,
        "←" => KeyCode::Left,
        "→" => KeyCode::Right,
        f if f.len() > 1 && f.starts_with('F') => KeyCode::F(f[1..].parse().unwrap()),
        c if c.chars().count() == 1 => {
            let c = c.chars().next().unwrap();
            // Ctrl-K is sent as a small k.
            KeyCode::Char(if mods.is_empty() {
                c
            } else {
                c.to_ascii_lowercase()
            })
        }
        other => panic!("\"Every key\" has a key this test can't press: {other:?}"),
    };
    KeyEvent::new(code, mods)
}

/// Everything a key could have changed that a writer would notice.
fn noticed(d: &Desk) -> String {
    let e = &d.app.editor;
    format!(
        "{:?}|{:?}|{:?}|{}|{},{},{}|{}|{}|{:?}|{:?}|{:?}|{:?}",
        d.rows(),
        d.app.overlay,
        d.app.focus,
        d.app.msg,
        e.cy,
        e.cx,
        e.scroll,
        d.left,
        d.app.sel,
        d.app.pane_mode,
        d.app
            .project
            .nodes
            .iter()
            .map(|n| &n.path)
            .collect::<Vec<_>>(),
        d.app.codex,
        d.app.beside,
    )
}

/// Every key "Every key" lists, by its section: what to press first so that
/// pressing it has something to do. Kept by hand, and checked against the
/// help both ways, so neither can change without the other.
const EVERY_KEY: &[(&str, &str, &[&str])] = &[
    ("At the desk", "Esc", &[]),
    ("At the desk", "F1", &[]),
    ("At the desk", "F10", &[]),
    ("At the desk", "?", &[]),
    ("At the desk", "Ctrl-K", &[]),
    ("At the desk", "Tab", &[]),
    ("At the desk", "Shift-Tab", &[]),
    ("At the desk", "Ctrl-S", &[]),
    ("At the desk", "Ctrl-Q", &[]),
    ("At the desk", "Ctrl-Z", &["n", "Enter"]),
    ("At the desk", "Ctrl-Y", &["n", "Enter", "Ctrl-Z"]),
    ("At the desk", "Ctrl-F", &["Tab"]),
    ("At the desk", "Ctrl-D", &[]),
    ("At the desk", "Ctrl-T", &[]),
    ("At the desk", "Ctrl-O", &["Tab"]),
    ("At the desk", "Ctrl-V", &["Tab"]),
    ("At the desk", "Ctrl-A", &["Tab"]),
    ("At the desk", "Ctrl-B", &["Tab"]),
    ("At the desk", "Ctrl-I", &["Tab"]),
    ("At the desk", "Alt-↑", &["n", "Enter"]),
    ("At the desk", "Alt-↓", &[]),
    ("At the desk", "F2", &[]),
    ("At the desk", "F3", &["F2"]),
    ("At the desk", "F4", &[]),
    ("At the desk", "F5", &[]),
    ("At the desk", "F6", &[]),
    ("At the desk", "F7", &[]),
    ("At the desk", "F8", &[]),
    ("At the desk", "F9", &[]),
    ("The outline", "↑", &[]),
    ("The outline", "↓", &["↑"]),
    ("The outline", "j", &["↑"]),
    ("The outline", "k", &[]),
    ("The outline", "→", &["↑", "←"]),
    ("The outline", "l", &["↑", "←"]),
    ("The outline", "←", &["↑"]),
    ("The outline", "h", &["↑"]),
    ("The outline", "Enter", &["↑"]),
    ("The outline", "Space", &["↑"]),
    ("The outline", "n", &[]),
    ("The outline", "c", &[]),
    ("The outline", "p", &[]),
    ("The outline", "N", &[]),
    ("The outline", "r", &[]),
    ("The outline", "d", &[]),
    ("The outline", "Delete", &[]),
    ("The outline", "u", &[]),
    ("The outline", "i", &[]),
    ("The outline", "K", &["n", "Enter"]),
    ("The outline", "J", &[]),
    ("The outline", "H", &[]),
    ("The outline", "b", &[]),
    ("The outline", "v", &["↓"]),
    ("The outline", "f", &[]),
    ("The outline", "/", &[]),
    ("The outline", "t", &[]),
    ("The outline", "q", &[]),
    ("The page", "Alt-B", &[]),
    ("The page", "Alt-F", &["Home"]),
    ("The page", "Alt-D", &["Home"]),
    ("The page", "Home", &[]),
    ("The page", "End", &["Home"]),
    ("The page", "PgUp", &[]),
    ("The page", "PgDn", &["PgUp"]),
    ("The page", "Ctrl-←", &[]),
    ("The page", "Ctrl-→", &["Ctrl-←"]),
    ("The page", "Ctrl-↑", &[]),
    ("The page", "Ctrl-↓", &["Ctrl-↑"]),
    ("The page", "Ctrl-Home", &[]),
    ("The page", "Ctrl-End", &["Ctrl-Home"]),
    ("The page", "Shift-→", &["Home"]),
    ("The page", "Ctrl-Backspace", &[]),
    ("The page", "Ctrl-Delete", &["Home"]),
    ("The page", "Ctrl-C", &[]),
    ("The page", "Ctrl-X", &[]),
    ("The page", "Ctrl-Shift-Z", &["x", "Ctrl-Z"]),
    ("The find bar", "Enter", &[]),
    ("The find bar", "↓", &[]),
    ("The find bar", "↑", &[]),
    ("The find bar", "Ctrl-R", &[]),
    ("The find bar", "Ctrl-W", &[]),
    ("The find bar", "Alt-W", &[]),
    ("The find bar", "Ctrl-E", &[]),
    ("The find bar", "Alt-C", &[]),
    ("The Pomodoro pane", "Enter", &[]),
    ("The Pomodoro pane", "Space", &[]),
    ("The Pomodoro pane", "r", &["Enter"]),
    ("The Pomodoro pane", "←", &[]),
    ("The Pomodoro pane", "→", &[]),
    ("The Pomodoro pane", "h", &[]),
    ("The Pomodoro pane", "l", &[]),
    ("The music pane", "[", &[]),
    ("The music pane", "]", &[]),
    ("The music pane", "←", &[]),
    ("The music pane", "→", &[]),
    ("The music pane", "Space", &[]),
    ("The music pane", "r", &[]),
    ("The music pane", "s", &[]),
    ("The music pane", "+", &[]),
    ("The music pane", "-", &[]),
    ("The music pane", "l", &[]),
    ("The music pane", "Enter", &[]),
    ("A note or scene beside", "↑", &["↓"]),
    ("A note or scene beside", "↓", &[]),
    ("A note or scene beside", "Enter", &[]),
    ("A note or scene beside", "o", &[]),
    ("A note or scene beside", "q", &[]),
    ("A note or scene beside", "Esc", &[]),
    ("Help", "↑", &[]),
    ("Help", "↓", &[]),
    ("Help", "j", &["Enter"]),
    ("Help", "k", &["Enter", "PgDn"]),
    ("Help", "Enter", &[]),
    ("Help", "→", &[]),
    ("Help", "Tab", &[]),
    ("Help", "PgDn", &[]),
    ("Help", "PgUp", &["PgDn"]),
    ("Help", "Space", &["Enter"]),
    ("Help", "Home", &["PgDn"]),
    ("Help", "End", &[]),
    ("Help", "←", &["Enter"]),
    ("Help", "h", &["Enter"]),
    ("Help", "F1", &[]),
];

/// A desk where one section's keys are live: the music caught, the page
/// long enough to page through, a name with a note in two scenes.
fn desk_for(section: &str) -> (Desk, std::sync::mpsc::Receiver<music::Cmd>) {
    let tag = format!("keys-{}", section.replace(' ', "-").to_lowercase());
    let root = book(&tag, true);
    if section == "A note or scene beside" {
        fs::write(
            root.join("characters/wren.md"),
            "---\ntitle: Wren\n---\nA courier.\n",
        )
        .unwrap();
        // Two scenes that name her, so the note lists both.
        let one = first_scene(&root);
        fs::write(&one, "---\ntitle: \"Scene One\"\n---\n\nWren waited.\n").unwrap();
        let two = one.with_file_name("02-Scene-Two.md");
        fs::write(&two, "---\ntitle: \"Scene Two\"\n---\n\nWren again.\n").unwrap();
    }
    let (mut d, rx) = music_desk_at(root);
    let long: String = (1..=80)
        .map(|n| format!("Wren walked on, line {n}.\n\n"))
        .collect();
    match section {
        "At the desk" | "The outline" => {}
        "The page" => {
            d.key(KeyCode::Tab);
            for c in long.chars().take(2000) {
                d.app.editor.insert(c);
            }
            d.draw();
        }
        "The find bar" => {
            d.key(KeyCode::Tab);
            d.typed("the cat and the dog and the end");
            d.key(KeyCode::Home);
            d.ctrl('f');
            d.typed("the");
        }
        "The Pomodoro pane" => focus_on(&mut d, Focus::Clearing),
        "The music pane" => focus_on(&mut d, Focus::Music),
        "A note or scene beside" => {
            d.key(KeyCode::Tab);
            d.key(KeyCode::Right);
            d.ctrl('o');
            assert!(d.app.codex.is_some(), "the note opens");
            focus_on(&mut d, Focus::Codex);
        }
        "Help" => d.key(KeyCode::F(1)),
        other => panic!("no desk for the section {other:?}"),
    }
    (d, rx)
}

#[test]
fn every_key_in_every_key_does_something() {
    let body = crate::help::TOPICS[crate::help::index("keys")].body;
    let documented = crate::help::table_keys(body);
    let listed: Vec<(String, String)> = EVERY_KEY
        .iter()
        .map(|(s, k, _)| (s.to_string(), k.to_string()))
        .collect();
    for key in &documented {
        assert!(
            listed.contains(key),
            "\"Every key\" lists {key:?}; add it here"
        );
    }
    for key in &listed {
        assert!(
            documented.contains(key),
            "{key:?} is here but not in \"Every key\""
        );
    }
    let mut dead = Vec::new();
    for (section, key, first) in EVERY_KEY {
        let (mut d, rx) = desk_for(section);
        for k in *first {
            d.press(key_named(k));
        }
        d.app.msg.clear();
        d.draw();
        while rx.try_recv().is_ok() {}
        let before = noticed(&d);
        d.press(key_named(key));
        if noticed(&d) == before && rx.try_recv().is_err() {
            dead.push(format!("{section}: {key}"));
        }
    }
    assert!(dead.is_empty(), "these keys did nothing: {dead:#?}");
}

#[test]
fn about_says_the_version_and_who_made_it_and_links_to_the_studio() {
    let mut d = Desk::open(book("about", true), 120, 40);
    d.key(KeyCode::Esc);
    d.choose("Help & about");
    d.choose("About Grimoire");
    assert!(matches!(d.app.overlay, Overlay::About));
    assert!(d.shows(&format!("version {}", env!("CARGO_PKG_VERSION"))));
    assert!(d.shows("Catfinity Studios"));
    assert!(d.shows("catfinity.com"));
    // A click on the link, and Enter, both head for the studio's site.
    d.click_on("↗ catfinity.com");
    assert_eq!(d.app.last_opened.as_deref(), Some("https://catfinity.com"));
    d.app.last_opened = None;
    d.key(KeyCode::Enter);
    assert_eq!(d.app.last_opened.as_deref(), Some("https://catfinity.com"));
    d.key(KeyCode::Esc);
    assert!(matches!(d.app.overlay, Overlay::None));
}

#[test]
fn about_introduces_catfinity_and_links_to_it() {
    let mut d = Desk::open(book("about-game", true), 120, 40);
    d.app.open_about();
    d.draw();
    assert!(d.shows("makers of Catfinity, an idle cat RPG"));
    assert!(d.shows("play Catfinity on iPhone & Android"));
    d.click_on("play Catfinity on iPhone");
    assert_eq!(
        d.app.last_opened.as_deref(),
        Some("https://catfinity.com/catfinity/")
    );
    d.app.last_opened = None;
    d.key(KeyCode::Char('c'));
    assert_eq!(
        d.app.last_opened.as_deref(),
        Some("https://catfinity.com/catfinity/")
    );
}

#[test]
fn about_fits_a_short_terminal() {
    let mut d = Desk::open(book("about-short", true), 80, 24);
    d.app.open_about();
    d.draw();
    assert!(d.shows("Catfinity Studios"));
    assert!(d.shows("Esc close"), "the hint row still shows");
}

#[test]
fn about_opens_the_license_which_says_commercial_use_is_fine_with_credit() {
    let mut d = Desk::open(book("license", true), 120, 40);
    d.app.open_about();
    d.draw();
    assert!(d.shows("free for commercial use"));
    d.key(KeyCode::Char('l'));
    assert!(matches!(d.app.overlay, Overlay::Help { .. }));
    assert!(d.shows("commercial work included"));
    assert!(d.shows("Credit is required"));
    // Closing the help brings About back.
    d.key(KeyCode::Esc);
    assert!(matches!(d.app.overlay, Overlay::About));
    // Ctrl-K gets there too.
    d.key(KeyCode::Esc);
    d.app.run_action(crate::palette::Action::License);
    d.draw();
    assert!(d.shows("Credit is required"));
}

#[test]
fn donate_says_it_is_never_required_and_links_to_kofi() {
    let mut d = Desk::open(book("donate", true), 120, 40);
    d.key(KeyCode::Esc);
    d.choose("Help & about");
    d.choose("Donate…");
    assert!(matches!(d.app.overlay, Overlay::Donate));
    assert!(d.shows("never"));
    assert!(d.shows("required"));
    assert!(d.shows("appreciated"));
    assert!(d.shows("ko-fi.com/F2F21E0DK0"));
    d.click_on("ko-fi.com/F2F21E0DK0");
    assert_eq!(
        d.app.last_opened.as_deref(),
        Some("https://ko-fi.com/F2F21E0DK0")
    );
    // From About, `d` gets here too.
    d.key(KeyCode::Esc);
    d.app.open_about();
    d.draw();
    d.key(KeyCode::Char('d'));
    assert!(matches!(d.app.overlay, Overlay::Donate));
}

// ---- more than one book --------------------------------------------------

#[test]
fn a_new_book_from_the_menu_saves_this_one_and_opens_the_new_one() {
    let first = book("book-first", true);
    let scene = first_scene(&first);
    let state = first.with_extension("state.toml");
    let name = format!("grimoire-ui-book-second-{}", std::process::id());
    let second = first.parent().unwrap().join(&name);
    let _ = fs::remove_dir_all(&second);
    let mut d = Desk::open(first.clone(), 120, 35);
    d.app.state_file = Some(state.clone());
    d.key(KeyCode::Tab);
    d.typed("Words from the first book");
    d.key(KeyCode::Esc);
    d.choose("Start a new book…");
    assert!(d.shows("START A NEW BOOK"));
    // Typing is typing here: ? and q are letters.
    d.typed("?q");
    assert!(matches!(d.app.overlay, Overlay::NewBook { .. }));
    d.key(KeyCode::Backspace);
    d.key(KeyCode::Backspace);
    d.typed(&name);
    assert!(d.shows("It'll live in"), "says where before it makes it");
    d.key(KeyCode::Enter);

    assert_eq!(d.app.project.root, fs::canonicalize(&second).unwrap());
    assert!(second.join("manuscript").is_dir());
    assert!(d.said().contains("is ready"), "{}", d.screen());
    assert!(
        fs::read_to_string(&scene)
            .unwrap()
            .contains("Words from the first book"),
        "the first book was saved before it was put away"
    );
    let remembered = fs::read_to_string(&state).unwrap();
    assert!(remembered.starts_with(&format!("last = \"{}\"", d.app.project.root.display())));

    // And back again, from Open another book.
    d.key(KeyCode::Esc);
    d.choose("Open another book…");
    assert!(d.shows("OPEN ANOTHER BOOK"));
    d.key(KeyCode::Enter);
    assert_eq!(d.app.project.root, fs::canonicalize(&first).unwrap());
    assert!(d.said().contains("opened"), "{}", d.screen());
    let _ = fs::remove_dir_all(&second);
    let _ = fs::remove_file(&state);
}

#[test]
fn a_new_book_never_lands_in_a_folder_with_other_things_in_it() {
    let first = book("book-taken", true);
    let name = format!("grimoire-ui-taken-folder-{}", std::process::id());
    let taken = first.parent().unwrap().join(&name);
    fs::create_dir_all(&taken).unwrap();
    fs::write(taken.join("shopping.txt"), "eggs").unwrap();
    let mut d = Desk::open(first.clone(), 120, 35);
    d.app.run_action(palette::Action::NewBook);
    d.typed(&name);
    assert!(d.shows("with other things in it"), "{}", d.screen());
    d.key(KeyCode::Enter);
    assert_eq!(d.app.project.root, first, "still the same book");
    assert!(!taken.join("manuscript").exists());
    let _ = fs::remove_dir_all(&taken);
}

#[test]
fn a_draft_brought_in_becomes_a_book_split_at_its_chapters() {
    let first = book("draft-home", true);
    // Include a full path longer than the 120-character book title field.
    let dir = first.with_file_name("drafts".repeat(20));
    fs::create_dir_all(&dir).unwrap();
    let file = dir.join("Wolf Winter.md");
    fs::write(
        &file,
        "Wolf Winter\nby Sam\n\n# Chapter One\n\nThe snow came early.\n\n***\n\nNobody left the valley.\n\n# Chapter Two\n\nThaw.\n\nTHE END\n",
    )
    .unwrap();
    let mut d = Desk::open(first.clone(), 120, 35);
    d.app.run_action(palette::Action::BringInDraft);
    d.draw();
    assert!(d.shows("BRING IN A DRAFT"));
    // Dropped into the terminal: quoted, spaces and all.
    d.typed(&format!("'{}'", file.display()));
    assert!(
        d.shows("bring it in as a new book"),
        "{}",
        d.rows().join("\n")
    );
    d.key(KeyCode::Enter);

    let root = d.app.project.root.clone();
    assert_ne!(root, fs::canonicalize(&first).unwrap(), "{}", d.status());
    assert_eq!(d.app.project.meta.title, "Wolf Winter");
    assert!(
        d.said().contains("brought in Wolf Winter"),
        "{}",
        d.screen()
    );
    assert!(d.said().contains("2 chapters, 3 scenes"), "{}", d.screen());
    let scenes: Vec<String> = d
        .app
        .project
        .nodes
        .iter()
        .filter(|n| n.kind == grimoire_core::project::Kind::Scene && n.in_manuscript)
        .map(|n| n.body.trim().to_string())
        .collect();
    assert_eq!(
        scenes,
        ["The snow came early.", "Nobody left the valley.", "Thaw."]
    );
    let notes = fs::read_dir(root.join("notes"))
        .unwrap()
        .map(|e| fs::read_to_string(e.unwrap().path()).unwrap())
        .collect::<String>();
    assert!(notes.contains("by Sam"), "the title page is kept, in Notes");
    let _ = fs::remove_dir_all(&root);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn start_a_new_book_also_takes_a_draft() {
    let first = book("draft-new", true);
    let file = first.with_extension("draft.txt");
    fs::write(&file, "CHAPTER ONE\n\nIt began with a letter.\n").unwrap();
    let mut d = Desk::open(first.clone(), 120, 35);
    d.app.run_action(palette::Action::NewBook);
    d.typed(&file.display().to_string());
    assert!(d.shows("bring it in as a new book"));
    d.key(KeyCode::Enter);
    assert!(
        d.said().contains("1 chapter, 1 scene, 5 words"),
        "{}",
        d.screen()
    );
    let root = d.app.project.root.clone();
    let _ = fs::remove_dir_all(&root);
    let _ = fs::remove_file(&file);
}

#[test]
fn progress_shows_the_weeks_and_the_pace_and_a_click_on_the_count_opens_it() {
    let root = book("progress", true);
    let today = chrono::Local::now().date_naive();
    for (back, written) in [(20i64, 900i64), (13, 1200), (6, 600)] {
        grimoire_core::days::record(
            &root,
            grimoire_core::days::Day {
                date: today - chrono::Duration::days(back),
                total: 5000,
                written,
            },
        )
        .unwrap();
    }
    let mut d = Desk::open(root.clone(), 120, 40);
    d.key(KeyCode::Esc);
    d.choose("Writing tools");
    d.choose("Progress…");
    assert!(d.shows("PROGRESS"), "{}", d.rows().join("\n"));
    assert!(d.shows("Each week"));
    assert!(d.shows("this week"));
    assert!(
        d.shows("words a week"),
        "a pace from the weeks before this one"
    );
    assert!(!d.shows("streak"));
    d.key(KeyCode::Esc);
    assert_eq!(d.app.overlay, Overlay::None);

    // Writing is written down, for next time.
    d.key(KeyCode::Tab);
    d.typed("Seven new words for the record today.");
    d.app.note_day(true);
    let record = grimoire_core::days::read(&root);
    let last = record.last().unwrap();
    assert_eq!(last.date, today);
    assert!(last.written >= 7, "{last:?}");

    // The count at the bottom left is a way in.
    d.key(KeyCode::Esc);
    d.key(KeyCode::Esc);
    let bottom = d.app.screen.1 - 1;
    d.click(3, bottom);
    assert_eq!(d.app.overlay, Overlay::Progress);
}

#[test]
fn tab_picks_a_short_story_and_it_starts_with_three_chapters() {
    let first = book("shape-home", true);
    let name = format!("grimoire-ui-shape-{}", std::process::id());
    let story = first.parent().unwrap().join(&name);
    let _ = fs::remove_dir_all(&story);
    let mut d = Desk::open(first.clone(), 120, 35);
    d.app.run_action(palette::Action::NewBook);
    d.draw();
    assert!(d.shows("● Novel"));
    d.key(KeyCode::Tab);
    assert!(d.shows("● Short story"), "{}", d.rows().join("\n"));
    assert!(d.shows("a beginning, a middle and an end"));
    d.typed(&name);
    d.key(KeyCode::Enter);
    assert!(d.said().contains("(short story)"), "{}", d.screen());
    let p = &d.app.project;
    let top: Vec<String> = fs::read_dir(story.join("manuscript"))
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().to_string())
        .collect();
    assert_eq!(top.len(), 3, "three chapters, no parts: {top:?}");
    assert!(top.iter().all(|n| n.contains("Chapter")), "{top:?}");
    let scenes = p
        .nodes
        .iter()
        .filter(|n| n.kind == grimoire_core::project::Kind::Scene && n.in_manuscript)
        .count();
    assert_eq!(scenes, 9);
    assert_eq!(p.meta.target_words, 5_000);
    let _ = fs::remove_dir_all(&story);
}

/// Tick the reading until `done` holds, or give up.
fn until(d: &mut Desk, done: impl Fn(&Desk) -> bool) -> bool {
    for _ in 0..200 {
        d.app.tick_reading();
        d.draw();
        if done(d) {
            return true;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    false
}

#[test]
fn read_aloud_highlights_each_sentence_and_the_keys_skip_pause_and_stop() {
    let root = book("read-aloud", true);
    fs::write(
        first_scene(&root),
        "---\ntitle: \"Scene One\"\nstatus: draft\n---\n\nThe rain had stopped. Oren was late.\n\nShe waited.\n",
    )
    .unwrap();
    let mut d = Desk::open(root, 120, 35);
    d.key(KeyCode::Tab);
    d.key(KeyCode::Esc);
    d.choose("Writing tools");
    d.choose("Read aloud");
    assert_eq!(d.app.overlay, Overlay::Reading);
    assert!(d.shows("reading aloud"), "{}", d.status());
    assert!(d.shows("sentence 1 of 3"), "{}", d.status());
    assert_eq!(
        d.app.editor.selected_text().as_deref(),
        Some("The rain had stopped.")
    );
    d.key(KeyCode::Right);
    assert!(until(&mut d, |d| d.app.editor.selected_text().as_deref()
        == Some("Oren was late.")));
    d.key(KeyCode::Char(' '));
    assert!(d.status().contains("paused"), "{}", d.status());
    d.key(KeyCode::Char(' '));
    d.key(KeyCode::Right);
    assert!(until(&mut d, |d| d.app.editor.selected_text().as_deref()
        == Some("She waited.")));
    // Past the last sentence: the end of the scene.
    d.key(KeyCode::Right);
    assert!(until(&mut d, |d| d.app.reading.is_none()));
    assert!(d.status().contains("end of the scene"), "{}", d.status());
    assert!(!d.app.editor.has_selection());
    assert_eq!(d.app.overlay, Overlay::None);

    // Esc stops it anywhere.
    d.app.run_action(palette::Action::ReadAloud);
    d.draw();
    d.key(KeyCode::Esc);
    assert!(d.app.reading.is_none());
    assert!(d.status().contains("stopped reading"));
}

#[test]
fn the_reading_voice_is_picked_in_settings() {
    let mut d = Desk::open(book("voices", true), 120, 35);
    d.key(KeyCode::Esc);
    d.choose("Settings");
    d.choose("Reading voice…");
    assert!(d.shows("READING VOICE"));
    assert!(d.shows("▸ Automatic") && d.shows("the most natural one here"));
    d.key(KeyCode::Down);
    d.key(KeyCode::Enter);
    assert!(
        d.status().contains("Read aloud will use Silent"),
        "{}",
        d.status()
    );
}

#[test]
fn goals_start_from_a_month_of_drafting_and_save_to_novel_toml() {
    let today = chrono::Local::now().date_naive();
    let root = book("goals", true);
    let mut d = Desk::open(root.clone(), 120, 35);
    d.key(KeyCode::Esc);
    d.choose("This book");
    d.choose("Goals…");
    assert!(d.shows("GOALS"));
    assert!(d.shows("a month of drafting"));
    assert!(!d.shows("NaNo"));
    // Up from the first row is the last: what to start from.
    d.keys(&[KeyCode::Up, KeyCode::Left]);
    assert!(d.shows("50,000"), "{}", d.rows().join("\n"));
    assert!(d.shows("1,667"), "{}", d.rows().join("\n"));
    d.key(KeyCode::Enter);
    assert_eq!(d.app.overlay, Overlay::None);
    assert!(d.status().contains("goals saved"), "{}", d.status());
    let last = today + chrono::Duration::days(29);
    let meta = &d.app.project.meta;
    assert_eq!((meta.target_words, meta.daily_target), (50_000, 1_667));
    assert_eq!(meta.finish_by, Some(last), "thirty days, today the first");
    let toml = fs::read_to_string(root.join("novel.toml")).unwrap();
    assert!(toml.contains("target_words = 50000"), "{toml}");
    assert!(toml.contains("daily_target = 1667"), "{toml}");
    assert!(toml.contains(&format!("finish_by = \"{last}\"")), "{toml}");
    assert!(
        toml.contains("part_label"),
        "everything else is kept: {toml}"
    );

    // Typed by hand: the first digit takes the place of what was there, and
    // the commas look after themselves.
    d.app.run_action(palette::Action::Goals);
    d.draw();
    d.typed("52000");
    assert!(d.shows("52,000"), "{}", d.rows().join("\n"));
    d.keys(&[
        KeyCode::Left,
        KeyCode::Left,
        KeyCode::Left,
        KeyCode::Backspace,
    ]);
    d.typed("5");
    d.key(KeyCode::Enter);
    assert_eq!(d.app.project.meta.target_words, 55_000);

    // Esc leaves them as they were, empty box or not.
    d.app.run_action(palette::Action::Goals);
    for _ in 0..6 {
        d.key(KeyCode::Backspace);
    }
    d.key(KeyCode::Esc);
    assert_eq!(d.app.overlay, Overlay::None);
    assert_eq!(d.app.project.meta.target_words, 55_000);

    // And no number at all is said, not saved.
    d.app.run_action(palette::Action::Goals);
    d.draw();
    d.typed("0");
    d.key(KeyCode::Enter);
    assert!(d.said().contains("a goal needs a number above zero"));
    assert_eq!(d.app.project.meta.target_words, 55_000);
}

#[test]
fn a_date_to_be_done_by_says_what_that_makes_a_day() {
    let today = chrono::Local::now().date_naive();
    let root = book("goal-date", true);
    let mut d = Desk::open(root.clone(), 120, 35);
    let left = d.app.project.meta.target_words - d.app.project.total_words();
    d.app.run_action(palette::Action::Goals);
    d.draw();
    // The mouse picks the row, the keys fill it in.
    d.click_on("no date");
    d.typed("10 day");
    assert!(d.said().contains("isn't a date yet") || d.said().contains("words a day"));
    d.typed("s");
    let a_day = left.div_ceil(11);
    let share = crate::text::thousands(a_day);
    assert!(
        d.said().contains(&format!("that's {share} words a day")),
        "{}",
        d.rows().join("\n")
    );
    d.key(KeyCode::Enter);
    let meta = &d.app.project.meta;
    let date = today + chrono::Duration::days(10);
    assert_eq!((meta.daily_target, meta.finish_by), (a_day, Some(date)));

    // The page says the same thing, and the box shows the date again.
    d.app.run_action(palette::Action::Progress);
    d.draw();
    assert!(
        d.said()
            .contains(&format!("{share} words a day gets you there by")),
        "{}",
        d.rows().join("\n")
    );
    d.key(KeyCode::Char('g'));
    assert!(d.shows(&date.format("%B %-d").to_string()));

    // Words that aren't a date stay in the box, and nothing is saved.
    d.click_on("Done by");
    for _ in 0..20 {
        d.key(KeyCode::Backspace);
    }
    d.typed("when it's done");
    d.key(KeyCode::Enter);
    assert!(matches!(d.app.overlay, Overlay::Goals { .. }));
    assert!(d.said().contains("isn't a date yet"), "{}", d.said());
    assert_eq!(d.app.project.meta.finish_by, Some(date));

    // Emptied, the date goes and the numbers stay.
    for _ in 0..20 {
        d.key(KeyCode::Backspace);
    }
    d.key(KeyCode::Enter);
    let meta = &d.app.project.meta;
    assert_eq!((meta.daily_target, meta.finish_by), (a_day, None));
}

#[test]
fn the_goals_to_start_from_are_one_click_away() {
    let mut d = Desk::open(book("goals-mouse", true), 80, 24);
    d.app.run_action(palette::Action::Goals);
    d.draw();
    d.click_on("a short story");
    assert!(d.shows("5,000"), "{}", d.rows().join("\n"));
    d.click_on("keep them");
    assert_eq!(d.app.overlay, Overlay::None);
    let meta = &d.app.project.meta;
    assert_eq!((meta.target_words, meta.daily_target), (5_000, 500));
}

#[test]
fn progress_fits_a_small_window_and_leaves_out_the_least_first() {
    let root = book("progress-small", true);
    let today = chrono::Local::now().date_naive();
    for back in 1..12 {
        grimoire_core::days::record(
            &root,
            grimoire_core::days::Day {
                date: today - chrono::Duration::days(back * 7),
                total: 5000,
                written: 100 * back,
            },
        )
        .unwrap();
    }
    let mut d = Desk::open(root, 80, 24);
    // Nothing written yet: no empty charts, just what there is to say.
    d.app.run_action(palette::Action::Progress);
    d.draw();
    assert!(!d.shows("Each chapter"), "{}", d.rows().join("\n"));
    d.key(KeyCode::Esc);
    d.key(KeyCode::Tab);
    d.typed("The first of the words.");

    d.app.run_action(palette::Action::Progress);
    d.draw();
    let (part, small) = (
        format!("{} One", d.app.project.meta.part_label),
        d.rows().join("\n"),
    );
    for said in ["Today", "Lately", "The goal", "Each week", "this week"] {
        assert!(small.contains(said), "{said}: {small}");
    }
    assert!(!small.contains("Each chapter"), "{small}");
    assert!(small.contains("Esc close"), "{small}");
    let oldest = |d: &Desk| {
        let rows = d.rows();
        let at = rows.iter().position(|r| r.contains("Each week")).unwrap();
        let last = rows.iter().position(|r| r.contains("this week ")).unwrap();
        last - at
    };
    d.resize(120, 45);
    assert_eq!(oldest(&d), 8, "{}", d.rows().join("\n"));
    let said = d.said();
    assert!(said.contains("Each chapter"), "{said}");
    assert!(said.contains("the longest: Chapter One, 5 words"), "{said}");
    assert!(said.contains(&part), "{part}: {said}");
    // As the window shrinks, the chapters go before a week does, and the way
    // out never goes.
    for h in (20..45).rev() {
        d.resize(120, h);
        let whole = d.rows().join("\n");
        assert!(whole.contains("Esc close"), "{h}: {whole}");
        assert!(whole.contains("of 80,000 words"), "{h}: {whole}");
        if whole.contains("Each chapter") {
            assert_eq!(oldest(&d), 8, "{h}: {whole}");
        }
    }
    assert!(!d.shows("Each chapter"));
}

#[test]
fn the_corkboard_is_named_in_the_outline_hints_and_the_menu() {
    let mut d = Desk::open(book("cork-hint", true), 150, 40);
    assert_eq!(d.app.focus, Focus::Tree);
    assert!(d.status().contains("b corkboard"), "{}", d.status());
    d.key(KeyCode::Esc);
    d.choose("This book");
    d.choose("Corkboard…");
    assert!(matches!(d.app.overlay, Overlay::Cork { .. }));
}

#[test]
fn cards_are_added_renamed_moved_and_deleted_from_the_corkboard() {
    let root = book("cork-edit", true);
    let mut d = Desk::open(root, 150, 44);
    d.key(KeyCode::Char('b'));
    assert!(matches!(d.app.overlay, Overlay::Cork { .. }));
    assert!(d.shows("n new"), "{}", d.rows().join("\n"));
    let scenes = |d: &Desk| {
        d.app
            .project
            .nodes
            .iter()
            .filter(|n| n.kind == grimoire_core::project::Kind::Scene && n.in_manuscript)
            .count()
    };
    let before = scenes(&d);

    // A new card, named, and the board comes back with it highlighted.
    d.key(KeyCode::Char('n'));
    assert!(matches!(d.app.overlay, Overlay::Create { .. }));
    d.typed("The Lighthouse");
    d.key(KeyCode::Enter);
    assert!(
        matches!(d.app.overlay, Overlay::Cork { .. }),
        "back to the board"
    );
    assert_eq!(scenes(&d), before + 1);
    let card = |d: &Desk| {
        let Overlay::Cork { sel, scope, .. } = &d.app.overlay else {
            panic!("not the board")
        };
        let groups = grimoire_core::cork::board(&d.app.project, d.app.cork_scope(scope));
        let cards: Vec<_> = groups.iter().flat_map(|g| g.cards.clone()).collect();
        d.app.project.nodes[cards[*sel].idx].title.clone()
    };
    assert_eq!(card(&d), "The Lighthouse");

    // Moved one place earlier, still highlighted.
    d.key(KeyCode::Char('<'));
    assert!(matches!(d.app.overlay, Overlay::Cork { .. }));
    assert_eq!(card(&d), "The Lighthouse");

    // Renamed.
    d.key(KeyCode::Char('r'));
    assert!(matches!(d.app.overlay, Overlay::Rename { .. }));
    d.typed("The Pier");
    d.key(KeyCode::Enter);
    assert_eq!(card(&d), "The Pier");

    // To the Trash, asking first; a no leaves it.
    d.key(KeyCode::Char('d'));
    assert!(matches!(d.app.overlay, Overlay::Confirm { .. }));
    d.key(KeyCode::Char('n'));
    assert!(matches!(d.app.overlay, Overlay::Cork { .. }));
    assert_eq!(scenes(&d), before + 1);
    d.key(KeyCode::Char('d'));
    d.key(KeyCode::Char('y'));
    assert!(matches!(d.app.overlay, Overlay::Cork { .. }));
    assert_eq!(scenes(&d), before);
}

#[test]
fn find_names_history_and_moving_are_in_the_menu_and_hints() {
    let mut d = Desk::open(book("pass", true), 150, 40);
    let labels = |rows: Vec<(String, palette::Action)>| -> Vec<String> {
        rows.into_iter().map(|(l, _)| l).collect()
    };
    let bookrows = labels(d.app.submenu(Sub::Book));
    for want in [
        "Corkboard…",
        "Move up",
        "Move down",
        "Scene history…",
        "Search the whole book…",
        "Writing sessions…",
    ] {
        assert!(
            bookrows.iter().any(|l| l.starts_with(want)),
            "no {want} in {bookrows:?}"
        );
    }
    d.key(KeyCode::Tab);
    let tools = labels(d.app.submenu(Sub::Writing));
    for want in ["Find & replace…", "Check names…", "Read aloud"] {
        assert!(
            tools.iter().any(|l| l.starts_with(want)),
            "no {want} in {tools:?}"
        );
    }
    d.resize(200, 50);
    assert!(d.status().contains("Ctrl-F find"), "{}", d.status());
    assert!(d.status().contains("Ctrl-T notes"), "{}", d.status());
}

#[test]
fn ctrl_v_pastes_what_was_copied_and_ctrl_a_selects_the_scene() {
    let mut d = Desk::open(book("paste", true), 120, 35);
    d.key(KeyCode::Tab);
    d.typed("The lamp was lit.");
    d.ctrl('a');
    assert!(
        d.app
            .editor
            .selected_text()
            .is_some_and(|t| t.contains("The lamp was lit."))
    );
    d.app.editor.select((0, 4), (0, 8));
    d.ctrl('c');
    d.app.editor.clear_selection();
    d.key(KeyCode::End);
    d.ctrl('v');
    assert!(
        d.app.editor.lines[0].ends_with("lit.lamp"),
        "{:?}",
        d.app.editor.lines[0]
    );
    // Into a box being typed in, too.
    d.key(KeyCode::Esc);
    d.app.run_action(palette::Action::NewBook);
    d.ctrl('v');
    assert!(matches!(&d.app.overlay, Overlay::NewBook { buf, .. } if buf == "lamp"));
}

#[test]
fn ctrl_b_and_ctrl_i_mark_the_word_at_the_cursor() {
    let mut d = Desk::open(book("emph", true), 120, 35);
    d.key(KeyCode::Tab);
    d.typed("very late");
    d.app.editor.place(0, 2);
    d.ctrl('i');
    assert!(
        d.app.editor.lines[0].starts_with("*very* late"),
        "{:?}",
        d.app.editor.lines[0]
    );
    d.ctrl('i');
    assert!(
        d.app.editor.lines[0].starts_with("very late"),
        "again takes it off"
    );
    d.app.editor.place(0, 7);
    d.ctrl('b');
    assert!(
        d.app.editor.lines[0].starts_with("very **late**"),
        "{:?}",
        d.app.editor.lines[0]
    );
    // Both are in Writing tools, for terminals where Ctrl-I is Tab.
    let tools: Vec<String> = d
        .app
        .submenu(Sub::Writing)
        .into_iter()
        .map(|(l, _)| l)
        .collect();
    assert!(
        tools.iter().any(|l| l.starts_with("Italic"))
            && tools.iter().any(|l| l.starts_with("Bold"))
    );
}

#[test]
fn u_in_the_trash_puts_a_deleted_scene_back_where_it_was() {
    let root = book("restore", true);
    let scene = first_scene(&root);
    let mut d = Desk::open(root.clone(), 150, 40);
    // Delete Scene One (the tree starts on it after Novel Format).
    for _ in 0..30 {
        if d.app
            .visible
            .get(d.app.sel)
            .is_some_and(|&i| d.app.project.nodes[i].path == scene)
        {
            break;
        }
        d.key(KeyCode::Down);
    }
    d.key(KeyCode::Char('d'));
    d.key(KeyCode::Char('y'));
    assert!(!scene.exists());
    // Highlight it in the Trash.
    let trashed = d
        .app
        .project
        .nodes
        .iter()
        .position(|n| n.path.to_string_lossy().ends_with("-01-Scene-One.md"))
        .expect("in the Trash");
    d.app.reveal(trashed);
    d.draw();
    assert!(d.app.selection_in_trash(), "found it in the Trash");
    assert!(d.status().contains("u restore"), "{}", d.status());
    d.key(KeyCode::Char('u'));
    assert!(scene.exists(), "back where it was: {}", d.status());
    assert!(d.status().contains("restored"), "{}", d.status());
}

#[test]
fn the_keyboard_selects_and_moves_a_word_at_a_time() {
    let mut d = Desk::open(book("words", true), 120, 35);
    d.key(KeyCode::Tab);
    d.typed("She didn't look back.");
    let mods = |d: &mut Desk, code: KeyCode, m: KeyModifiers| d.press(KeyEvent::new(code, m));
    // Ctrl-← twice from the end: the start of "look".
    mods(&mut d, KeyCode::Left, KeyModifiers::CONTROL);
    mods(&mut d, KeyCode::Left, KeyModifiers::CONTROL);
    assert_eq!(d.app.editor.cx, 11);
    // Shift-Ctrl-→ selects the word.
    mods(
        &mut d,
        KeyCode::Right,
        KeyModifiers::CONTROL | KeyModifiers::SHIFT,
    );
    assert_eq!(d.app.editor.selected_text().as_deref(), Some("look"));
    // Shift-← trims it by a letter.
    mods(&mut d, KeyCode::Left, KeyModifiers::SHIFT);
    assert_eq!(d.app.editor.selected_text().as_deref(), Some("loo"));
    // Ctrl-Backspace at the end takes the last word.
    mods(&mut d, KeyCode::End, KeyModifiers::CONTROL);
    mods(&mut d, KeyCode::Backspace, KeyModifiers::CONTROL);
    assert!(
        d.app.editor.lines[0].starts_with("She didn't look "),
        "{:?}",
        d.app.editor.lines[0]
    );
    // A Mac's Option-← is Alt-b: a word back, never a typed "b".
    let before = d.app.editor.lines[0].clone();
    mods(&mut d, KeyCode::Char('b'), KeyModifiers::ALT);
    mods(&mut d, KeyCode::Char('x'), KeyModifiers::ALT);
    assert_eq!(d.app.editor.lines[0], before, "nothing typed");
    // AltGr (Ctrl+Alt on Windows) types what it makes.
    mods(
        &mut d,
        KeyCode::Char('@'),
        KeyModifiers::CONTROL | KeyModifiers::ALT,
    );
    assert!(
        d.app.editor.lines[0].contains('@'),
        "{:?}",
        d.app.editor.lines[0]
    );
}

#[test]
fn a_double_click_picks_a_word_and_boxes_on_top_keep_their_clicks() {
    let mut d = Desk::open(book("clicks", true), 120, 35);
    d.key(KeyCode::Tab);
    d.typed("The lighthouse keeper slept.");
    d.draw();
    let (x, y) = d
        .rows()
        .iter()
        .enumerate()
        .find_map(|(y, row)| {
            row.find("lighthouse")
                .map(|b| (row[..b].chars().count() as u16 + 2, y as u16))
        })
        .expect("on screen");
    d.click(x, y);
    d.click(x, y);
    d.draw();
    assert_eq!(d.app.editor.selected_text().as_deref(), Some("lighthouse"));
    d.click(x, y);
    assert!(
        d.app
            .editor
            .selected_text()
            .is_some_and(|t| t.starts_with("The lighthouse"))
    );

    // With the menu up, a click on the outline behind it does nothing, and
    // the wheel moves the menu.
    d.key(KeyCode::Esc);
    d.key(KeyCode::Esc);
    let sel = d.app.sel;
    let t = d.app.rect_tree;
    d.click(t.x + 2, t.y + 3);
    assert!(d.menu_open());
    assert_eq!(d.app.sel, sel);
    d.app.on_scroll(t.x + 2, t.y + 3, true);
    assert_eq!(d.app.overlay, Overlay::Menu { sel: 1 });
}

#[test]
fn details_set_status_pov_target_and_leave_a_scene_out_of_exports() {
    let root = book("details", true);
    let scene = first_scene(&root);
    let mut d = Desk::open(root, 120, 40);
    d.key(KeyCode::Tab);
    d.key(KeyCode::Esc);
    d.choose("Writing tools");
    d.choose("Scene details…");
    assert!(d.shows("DETAILS · SCENE ONE"), "{}", d.rows().join("\n"));
    d.key(KeyCode::Right); // status: outline -> draft
    d.key(KeyCode::Down);
    d.typed("Wren");
    d.keys(&[KeyCode::Down, KeyCode::Down]);
    for _ in 0..4 {
        d.key(KeyCode::Backspace);
    }
    d.typed("2500");
    d.key(KeyCode::Down);
    d.key(KeyCode::Char(' ')); // in exports: no
    d.key(KeyCode::Enter);
    assert!(d.status().contains("details saved"), "{}", d.status());
    d.app.commit_saves();
    let text = fs::read_to_string(&scene).unwrap();
    for want in [
        "status: draft",
        "pov: Wren",
        "target: 2500",
        "compile: false",
    ] {
        assert!(text.contains(want), "{want} in {text}");
    }
    // Esc leaves it as it was.
    d.key(KeyCode::Esc);
    d.key(KeyCode::Esc);
    d.app.run_action(palette::Action::Details);
    d.key(KeyCode::Right);
    d.key(KeyCode::Esc);
    d.app.commit_saves();
    assert!(
        fs::read_to_string(&scene)
            .unwrap()
            .contains("status: draft")
    );
}

#[test]
fn spelling_can_be_british_canadian_or_australian() {
    let mut d = Desk::open(book("lang", true), 120, 40);
    d.app.load_speller_now();
    assert!(!d.app.speller.as_ref().unwrap().is_correct("colour"));
    d.key(KeyCode::Esc);
    d.choose("Settings");
    d.choose("Spelling: American English");
    // A setting stays open to show its new state.
    assert!(matches!(
        d.app.overlay,
        Overlay::Sub {
            sub: Sub::Settings,
            ..
        }
    ));
    assert!(
        d.shows("Spelling: British English"),
        "{}",
        d.rows().join("\n")
    );
    assert!(d.app.speller.as_ref().unwrap().is_correct("colour"));
    assert!(d.app.speller.as_ref().unwrap().is_correct("realise"));
}

#[test]
fn nothing_in_ctrl_k_is_missing_from_the_menu() {
    use palette::Action as A;
    let mut d = Desk::open(book("ctrlk-menu", true), 120, 40);
    d.key(KeyCode::Tab); // writing, so the writing tools are all offered
    let mut menu: Vec<A> = d.app.menu().into_iter().map(|(_, a)| a).collect();
    for sub in [Sub::Book, Sub::Writing, Sub::Settings, Sub::Help] {
        menu.extend(d.app.submenu(sub).into_iter().map(|(_, a)| a));
    }
    let missing: Vec<String> = palette::entries(&d.app)
        .into_iter()
        .filter(|e| {
            !matches!(
                e.action,
                // Keys every writer knows, shown in the hints and Every key.
                A::Undo | A::Redo | A::Save | A::Paste | A::SelectAll | A::Menu
                    | A::SpellingSuggestions
                    // The music pane's own keys.
                    | A::PlayPause | A::NextTrack | A::PrevTrack
                    // Things by name: scenes, notes, themes, books, topics.
                    | A::Open(_) | A::Theme(_) | A::OpenBookAt(_) | A::Beside(_) | A::HelpTopic(_)
                    // Offered where you'd look for them: Open another book.
                    | A::BringInDraft
            )
        })
        .filter(|e| !menu.contains(&e.action))
        .map(|e| e.label)
        .collect();
    assert!(missing.is_empty(), "only in Ctrl-K: {missing:#?}");
}

/// In many themes the quiet grey all but vanishes on the selection colour
/// (Tokyo Night: 1.5 to 1). On the finished frame nothing on a highlight or
/// a button is that faint, in any theme.
#[test]
fn words_on_a_highlight_read_in_every_theme() {
    use crate::theme::{contrast, presets};
    use crate::ui::{LEGIBLE, keep_highlights_legible};
    use ratatui::buffer::Buffer;
    use ratatui::layout::Rect;
    use ratatui::style::Style;
    let mut too_faint_before = 0;
    for t in presets() {
        let pairs = [
            (t.dim, t.sel),
            (t.accent, t.sel),
            (t.text, t.sel),
            (t.sun, t.sel),
            (t.sel, t.accent),
            (t.dim, t.accent),
        ];
        let mut buf = Buffer::empty(Rect::new(0, 0, pairs.len() as u16, 1));
        for (x, (fg, bg)) in pairs.iter().enumerate() {
            buf.set_string(x as u16, 0, "a", Style::default().fg(*fg).bg(*bg));
            if contrast(*fg, *bg).is_some_and(|c| c < LEGIBLE) {
                too_faint_before += 1;
            }
        }
        keep_highlights_legible(&mut buf, &t, None);
        for x in 0..pairs.len() as u16 {
            let cell = buf.cell((x, 0)).expect("in the buffer");
            let c = contrast(cell.fg, cell.bg).expect("themes are true colour");
            assert!(
                c >= LEGIBLE,
                "{}: {:?} on {:?} is {c:.2} to 1",
                t.name,
                cell.fg,
                cell.bg
            );
        }
        // A colour that already reads is left as the theme chose it.
        let mut buf = Buffer::empty(Rect::new(0, 0, 1, 1));
        buf.set_string(0, 0, "a", Style::default().fg(t.text).bg(t.sel));
        keep_highlights_legible(&mut buf, &t, None);
        if contrast(t.text, t.sel).is_some_and(|c| c >= LEGIBLE) {
            assert_eq!(buf.cell((0, 0)).expect("there").fg, t.text, "{}", t.name);
        }
    }
    assert!(
        too_faint_before > 10,
        "the themes no longer need this ({too_faint_before})"
    );
}

/// Pasted over a list, every letter would run as a key: "Tuesday" on the
/// corkboard sent a scene to the Trash and answered yes.
#[test]
fn a_paste_only_goes_where_words_can_be_typed() {
    let mut d = Desk::open(book("paste-box", true), 150, 44);
    d.key(KeyCode::Char('b'));
    assert!(matches!(d.app.overlay, Overlay::Cork { .. }));
    assert!(
        !d.app.overlay_takes_text(),
        "a board has no box to paste in"
    );
    d.key(KeyCode::Char('r'));
    assert!(matches!(d.app.overlay, Overlay::Rename { .. }));
    assert!(d.app.overlay_takes_text());
    d.key(KeyCode::Esc);
    d.key(KeyCode::Esc);
    d.key(KeyCode::Esc);
    assert!(d.menu_open());
    assert!(!d.app.overlay_takes_text(), "nor has the menu");
}

#[test]
fn the_corkboard_gives_the_page_back_to_whoever_was_writing() {
    let mut d = Desk::open(book("cork-focus", true), 150, 44);
    d.app.focus = Focus::Editor;
    d.app.open_cork();
    assert!(matches!(d.app.overlay, Overlay::Cork { .. }));
    d.key(KeyCode::Char('>'));
    d.key(KeyCode::Esc);
    assert!(matches!(d.app.overlay, Overlay::None));
    assert_eq!(
        d.app.focus,
        Focus::Editor,
        "typing must not land in the outline"
    );
}

#[test]
fn the_wheel_looks_down_the_outline_and_it_stays_there() {
    let mut d = Desk::open(book("tree-wheel", true), 100, 16);
    d.draw();
    let (x, y) = (d.app.rect_tree.x + 1, d.app.rect_tree.y + 1);
    // Far enough that the highlighted scene is off the top of the pane.
    for _ in 0..4 {
        d.app.on_scroll(x, y, true);
        d.draw();
    }
    assert!(
        d.app.tree_scroll > d.app.sel,
        "the outline snapped back to the highlight"
    );
    // Moving the highlight brings the view back to it.
    d.key(KeyCode::Down);
    d.draw();
    let height = d.app.rect_tree.height as usize;
    assert!(d.app.sel >= d.app.tree_scroll && d.app.sel < d.app.tree_scroll + height);
}

#[test]
fn undo_does_nothing_to_the_page_behind_a_box() {
    let mut d = Desk::open(book("undo-box", true), 120, 40);
    d.app.focus = Focus::Editor;
    d.typed("Kept words");
    d.key(KeyCode::Esc);
    assert!(d.menu_open());
    d.ctrl('z');
    d.ctrl('x');
    d.key(KeyCode::Esc);
    assert!(d.app.editor.text().contains("Kept words"));
}

/// A one-line box has a caret: a name is mended in the middle, not rubbed
/// out from the end.
#[test]
fn a_name_is_mended_in_the_middle_of_the_rename_box() {
    let mut d = Desk::open(book("caret-rename", true), 120, 40);
    d.key(KeyCode::Char('r'));
    let Overlay::Rename { buf, .. } = &d.app.overlay else {
        panic!("r renames");
    };
    let old = buf.clone();
    // Keep the old name, go to its start, and put a word in front.
    d.key(KeyCode::Home);
    d.typed("The ");
    assert!(d.shows(&format!("The {old}")), "{}", d.rows().join("\n"));
    // Delete takes the letter under the caret; the rest stays.
    d.key(KeyCode::Delete);
    let Overlay::Rename { buf, .. } = &d.app.overlay else {
        panic!("still renaming");
    };
    assert_eq!(*buf, format!("The {}", &old[1..]));
    d.key(KeyCode::Esc);
    assert_eq!(d.app.caret, None);
}

/// `d` on the Trash itself empties it, after asking; and nothing new is
/// made from inside it (a scene started there used to land in the manuscript).
#[test]
fn the_trash_empties_after_asking_and_nothing_starts_in_it() {
    let root = book("empty-trash", true);
    let mut d = Desk::open(root.clone(), 120, 44);
    let trash = grimoire_core::project::trash_dir(&root);
    // A scene goes to the Trash.
    d.key(KeyCode::Char('d'));
    d.key(KeyCode::Char('y'));
    assert_eq!(
        fs::read_dir(&trash).unwrap().flatten().count(),
        2,
        "it and .origins"
    );
    // Onto the Trash section itself.
    let at = d
        .app
        .visible
        .iter()
        .position(|&i| d.app.project.nodes[i].path == trash)
        .expect("the Trash shows in the outline");
    d.app.sel = at;
    let scenes = d.app.project.nodes.len();
    d.key(KeyCode::Char('n'));
    assert!(
        matches!(d.app.overlay, Overlay::None),
        "nothing starts here"
    );
    assert!(d.app.msg.contains("Trash"), "{}", d.app.msg);
    assert_eq!(d.app.project.nodes.len(), scenes);
    d.key(KeyCode::Char('d'));
    assert!(d.shows("EMPTY THE TRASH"), "{}", d.rows().join("\n"));
    assert!(d.shows("for good"));
    // Esc keeps everything.
    d.key(KeyCode::Esc);
    assert_eq!(fs::read_dir(&trash).unwrap().flatten().count(), 2);
    d.key(KeyCode::Char('d'));
    d.key(KeyCode::Char('y'));
    assert_eq!(fs::read_dir(&trash).unwrap().flatten().count(), 0);
    assert!(trash.is_dir(), "the Trash itself stays");
    assert_eq!(d.app.msg, "the Trash is empty");
    // And again there's nothing to ask about.
    d.app.sel = d
        .app
        .visible
        .iter()
        .position(|&i| d.app.project.nodes[i].path == trash)
        .expect("still there");
    d.key(KeyCode::Char('d'));
    assert!(matches!(d.app.overlay, Overlay::None));
}

/// The menu answers the mouse: a click on a row chooses it; and a
/// right-click in the outline opens what can be done with the row under the
/// pointer.
#[test]
fn the_menu_answers_the_mouse() {
    let mut d = Desk::open(book("menu-mouse", true), 120, 40);
    d.key(KeyCode::Esc);
    assert!(d.menu_open());
    let rows = d.rows();
    let y = rows.iter().position(|r| r.contains("Settings")).unwrap() as u16;
    let x = rows[y as usize].find("Settings").unwrap() as u16;
    d.click(x, y);
    d.draw();
    assert!(d.shows("GRIMOIRE › SETTINGS"), "{}", d.rows().join("\n"));
    d.key(KeyCode::Esc);
    d.key(KeyCode::Esc);
    assert!(matches!(d.app.overlay, Overlay::None));

    // Right-click the second row of the outline.
    d.draw();
    let (x, y) = (d.app.rect_tree.x + 2, d.app.rect_tree.y + 1);
    d.app.on_right_click(x, y);
    d.draw();
    assert_eq!(d.app.sel, d.app.tree_scroll + 1);
    assert!(d.shows("GRIMOIRE › THIS BOOK"), "{}", d.rows().join("\n"));
}

/// A search across the book changes one match at a time, and after going to
/// a match the same search is there to come back to.
#[test]
fn a_book_search_replaces_one_match_and_keeps_its_place() {
    let root = book("find-one", true);
    let scene = first_scene(&root);
    let text = fs::read_to_string(&scene).unwrap();
    fs::write(&scene, format!("{text}Mara saw Mara.\nMara left.\n")).unwrap();
    let mut d = Desk::open(root, 130, 40);
    d.key(KeyCode::Char('/'));
    d.typed("Mara");
    let count = |d: &Desk| match &d.app.overlay {
        Overlay::FindBook { hits, .. } => hits.len(),
        _ => panic!("the search is up"),
    };
    assert_eq!(count(&d), 3);
    // The second match, changed alone.
    d.key(KeyCode::Down);
    d.key(KeyCode::Tab);
    d.typed("Wren");
    d.key(KeyCode::Enter);
    assert_eq!(count(&d), 2, "{}", d.rows().join("\n"));
    assert!(
        fs::read_to_string(&scene)
            .unwrap()
            .contains("Mara saw Wren.\nMara left.")
    );
    // Go to what is now the second match, and come back to the same row.
    d.key(KeyCode::Tab);
    d.key(KeyCode::Enter);
    assert!(matches!(d.app.overlay, Overlay::None));
    assert!(d.app.msg.starts_with("match 2 of 2"), "{}", d.app.msg);
    assert_eq!(d.app.editor.selected_text().as_deref(), Some("Mara"));
    d.app.focus = Focus::Tree;
    d.key(KeyCode::Char('/'));
    match &d.app.overlay {
        Overlay::FindBook {
            query, sel, hits, ..
        } => {
            assert_eq!((query.as_str(), *sel, hits.len()), ("Mara", 1, 2));
        }
        _ => panic!("the search comes back"),
    }
    // Esc ends the search for good, and one undo puts the word back.
    d.key(KeyCode::Esc);
    d.key(KeyCode::Char('/'));
    assert_eq!(count(&d), 0);
    d.key(KeyCode::Esc);
    d.ctrl('z');
    assert!(
        fs::read_to_string(&scene)
            .unwrap()
            .contains("Mara saw Mara.")
    );
}

/// Read aloud goes slower and faster with `-` and `+`, within what a voice
/// can do, and says its pace.
#[test]
fn read_aloud_goes_slower_and_faster() {
    let root = book("voice-speed", true);
    let scene = first_scene(&root);
    let text = fs::read_to_string(&scene).unwrap();
    fs::write(
        &scene,
        format!("{text}The rain had stopped. Oren was late.\n"),
    )
    .unwrap();
    let mut d = Desk::open(root, 130, 40);
    d.app.focus = Focus::Editor;
    d.app.start_reading();
    assert!(matches!(d.app.overlay, Overlay::Reading));
    let speed = |d: &Desk| d.app.reading.as_ref().expect("still reading").speed;
    let was = speed(&d);
    d.key(KeyCode::Char('+'));
    d.key(KeyCode::Char('+'));
    assert!((speed(&d) - (was + 0.2)).abs() < 0.01, "{}", speed(&d));
    assert!(
        d.shows(&format!("{:.1}×", was + 0.2)),
        "{}",
        d.rows().join("\n")
    );
    for _ in 0..40 {
        d.key(KeyCode::Char('-'));
    }
    assert_eq!(speed(&d), 0.5, "never slower than half pace");
    assert!(matches!(d.app.overlay, Overlay::Reading), "and it reads on");
}

/// One scene can be taken back out of a deleted chapter; it used to answer
/// "restore the folder it's in".
#[test]
fn a_scene_comes_back_out_of_a_deleted_chapter() {
    let root = book("restore-nested", true);
    let mut d = Desk::open(root.clone(), 120, 50);
    let trash = grimoire_core::project::trash_dir(&root);
    // The first chapter goes to the Trash, scenes and all.
    let chapter = first_scene(&root).parent().unwrap().to_path_buf();
    d.app.sel = d
        .app
        .visible
        .iter()
        .position(|&i| d.app.project.nodes[i].path == chapter)
        .expect("the first chapter is in the outline");
    d.key(KeyCode::Char('d'));
    d.key(KeyCode::Char('y'));
    assert!(!chapter.exists());
    // Find one of its scenes in the Trash and bring only that back.
    let scene = d
        .app
        .project
        .nodes
        .iter()
        .position(|n| {
            n.kind == grimoire_core::project::Kind::Scene
                && n.path.starts_with(&trash)
                && n.path.parent() != Some(trash.as_path())
        })
        .expect("its scenes went with it");
    let was = d.app.project.nodes[scene].path.clone();
    d.app.reveal(scene);
    d.key(KeyCode::Char('u'));
    assert!(d.app.msg.starts_with("restored"), "{}", d.app.msg);
    assert!(d.app.msg.contains(&format!(
        "manuscript{}{}",
        std::path::MAIN_SEPARATOR,
        was.file_name().unwrap().to_string_lossy()
    )));
    assert!(!was.exists(), "it left the Trash");
    let back = d
        .app
        .visible
        .get(d.app.sel)
        .map(|&i| d.app.project.nodes[i].path.clone())
        .expect("the highlight is on it");
    assert!(
        back.starts_with(root.join("manuscript")),
        "{}",
        back.display()
    );
}

/// A word taught by mistake can be taken back: Settings lists every word
/// "Always ignore" added, and `d` removes one.
#[test]
fn a_taught_word_can_be_taken_back() {
    let root = book("taught", true);
    fs::write(
        root.join("dictionary.txt"),
        "# this book's words\nVaelthar\nOren\n",
    )
    .unwrap();
    let mut d = Desk::open(root.clone(), 120, 40);
    d.app.load_speller_now();
    assert!(d.app.speller.as_ref().unwrap().is_correct("Vaelthar"));
    d.key(KeyCode::Esc);
    d.choose("Settings");
    d.choose("Words spellcheck was taught…");
    assert!(
        d.shows("Vaelthar") && d.shows("this book"),
        "{}",
        d.rows().join("\n")
    );
    d.key(KeyCode::Char('d'));
    assert_eq!(
        fs::read_to_string(root.join("dictionary.txt")).unwrap(),
        "# this book's words\nOren\n",
        "only that word goes; the comment stays"
    );
    assert!(!d.app.speller.as_ref().unwrap().is_correct("Vaelthar"));
    assert!(d.app.speller.as_ref().unwrap().is_correct("Oren"));
    let Overlay::Taught { words, .. } = &d.app.overlay else {
        panic!("the list stays up");
    };
    assert_eq!(words, &vec![("Oren".to_string(), true)]);
}

/// `f` on a Template Sheet makes a note that starts as a copy of the form,
/// in the section the form is for; the sheet stays as it was.
#[test]
fn a_template_sheet_fills_in_a_new_note() {
    let root = book("sheet-copy", true);
    let mut d = Desk::open(root.clone(), 130, 50);
    let sheet = d
        .app
        .project
        .nodes
        .iter()
        .position(|n| n.title == "Character Sketch")
        .expect("the starter book has a character sheet");
    let form = d.app.project.nodes[sheet].body.clone();
    assert!(form.contains("## Wants"));
    d.app.reveal(sheet);
    d.draw();
    assert!(d.status().contains("f fill in a copy"), "{}", d.status());
    d.key(KeyCode::Char('f'));
    assert!(
        d.shows("NEW NOTE") && d.shows("Characters"),
        "{}",
        d.rows().join("\n")
    );
    d.typed("Mara Venn");
    d.key(KeyCode::Enter);
    let made = d.app.open.expect("the new note opens");
    let note = &d.app.project.nodes[made];
    assert_eq!(note.title, "Mara Venn");
    assert!(
        note.path.starts_with(root.join("characters")),
        "{}",
        note.path.display()
    );
    assert_eq!(d.app.editor.text(), form);
    assert!(fs::read_to_string(&note.path).unwrap().contains("## Wants"));
    // Cancelling leaves no form waiting for the next thing made.
    d.app.reveal(sheet);
    d.key(KeyCode::Char('f'));
    d.key(KeyCode::Esc);
    assert_eq!(d.app.from_sheet, None);
}

/// `c` on the corkboard makes a chapter and asks for its first scene; a
/// chapter with no scenes still shows its heading on the board.
#[test]
fn a_chapter_is_added_from_the_corkboard_and_an_empty_one_still_shows() {
    let mut d = Desk::open(book("cork-chapter", true), 150, 50);
    d.key(KeyCode::Char('b'));
    assert!(matches!(d.app.overlay, Overlay::Cork { .. }));
    assert!(d.shows("c chapter"), "{}", d.rows().join("\n"));
    d.key(KeyCode::Char('c'));
    assert!(d.shows("NEW CHAPTER"), "{}", d.rows().join("\n"));
    d.typed("x");
    for _ in 0..40 {
        d.key(KeyCode::Backspace);
    }
    d.typed("Interlude");
    d.key(KeyCode::Enter);
    // Straight on to its first scene.
    assert!(d.shows("NEW SCENE"), "{}", d.rows().join("\n"));
    d.typed("The Gap");
    d.key(KeyCode::Enter);
    assert!(
        matches!(d.app.overlay, Overlay::Cork { .. }),
        "back on the board"
    );
    assert!(
        d.shows("Interlude") && d.shows("The Gap"),
        "{}",
        d.rows().join("\n")
    );

    // A second one, left without a scene: its heading is there all the same.
    d.key(KeyCode::Char('c'));
    d.typed("x");
    for _ in 0..40 {
        d.key(KeyCode::Backspace);
    }
    d.typed("Coda");
    d.key(KeyCode::Enter);
    d.key(KeyCode::Esc);
    assert!(matches!(d.app.overlay, Overlay::Cork { .. }));
    // (Off the bottom of a short screen, so ask the board itself.)
    let part = grimoire_core::cork::parts(&d.app.project)[0];
    let all = grimoire_core::cork::board_all(&d.app.project, Some(part));
    let shown = grimoire_core::cork::board(&d.app.project, Some(part));
    assert!(all.iter().any(|g| g.title == "Coda" && g.cards.is_empty()));
    assert!(
        !shown.iter().any(|g| g.title == "Coda"),
        "no card to stand on"
    );
}

/// The book's place is one menu row away, and from there the whole book
/// becomes one file, which opens again as a book of its own.
#[test]
fn where_the_book_is_kept_saves_a_copy_that_opens_as_a_book() {
    let dir = std::env::temp_dir().join(format!("grimoire-ui-kept-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    let root = dir.join("code").join("My Novel");
    fs::create_dir_all(&root).unwrap();
    project::scaffold(&root).unwrap();
    fs::create_dir_all(root.join(".grimoire")).unwrap();
    fs::write(root.join(".grimoire/progress.toml"), "").unwrap();
    let scene = first_scene(&root);
    let text = fs::read_to_string(&scene).unwrap();
    fs::write(&scene, format!("{text}The rain came sideways.\n")).unwrap();

    let mut d = Desk::open(root.clone(), 130, 44);
    let home = dir.join("Grimoire Books");
    d.app.books_home = home.clone();
    d.key(KeyCode::Esc);
    d.choose("This book");
    d.choose("Where this book is kept…");
    assert!(
        d.shows("WHERE THIS BOOK IS KEPT"),
        "{}",
        d.rows().join("\n")
    );
    assert!(d.shows("My Novel") && d.shows("A folder of plain text files"));
    assert!(d.shows("No copy has been saved yet"));
    assert!(
        d.shows("Move it to your books folder"),
        "it's kept somewhere else"
    );

    // One key: the whole book as one file.
    d.key(KeyCode::Char('s'));
    let copies: Vec<PathBuf> = fs::read_dir(home.join("Copies"))
        .unwrap()
        .flatten()
        .map(|e| e.path())
        .collect();
    assert_eq!(copies.len(), 1, "{copies:?}");
    assert!(d.app.msg.starts_with("saved a copy"), "{}", d.app.msg);
    assert!(d.shows("Last copy saved"), "{}", d.rows().join("\n"));

    // The copy, typed into "A book in another folder…", opens as a book of
    // its own in the books folder, with the words in it.
    d.key(KeyCode::Esc);
    d.app.overlay = Overlay::BookPath {
        buf: copies[0].display().to_string(),
        draft: false,
    };
    d.draw();
    assert!(d.shows("a copy of a book"), "{}", d.rows().join("\n"));
    d.key(KeyCode::Enter);
    let opened = d.app.project.root.clone();
    assert_eq!(opened, fs::canonicalize(home.join("My Novel")).unwrap());
    assert!(
        fs::read_to_string(first_scene(&opened))
            .unwrap()
            .contains("The rain came sideways.")
    );
    assert!(
        root.join("manuscript").is_dir(),
        "the original is where it was"
    );
    let _ = fs::remove_dir_all(&dir);
}

/// A book kept somewhere odd moves in with the others, and the writing
/// carries on in it there. A book started by name goes there to begin with.
#[test]
fn a_book_moves_to_the_books_folder_and_new_ones_start_there() {
    let dir = std::env::temp_dir().join(format!("grimoire-ui-move-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    let root = dir.join("code").join("Stray Book");
    fs::create_dir_all(&root).unwrap();
    project::scaffold(&root).unwrap();
    fs::create_dir_all(root.join(".grimoire")).unwrap();
    fs::write(root.join(".grimoire/progress.toml"), "").unwrap();
    let mut d = Desk::open(root.clone(), 130, 44);
    let home = dir.join("Grimoire Books");
    d.app.books_home = home.clone();
    d.app.focus = Focus::Editor;
    d.typed("Words written before the move.");

    d.app.open_kept();
    d.key(KeyCode::Char('m'));
    let now = fs::canonicalize(home.join("Stray Book")).unwrap();
    assert_eq!(d.app.project.root, now, "{}", d.app.msg);
    assert!(!root.exists(), "it's in one place, not two");
    assert!(d.app.msg.starts_with("moved"), "{}", d.app.msg);
    assert!(
        fs::read_to_string(first_scene(&now))
            .unwrap()
            .contains("Words written before the move."),
        "what was typed was saved before it moved"
    );
    // Now it's home, there's nowhere to move it to.
    d.app.books_home = fs::canonicalize(&home).unwrap();
    d.app.open_kept();
    d.draw();
    assert!(!d.shows("Move it to your books folder"));
    d.key(KeyCode::Esc);

    // A new book, by name alone.
    d.key(KeyCode::Esc);
    d.choose("Start a new book…");
    d.typed("The Long Night");
    assert!(
        // (The slash between them leans the other way on Windows.)
        d.shows("Grimoire Books") && d.shows("The Long Night"),
        "{}",
        d.rows().join("\n")
    );
    d.key(KeyCode::Enter);
    assert_eq!(
        d.app.project.root,
        fs::canonicalize(home.join("The Long Night")).unwrap()
    );
    let _ = fs::remove_dir_all(&dir);
}

/// The rule: what the app can do, the help says. Every row of the menu,
/// in every group and both ways a switch can read, is named in the help's
/// "The menu, row by row". A new row without its line there fails here.
#[test]
fn every_menu_row_is_in_the_menu_help() {
    let topic = &crate::help::TOPICS[crate::help::index("menu")];
    let body = topic.body.to_lowercase().replace(['`', '*'], "");
    // A row's name without its key, its state or what it's set to: "Turn
    // spellcheck off" is "spellcheck", "Line width: 72 columns" is "line
    // width", "Corkboard…   (b)" is "corkboard".
    let name = |label: &str| {
        let mut n = label.to_lowercase();
        for cut in ["  ", " (", ": "] {
            if let Some(i) = n.find(cut) {
                n.truncate(i);
            }
        }
        let n = n.trim().trim_end_matches('…');
        let n = n.strip_prefix("turn ").unwrap_or(n);
        let n = n.strip_prefix("leave ").unwrap_or(n);
        let n = n
            .strip_suffix(" off")
            .or(n.strip_suffix(" on"))
            .unwrap_or(n);
        n.to_string()
    };
    let (root, _, _) = conflicted("menu-help");
    let mut d = Desk::open(root, 120, 40);
    d.app.focus = Focus::Editor;
    let mut missing = Vec::new();
    for on in [false, true] {
        d.app.focus_mode = on;
        d.app.echo_on = on;
        d.app.spell_on = on;
        d.app.icons_on = on;
        d.app.typewriter = on;
        d.app.history_in_book = on;
        d.app.music.enabled = on;
        for sub in [
            None,
            Some(Sub::Book),
            Some(Sub::Writing),
            Some(Sub::Settings),
            Some(Sub::Help),
        ] {
            d.app.overlay = match sub {
                None => Overlay::Menu { sel: 0 },
                Some(sub) => Overlay::Sub { sub, sel: 0 },
            };
            for (label, action) in d.app.menu_rows() {
                if action == palette::Action::MenuBack {
                    continue;
                }
                let n = name(&label);
                if !body.contains(&n) {
                    missing.push(format!("{label:?} (looked for {n:?})"));
                }
            }
        }
    }
    missing.sort();
    missing.dedup();
    assert!(
        missing.is_empty(),
        "assets/help/27-the-menu.md never names these menu rows: {missing:#?}"
    );
}

/// The same rule for the terminal: every `grimoire <command>` that
/// `grimoire --help` lists is explained somewhere in the help.
#[test]
fn every_command_is_explained_in_the_help() {
    let words: String = crate::help::TOPICS
        .iter()
        .map(|t| t.body)
        .collect::<Vec<_>>()
        .join("\n");
    // The commands, read from where `main` tells them apart, so a new one
    // is checked without anyone remembering to list it.
    let mut commands: Vec<String> = Vec::new();
    for line in include_str!("main.rs")
        .lines()
        .filter(|l| l.contains("first.as_deref()"))
    {
        for piece in line.split("Some(\"").skip(1) {
            if let Some(cmd) = piece.split('"').next()
                && !cmd.starts_with('-')
            {
                commands.push(cmd.to_string());
            }
        }
    }
    assert!(
        commands.len() >= 9,
        "the commands weren't found: {commands:?}"
    );
    let missing: Vec<&String> = commands
        .iter()
        .filter(|c| !words.contains(&format!("grimoire {c}")))
        .collect();
    assert!(
        missing.is_empty(),
        "no help topic mentions these commands: {missing:?}"
    );
}

#[test]
fn review_waiting_quit_needs_a_durable_copy() {
    let root = book("undurable", true);
    let scene = first_scene(&root);
    let mut d = Desk::open(root.clone(), 120, 35);
    d.key(KeyCode::Tab);
    d.typed("My only words");
    fs::remove_file(scene).unwrap();
    no_recovery(&root);
    d.ctrl('q');
    assert!(!d.left);
    d.ctrl('q');
    assert!(!d.left);
    assert!(d.app.editor.text().contains("My only words"));
}

#[test]
fn review_refresh_keeps_unrecoverable_node() {
    let root = book("refresh-failed", true);
    let scene = first_scene(&root);
    let mut d = Desk::open(root.clone(), 120, 35);
    d.key(KeyCode::Tab);
    d.typed("My only words");
    fs::remove_file(scene).unwrap();
    no_recovery(&root);
    d.app.reload_for_shots();
    assert!(d.app.open.is_some());
    assert_eq!(d.app.project.dirty_count(), 1);
}

#[test]
fn review_conflict_requires_the_displayed_revision() {
    let (root, scene, _) = conflicted("displayed");
    let mut d = Desk::open(root, 120, 35);
    d.app.open_conflicts();
    d.key(KeyCode::Enter);
    fs::write(&scene, "A third unseen revision.").unwrap();
    d.app.sync_tick();
    d.key(KeyCode::Enter);
    assert_eq!(
        fs::read_to_string(scene).unwrap(),
        "A third unseen revision."
    );
    assert!(matches!(d.app.overlay, Overlay::Settle { .. }));
}

#[test]
fn review_partial_settlement_can_be_undone() {
    let (root, scene, copy) = conflicted("partial-settle");
    let old = fs::read_to_string(&scene).unwrap();
    let mut d = Desk::open(root.clone(), 120, 35);
    d.app.open_conflicts();
    d.key(KeyCode::Enter);
    let bin = project::trash_dir(&root);
    if bin.is_dir() {
        fs::remove_dir_all(&bin).unwrap();
    }
    fs::write(bin, "blocked").unwrap();
    d.key(KeyCode::Enter);
    assert!(copy.exists());
    assert!(!d.app.msg.contains("left both as they were"));
    d.ctrl('z');
    assert_eq!(fs::read_to_string(scene).unwrap(), old);
}

#[test]
fn review_restoring_metadata_is_one_undo_step() {
    let root = book("restore-metadata", true);
    let scene = first_scene(&root);
    let old = fs::read_to_string(&scene).unwrap();
    let mut d = Desk::open(root.clone(), 120, 35);
    grimoire_core::history::snapshot(
        &root,
        &scene,
        "---\ntitle: Earlier\ncompile: false\n---\n\nEarlier draft.\n",
        None,
    )
    .unwrap();
    d.app.open_history();
    d.key(KeyCode::Enter);
    let n = &d.app.project.nodes[d.app.open.unwrap()];
    assert!(!n.compile);
    assert_eq!(n.title, "Earlier");
    d.ctrl('z');
    assert_eq!(fs::read_to_string(&scene).unwrap(), old);
    assert!(d.app.project.nodes[d.app.open.unwrap()].compile);
}

fn confirm_book_replace(d: &mut Desk) {
    d.app.open_find_book("oldname".into());
    if let Overlay::FindBook { confirm, with, .. } = &mut d.app.overlay {
        *confirm = true;
        *with = Some("newname".into());
    }
    d.key(KeyCode::Char('y'));
}

#[test]
fn review_replace_counts_pending_scenes() {
    let root = book("pending-replace", true);
    let scene = first_scene(&root);
    fs::write(&scene, "oldname").unwrap();
    let mut d = Desk::open(root, 120, 35);
    fs::remove_file(&scene).unwrap();
    confirm_book_replace(&mut d);
    assert!(d.app.msg.contains("pending"), "{}", d.app.msg);
    assert!(d.app.msg.contains("0 saved"), "{}", d.app.msg);
}

#[test]
fn review_bulk_replace_requires_every_before_copy() {
    let root = book("history-replace", true);
    let scene = first_scene(&root);
    fs::write(&scene, "oldname").unwrap();
    let other = scene.with_file_name("02-Other.md");
    fs::write(&other, "oldname").unwrap();
    let mut d = Desk::open(root.clone(), 120, 35);
    let h = grimoire_core::history::dir_for(&root, &other);
    fs::create_dir_all(h.parent().unwrap()).unwrap();
    fs::write(h, "blocked").unwrap();
    confirm_book_replace(&mut d);
    assert_eq!(d.app.project.dirty_count(), 0);
    assert_eq!(d.app.editor.text(), "oldname");
    assert!(d.app.msg.contains("history"));
}

#[cfg(unix)]
#[test]
fn review_partial_trash_preserves_survivor_origin() {
    use std::os::unix::fs::PermissionsExt;
    let root = book("partial-trash", true);
    let original = first_scene(&root).parent().unwrap().to_owned();
    let item = project::trash(&root, &original).unwrap();
    let mut d = Desk::open(root.clone(), 120, 35);
    fs::set_permissions(&item, fs::Permissions::from_mode(0o555)).unwrap();
    d.app.start_empty_trash();
    d.key(KeyCode::Char('y'));
    fs::set_permissions(&item, fs::Permissions::from_mode(0o755)).unwrap();
    assert_eq!(project::trashed_from(&root, &item), Some(original));
    assert!(d.app.msg.contains("couldn't"), "{}", d.app.msg);
}

#[test]
fn review_unchanged_sync_does_not_recount_prose() {
    let mut d = Desk::open(book("sync-count", true), 120, 35);
    let mut reads = 0;
    d.app.sync_tick_counted(|p, i| {
        reads += 1;
        p.nodes[i].words()
    });
    assert_eq!(reads, 0);
}

#[test]
fn review_matching_words_share_one_paragraph() {
    let root = book("find-memory", true);
    fs::write(first_scene(&root), "needle ".repeat(512)).unwrap();
    let d = Desk::open(root, 120, 35);
    let p = &d.app.project;
    let hits = grimoire_core::search::book(p, &p.parents(), "needle", Default::default());
    assert_eq!(hits.len(), 512);
    assert!(
        hits.iter()
            .all(|hit| hit.text.as_ptr() == hits[0].text.as_ptr())
    );
}

#[test]
fn review_large_scene_undo_uses_a_byte_budget() {
    let text = "a".repeat(512 * 1024);
    let mut e = grimoire_core::editor::Editor::from_text(&text);
    for i in 0..48 {
        e.set_text(&format!("{text}{i}"));
    }
    let mut steps = 0;
    while e.undo() {
        steps += 1;
    }
    assert!((1..=32).contains(&steps), "kept {steps} full copies");
}

#[cfg(unix)]
#[test]
fn review_cleanup_releases_frame_keyboard_and_cursor() {
    let mut out = Vec::new();
    reset_terminal_modes(&mut out, true);
    let s = String::from_utf8(out).unwrap();
    for mode in ["\x1b[?2026l", "\x1b[<1u", "\x1b[?25h", "\x1b[?2004l"] {
        assert!(s.contains(mode), "missing {mode:?}");
    }
    let mut plain = Vec::new();
    reset_terminal_modes(&mut plain, false);
    assert!(!String::from_utf8(plain).unwrap().contains("\x1b[<1u"));
}

#[test]
fn review_storage_location_never_claims_a_completed_sync() {
    let mut d = Desk::open(book("sync-location", true), 100, 32);
    d.app.open_kept();
    d.draw();
    assert!(d.shows("Sync status unknown"), "{}", d.rows().join("\n"));
    d.app.cloud = Some(grimoire_core::cloud::Client::Dropbox);
    d.draw();
    assert!(d.shows("Dropbox folder"));
    assert!(d.shows("Sync status unknown"));
}

#[test]
fn review_narrow_status_keeps_navigation_and_full_error() {
    let mut d = Desk::open(book("narrow-status", false), 80, 24);
    let failed = |names: usize| {
        let name = "long folder name ".repeat(names);
        format!("Could not save {name}. Copy your draft to safety.")
    };
    // Four rows' worth is read where it is, to its last word.
    d.app.msg = failed(15);
    d.draw();
    assert!(
        d.said().contains("Copy your draft to safety."),
        "{}",
        d.screen()
    );
    // Longer still, and the rows hold the start of it. The book's numbers
    // stay, and so does every way on.
    d.app.msg = failed(40);
    d.draw();
    assert!(d.said().contains("Could not save long folder name long"));
    assert!(!d.said().contains("Copy your draft to safety."));
    let bar = d.status();
    for hint in ["0 of 80,000 words", "Esc menu", "F1 help", "F10"] {
        assert!(bar.contains(hint), "{bar}");
    }
    d.key(KeyCode::F(10));
    assert!(
        d.shows("Copy your draft to") && d.shows("safety."),
        "{}",
        d.rows().join("\n")
    );
    d.key(KeyCode::Esc);
    assert!(matches!(d.app.overlay, Overlay::None));
}

#[test]
fn review_later_history_failure_never_holds_back_the_new_draft() {
    let root = book("late-history", true);
    let scene = first_scene(&root);
    let mut d = Desk::open(root.clone(), 120, 35);
    d.key(KeyCode::Tab);
    d.typed("first");
    assert!(d.app.commit_saves());
    let h = root.join(".grimoire/history");
    fs::rename(&h, root.join(".grimoire/earlier-history")).unwrap();
    fs::write(&h, "unavailable").unwrap();
    d.typed(" second");
    assert!(d.app.commit_saves());
    assert!(fs::read_to_string(scene).unwrap().contains("second"));
    assert!(d.app.msg.contains("earlier versions"), "{}", d.app.msg);
}

#[test]
fn review_palette_fits_short_window() {
    let mut d = Desk::open(book("review-short-palette", true), 55, 12);
    d.ctrl('k');
    for _ in 0..12 {
        d.key(KeyCode::Down);
    }
    let Overlay::Palette {
        entries,
        query,
        sel,
    } = &d.app.overlay
    else {
        panic!()
    };
    let hits = palette::filter(entries, query);
    assert!(d.shows(&format!("▸ {}", hits[*sel].label)));
    assert!(d.shows("Enter go") && d.shows("Esc close"));
}

#[test]
fn a_click_in_find_anything_goes_there() {
    let root = book("palette-click", true);
    let mut d = Desk::open(root, 120, 35);
    d.ctrl('k');
    d.typed("scene two");
    // The second row, not the one that's picked.
    let Overlay::Palette { entries, query, .. } = &d.app.overlay else {
        panic!("find anything is up")
    };
    let hits = palette::filter(entries, query);
    let palette::Action::Open(want) = hits[1].action.clone() else {
        panic!("a scene: {:?}", hits[1])
    };
    let (x, y) = d.place("▸ Scene Two").expect("the first hit is picked");
    d.click(x + 3, y + 1);
    assert!(matches!(d.app.overlay, Overlay::None));
    let open = d.app.open.map(|i| d.app.project.nodes[i].path.clone());
    assert_eq!(open, Some(want));
}

#[test]
fn the_delete_box_is_answered_with_the_mouse() {
    let root = book("delete-click", true);
    let scene = first_scene(&root);
    let mut d = Desk::open(root, 120, 35);
    // The × in the corner and the hint both keep it.
    for way_out in ["×", "Esc keep it"] {
        d.key(KeyCode::Char('d'));
        assert!(matches!(d.app.overlay, Overlay::Confirm { .. }));
        // Nothing is said yes to by a click that misses.
        d.click_on("Nothing is written in it yet");
        assert!(matches!(d.app.overlay, Overlay::Confirm { .. }));
        d.click_on(way_out);
        assert!(matches!(d.app.overlay, Overlay::None), "{way_out}");
        assert!(scene.exists());
    }
    d.key(KeyCode::Char('d'));
    d.click_on("y delete");
    assert!(matches!(d.app.overlay, Overlay::None));
    assert!(!scene.exists(), "it went to the Trash");
}

#[test]
fn a_click_on_the_other_line_of_a_sprint_types_there() {
    let mut d = Desk::open(book("sprint-click", true), 100, 30);
    d.app.run_action(palette::Action::StartSprint);
    d.draw();
    d.typed("400");
    d.click_on("on the timer");
    d.typed("25");
    // A click on the line that's typed in already changes nothing.
    d.click_on("on the timer");
    let Overlay::Sprint { words, minutes, .. } = &d.app.overlay else {
        panic!("the box is up")
    };
    assert_eq!((words.as_str(), minutes.as_str()), ("400", "25"));
}

#[test]
fn the_words_that_narrow_the_notes_are_mended_in_the_middle() {
    let root = book("notes-caret", true);
    fs::write(
        first_scene(&root),
        "The gravel. %% check the gravel %% And TK the ferry.\n",
    )
    .unwrap();
    let mut d = Desk::open(root, 120, 35);
    d.ctrl('t');
    assert!(
        d.shows("NOTES TO YOURSELF · 1 note · 1 TK"),
        "{}",
        d.screen()
    );
    d.typed("gavel");
    assert!(d.shows("None of them has those words"), "{}", d.screen());
    d.keys(&[KeyCode::Home, KeyCode::Right]);
    d.typed("r");
    assert!(d.shows("check the gravel"), "{}", d.screen());
    d.click_on("check the gravel");
    assert!(matches!(d.app.overlay, Overlay::None));
    assert!(d.app.focus == Focus::Editor);
}

#[test]
fn review_find_scrolls_to_wide_search_caret() {
    let mut d = Desk::open(book("review-find-width", true), 55, 16);
    d.ctrl('f');
    d.typed(&"界é".repeat(35));
    for _ in 0..2 {
        d.typed("Q");
        assert!(d.shows("Q█"), "{}", d.rows().join("\n"));
        d.ctrl('f');
    }
}

#[test]
fn review_modal_text_keys() {
    let mut d = Desk::open(book("review-modal-edit", true), 80, 24);
    d.ctrl('k');
    d.typed("ave");
    d.key(KeyCode::Home);
    d.typed("s");
    assert!(matches!(&d.app.overlay, Overlay::Palette{query,..} if query == "save"));
    d.key(KeyCode::Esc);
    d.ctrl('f');
    d.ctrl('f');
    d.typed("ats");
    d.key(KeyCode::Home);
    d.typed("c");
    assert!(matches!(&d.app.overlay, Overlay::FindBook{query,..} if query == "cats"));
    d.app.open_look(None);
    for _ in 0..7 {
        d.key(KeyCode::Down);
    }
    assert!(d.app.overlay_takes_text());
    d.typed("AB");
    d.key(KeyCode::Left);
    d.typed("C");
    assert!(
        matches!(&d.app.overlay, Overlay::Look{look,..} if look.header_keyword.ends_with("ACB"))
    );
}

#[test]
fn review_context_help_returns_to_filtered_palette() {
    let mut d = Desk::open(book("review-help-back", true), 55, 16);
    d.ctrl('k');
    d.typed("save");
    d.key(KeyCode::Left);
    let caret = d.app.caret;
    let back = d.app.overlay.clone();
    d.key(KeyCode::F(1));
    assert!(matches!(d.app.overlay, Overlay::Help { reading: true, .. }));
    d.key(KeyCode::F(1));
    assert_eq!(d.app.overlay, back);
    assert_eq!(d.app.caret, caret);
}

#[test]
fn review_empty_page_names_the_next_action() {
    let root = book("review-empty", true);
    fs::remove_dir_all(root.join("manuscript")).unwrap();
    fs::create_dir(root.join("manuscript")).unwrap();
    let mut d = Desk::open(root, 120, 35);
    d.app.open = None;
    d.draw();
    assert!(d.shows("press n for a new scene"));
    let i = d
        .app
        .project
        .nodes
        .iter()
        .position(|n| n.kind == project::Kind::Scene)
        .unwrap();
    d.app.open = Some(i);
    d.app.editor = grimoire_core::editor::Editor::from_text("");
    d.app.project.nodes[i].disk.unavailable = Some(project::Unavailable::icloud());
    d.draw();
    assert!(d.shows("available offline"));
    assert!(d.shows("iCloud"));
}

#[test]
fn review_note_rename_keeps_a_distinctive_short_name() {
    let root = book("review-short-note", true);
    let note = root.join("characters/01-Courier.md");
    fs::write(&note, "---\ntitle: Mara Vess\n---\nA courier.").unwrap();
    let scene = first_scene(&root);
    fs::write(&scene, "[[Vess]] waited.").unwrap();
    let mut d = Desk::open(root, 120, 35);
    let i = d
        .app
        .project
        .nodes
        .iter()
        .position(|n| n.path == note)
        .unwrap();
    d.app.reveal(i);
    d.key(KeyCode::Char('r'));
    d.typed("Finch");
    d.key(KeyCode::Enter);
    assert_eq!(
        fs::read_to_string(scene).unwrap(),
        "[[characters/01-Finch|Vess]] waited."
    );
}

#[test]
fn review_key_aliases_act_in_the_documented_context() {
    let mut d = Desk::open(book("review-aliases", true), 120, 35);
    d.key(KeyCode::Delete);
    assert!(matches!(d.app.overlay, Overlay::Confirm { .. }));
    d.key(KeyCode::F(9));
    assert!(matches!(d.app.overlay, Overlay::Confirm { .. }));
    d.key(KeyCode::Esc);
    d.key(KeyCode::Tab);
    d.typed("one two");
    d.press(key_named("Alt-B"));
    assert_eq!(d.app.editor.cx, 4);
    d.press(key_named("Alt-F"));
    assert_eq!(d.app.editor.cx, 7);
    d.press(key_named("Alt-B"));
    d.press(key_named("Alt-D"));
    assert_eq!(d.app.editor.lines[0], "one ");

    // Discover all Alt-letter edits through the desktop key router.
    let mut bindings = Vec::new();
    for letter in 'a'..='z' {
        d.app.editor = grimoire_core::editor::Editor::from_text("one two three");
        d.app.editor.place(0, 4);
        d.press(KeyEvent::new(KeyCode::Char(letter), KeyModifiers::ALT));
        if d.app.editor.cx != 4 || d.app.editor.lines[0] != "one two three" {
            bindings.push(format!("Alt-{}", letter.to_ascii_uppercase()));
        }
    }
    let mut documented: Vec<_> = help::table_keys(help::TOPICS[help::index("keys")].body)
        .into_iter()
        .filter(|(section, key)| {
            section == "The page"
                && key
                    .strip_prefix("Alt-")
                    .is_some_and(|s| s.len() == 1 && s.as_bytes()[0].is_ascii_alphabetic())
        })
        .map(|(_, key)| key)
        .collect();
    documented.sort();
    assert_eq!(bindings, documented);
    for focus in [
        Focus::Tree,
        Focus::Editor,
        Focus::Codex,
        Focus::Beside,
        Focus::Clearing,
        Focus::Music,
    ] {
        d.app.focus = focus;
        d.key(KeyCode::F(9));
        assert!(matches!(d.app.overlay, Overlay::Themes { .. }));
        d.key(KeyCode::Esc);
    }
}

#[test]
fn review_shelf_finds_copied_books_and_renames_the_current_title() {
    let mut d = Desk::open(book("review-shelf-titles", true), 120, 35);
    let shelf = d.root.join("shelf");
    for folder in ["North", "South"] {
        let root = shelf.join(folder);
        fs::create_dir_all(root.join("manuscript")).unwrap();
        fs::write(root.join("novel.toml"), "title = 'Twins'").unwrap();
    }
    d.app.books_home = shelf;
    d.app.run_action(palette::Action::OpenBook);
    d.draw();
    assert!(d.shows("North") && d.shows("South"));
    assert_eq!(d.rows().iter().filter(|r| r.contains("Twins")).count(), 2);
    d.key(KeyCode::Esc);
    d.app.run_action(palette::Action::RenameBook);
    d.draw();
    assert!(d.shows(&d.app.project.meta.title));
    d.key(KeyCode::End);
    d.typed(" Revised");
    d.key(KeyCode::Enter);
    assert!(
        Project::load(&d.root)
            .unwrap()
            .meta
            .title
            .ends_with(" Revised")
    );
    fs::write(d.root.join("novel.toml"), "broken [").unwrap();
    d.app.run_action(palette::Action::RenameBook);
    d.typed("!");
    d.key(KeyCode::Enter);
    assert!(matches!(d.app.overlay, Overlay::RenameBook { .. }));
    assert_eq!(
        fs::read_to_string(d.root.join("novel.toml")).unwrap(),
        "broken ["
    );
}

#[test]
fn review_rainbow_final_contrast_through_the_cycle() {
    let theme = theme::presets()
        .into_iter()
        .find(|t| t.is_rainbow())
        .unwrap();
    for phase in 0..360 {
        let mut buf = ratatui::buffer::Buffer::empty(ratatui::layout::Rect::new(0, 0, 2, 1));
        buf[(0, 0)]
            .set_symbol("X")
            .set_fg(theme.accent)
            .set_bg(theme.sel);
        buf[(1, 0)]
            .set_symbol("Y")
            .set_fg(theme.sel)
            .set_bg(theme.accent);
        ui::keep_highlights_legible(&mut buf, &theme, Some(phase as f32));
        for cell in &buf.content {
            assert!(theme::contrast(cell.fg, cell.bg).unwrap() >= ui::LEGIBLE);
        }
    }
}

#[test]
fn review_failed_move_rollback_preserves_both_folders_and_can_reopen() {
    let root = book("review-move-rollback", true);
    let mut d = Desk::open(root.clone(), 120, 35);
    let dest = root.with_extension("moved");
    fs::rename(&root, &dest).unwrap();
    fs::create_dir(&root).unwrap();
    fs::write(root.join("arrival"), "keep").unwrap();
    d.app.move_reopen_failed(&root, &dest, "reopen failed");
    assert!(d.app.msg.contains(dest.to_str().unwrap()) && d.app.msg.contains("present"));
    assert_eq!(d.app.moved_book.as_ref(), Some(&dest));
    d.app.moved_book_key(Key::Char('o'));
    assert_eq!(d.app.last_opened.as_deref(), dest.to_str());
    d.app.moved_book_key(Key::Enter);
    assert_eq!(d.app.project.root, dest);
    assert!(d.app.moved_book.is_none());
    assert!(root.join("arrival").is_file());
    fs::remove_dir_all(dest).unwrap();
}

#[test]
fn the_details_of_a_scene_are_filled_in_with_the_mouse() {
    let root = book("details-mouse", true);
    let scene = first_scene(&root);
    let mut d = Desk::open(root, 100, 30);
    d.app.run_action(palette::Action::Details);
    d.draw();
    // A word that's in view is chosen by clicking it, both ways.
    d.click_on("done");
    d.click_on("revised");
    // A click anywhere on another row picks it, and typing goes there.
    d.click_on("Point of view");
    d.typed("Wren");
    d.click_on("left out");
    d.click_on("Enter save");
    assert!(d.status().contains("details saved"), "{}", d.status());
    d.app.commit_saves();
    let text = fs::read_to_string(&scene).unwrap();
    for want in ["status: revised", "pov: Wren", "compile: false"] {
        assert!(text.contains(want), "{want} in {text}");
    }
}

#[test]
fn a_click_on_an_older_version_shows_it_and_changes_nothing() {
    let root = book("history-mouse", true);
    let scene = first_scene(&root);
    let now = fs::read_to_string(&scene).unwrap();
    for words in ["The first go.", "The second go.", "The third go."] {
        grimoire_core::history::snapshot(&root, &scene, words, None).unwrap();
    }
    let mut d = Desk::open(root, 120, 35);
    d.app.run_action(palette::Action::History);
    d.draw();
    assert!(d.shows("3 versions"), "{}", d.screen());
    let (x, y) = d.place("Today").expect("the oldest is the last row");
    d.click(x, y);
    d.click(x, y);
    let Overlay::History { versions, sel, .. } = &d.app.overlay else {
        panic!("the box is still up")
    };
    assert_eq!(*sel, 2);
    assert!(d.shows(versions[2].body().trim()), "{}", d.screen());
    d.click_on("Esc close");
    assert_eq!(fs::read_to_string(&scene).unwrap(), now);
}

#[test]
fn a_colour_being_typed_stays_on_its_own_row_when_another_is_clicked() {
    let mut d = Desk::open(book("custom-mouse", true), 100, 30);
    d.key(KeyCode::F(9));
    d.keys(&[KeyCode::Up, KeyCode::Enter]);
    let sun = theme::ROLES.iter().position(|r| *r == "sun").unwrap();
    let before = d.app.theme.role(sun - 1);
    d.typed("ff8800");
    d.click_on("sun and lamps");
    assert!(
        matches!(d.app.overlay, Overlay::Custom { field, .. } if field == sun),
        "the clicked row is picked"
    );
    assert_eq!(d.app.theme.role(sun - 1), before);
    assert_eq!(theme::hex_of(d.app.theme.role(0)), "#ff8800");
    // The arrows of a pick change it.
    let world = d.app.theme.world().to_string();
    let (x, y) = d.place("timer scene").unwrap();
    d.click(x + 14, y);
    assert_ne!(d.app.theme.world(), world);
}

#[test]
fn a_theme_is_tried_with_one_click_and_kept_with_the_next() {
    let mut d = Desk::open(book("theme-mouse", true), 100, 40);
    d.key(KeyCode::F(9));
    d.click_on("Nord");
    assert_eq!(d.app.theme.name, "Nord");
    assert!(matches!(d.app.overlay, Overlay::Themes { .. }), "still up");
    d.click_on("Nord");
    assert!(matches!(d.app.overlay, Overlay::None), "kept");
    assert_eq!(d.app.theme.name, "Nord");
}

/// Three scenes' worth of a name, some of it inside a longer word.
fn a_book_with_maras(tag: &str) -> PathBuf {
    let root = book(tag, true);
    let scene = first_scene(&root);
    let text = fs::read_to_string(&scene).unwrap();
    fs::write(&scene, format!("{text}Mara saw Mara.\nMara left.\n")).unwrap();
    let next = scene.with_file_name("02-Scene-Two.md");
    let text = fs::read_to_string(&next).unwrap();
    fs::write(&next, format!("{text}She was called Tamara once.\n")).unwrap();
    root
}

#[test]
fn a_click_on_something_found_in_the_book_goes_there() {
    let mut d = Desk::open(a_book_with_maras("find-mouse"), 120, 40);
    d.key(KeyCode::Char('/'));
    d.typed("Mara");
    assert!(d.shows("3 matches in 1 scene"), "{}", d.screen());
    d.click_on("Mara left.");
    assert!(matches!(d.app.overlay, Overlay::None));
    assert!(d.app.msg.starts_with("match 3 of 3"), "{}", d.app.msg);
    assert_eq!(d.app.editor.selected_text().as_deref(), Some("Mara"));
}

#[test]
fn a_word_that_only_comes_close_is_one_click_away() {
    let mut d = Desk::open(a_book_with_maras("find-close"), 120, 40);
    // In the whole book.
    d.key(KeyCode::Char('/'));
    d.typed("mara");
    assert!(d.shows("no matches"), "{}", d.screen());
    assert!(d.shows("4 come close: untick a box"), "{}", d.screen());
    d.click_on("same capitals");
    assert!(d.shows("3 matches in 1 scene"), "{}", d.screen());
    d.click_on("whole words only");
    assert!(d.shows("4 matches in 2 scenes"), "{}", d.screen());
    d.key(KeyCode::Esc);
    // And in one scene, with the same two boxes.
    let two = first_scene(&d.root).with_file_name("02-Scene-Two.md");
    d.app.run_action(palette::Action::Open(two));
    d.app.toggle_find_opt(true);
    d.ctrl('f');
    d.typed("mara");
    assert!(d.shows("no matches"), "{}", d.screen());
    assert!(d.shows("1 comes close: untick a box"), "{}", d.screen());
    d.click_on("whole words only");
    assert!(d.shows("1 of 1"), "{}", d.screen());
}

#[test]
fn a_click_on_the_other_field_of_find_types_there() {
    for (w, h) in [(120, 35), (80, 24)] {
        let mut d = Desk::open(a_book_with_maras("find-fields"), w, h);
        d.app
            .run_action(palette::Action::Open(first_scene(&d.root)));
        d.ctrl('f');
        d.typed("Mar");
        d.key(KeyCode::Tab);
        d.typed("Wre");
        d.click_on("Find  ");
        d.typed("a");
        d.click_on("Replace with");
        d.typed("n");
        let Overlay::Find { query, with, .. } = &d.app.overlay else {
            panic!("the bar is still up")
        };
        assert_eq!((query.as_str(), with.as_deref()), ("Mara", Some("Wren")));
        d.click_on("all in this scene");
        let text = fs::read_to_string(first_scene(&d.root)).unwrap();
        assert!(d.app.editor.text().contains("Wren saw Wren."), "{text}");
    }
}

#[test]
fn replacing_everywhere_is_asked_first_and_answered_with_the_mouse() {
    let mut d = Desk::open(a_book_with_maras("find-all"), 120, 40);
    let scene = first_scene(&d.root);
    let before = fs::read_to_string(&scene).unwrap();
    d.key(KeyCode::Char('/'));
    d.typed("Mara");
    d.key(KeyCode::Tab);
    d.typed("Wren");
    let ask = "Replace 3 matches in 1 scene with “Wren”?";
    d.click_on("replace all");
    assert!(d.said().contains(ask), "{}", d.screen());
    d.click_on("Esc not now");
    assert!(!d.said().contains(ask), "{}", d.screen());
    assert_eq!(fs::read_to_string(&scene).unwrap(), before);
    d.click_on("replace all");
    d.click_on("y replace all 3");
    let after = fs::read_to_string(&scene).unwrap();
    assert!(after.contains("Wren saw Wren.\nWren left."), "{after}");
}

#[test]
fn the_match_you_are_on_stands_out_and_the_desk_keeps_its_keys_to_itself() {
    let mut d = Desk::open(a_book_with_maras("find-here"), 120, 35);
    d.app
        .run_action(palette::Action::Open(first_scene(&d.root)));
    d.draw();
    assert!(d.status().contains("Esc menu"), "{}", d.status());
    d.ctrl('f');
    d.typed("Mara");
    let t = d.app.colours();
    let ground = |d: &Desk, x: u16, y: u16| d.term.backend().buffer()[(x, y)].bg;
    let (x, y) = d.place("Mara saw Mara.").unwrap();
    // One is found, the other is the one you're on.
    let two = [ground(&d, x, y), ground(&d, x + 9, y)];
    assert!(two.contains(&t.accent), "{two:?}");
    assert!(two.contains(&t.wash(t.sun)), "{two:?}");
    // The words are picked while the bar is up, but copying isn't on offer.
    assert!(!d.status().contains("copy"), "{}", d.status());
    assert!(!d.status().contains("Esc"), "{}", d.status());
    d.key(KeyCode::Esc);
    assert!(d.status().contains("Ctrl-C copy"), "{}", d.status());
}
