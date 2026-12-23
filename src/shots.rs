//! The pictures of Grimoire, drawn by the real interface.
//!
//! `GRIMOIRE_SHOTS=<file.json> cargo test --locked shots -- --ignored` lays
//! out the example book, drives the desk into each scene below, and writes
//! every frame as cells (symbol, colours, style) for `tools/screenshots.py`
//! to paint. Nothing reads or writes ~/.config, and nothing makes a sound.

use super::*;
use crate::app::{Overlay, Setup};
use crate::music::{Repeat, State as MusicState, Track};
use crate::palette::Action;
use chrono::{Duration as Days, Local};
use grimoire_core::project::ProjectMeta;
use grimoire_core::settings::Settings;
use grimoire_core::{days, history, novel_toml, submission};
use ratatui::Terminal;
use ratatui::backend::TestBackend;
use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier};
use std::fs;
use std::path::Path;
use std::time::{Duration, SystemTime};

/// How big the window is in every picture of a whole one.
const W: u16 = 120;
const H: u16 = 35;

/// The scene the book opens on, and its last paragraph.
const FIRST: &str = "manuscript/01-Act-One/01-Down-the-Rabbit-Hole/01-A-Rabbit-with-a-Watch.md";
const LAST_WORDS: &str = "In another moment down went Alice after it, never once considering \
                          how in the world she was to get out again.";

/// The example, laid out at `root` as if somebody had been writing in it.
fn lay_out(root: &Path) {
    example::lay_out(root).unwrap();
    // A title page's contact block, plainly made up.
    set(root, |meta| {
        meta.contact = submission::Contact {
            legal_name: "Charles L. Dodgson".into(),
            address: vec!["1 Riverbank".into(), "Wonderland".into()],
            phone: "555-0142".into(),
            email: "dodgson@example.com".into(),
            agent: Vec::new(),
        };
    });
    fs::write(root.join(".grimoire/progress.toml"), "").unwrap();
}

fn set(root: &Path, change: impl FnOnce(&mut ProjectMeta)) {
    let was = Project::load(root).unwrap().meta;
    let mut now = was.clone();
    change(&mut now);
    novel_toml::save(root, &was, &now).unwrap();
}

/// The first scene with other words in it.
fn first_with(root: &Path, from: &str, to: &str) -> String {
    let text = fs::read_to_string(root.join(FIRST)).unwrap();
    assert!(text.contains(from), "{from:?} isn't in the first scene");
    text.replace(from, to)
}

/// Eight weeks of evenings behind the book, and a day it should be done by.
fn evenings(root: &Path) {
    let today = Local::now().date_naive();
    set(root, |meta| meta.finish_by = Some(today + Days::days(12)));
    let words = |back: i64| {
        let evening = [620, 0, 480, 710, 0, 900, 350][(back % 7) as usize];
        evening * [9, 11, 5, 12, 10, 0, 9, 8][(back / 7) as usize] / 10
    };
    let past = 1..56;
    let mut total =
        Project::load(root).unwrap().total_words() as i64 - past.clone().map(words).sum::<i64>();
    for back in past.rev() {
        let written = words(back);
        total += written;
        if written > 0 {
            let date = today - Days::days(back);
            let total = total as usize;
            days::record(
                root,
                days::Day {
                    date,
                    total,
                    written,
                },
            )
            .unwrap();
        }
    }
}

/// Earlier versions of the first scene, as typing and saving leaves them.
fn earlier(root: &Path) {
    let dir = history::dir_for(root, &root.join(FIRST));
    fs::create_dir_all(&dir).unwrap();
    let now = Local::now();
    for (back, text) in [
        (
            Days::days(2),
            first_with(root, &format!("\n{LAST_WORDS}\n"), ""),
        ),
        (
            Days::hours(20),
            first_with(
                root,
                LAST_WORDS,
                "Down went Alice after it, and never thought how she was to get out again.",
            ),
        ),
    ] {
        let name = (now - back).format("%Y-%m-%d_%H%M%S.md").to_string();
        fs::write(dir.join(name), text).unwrap();
    }
}

struct Shot {
    app: App,
    term: Terminal<TestBackend>,
    armed: bool,
    /// Everything made for this picture is in here.
    home: PathBuf,
}

impl Shot {
    /// A folder of its own for each picture.
    fn home(tag: &str) -> PathBuf {
        let name = format!("grimoire-shots-{tag}-{}", std::process::id());
        let home = std::env::temp_dir().join(name);
        let _ = fs::remove_dir_all(&home);
        fs::create_dir_all(&home).unwrap();
        home
    }

    fn setup(home: &Path, theme: &str, music: bool) -> Setup {
        Setup {
            music: music::Config {
                enabled: music,
                ..music::Config::default()
            },
            theme: theme::presets()
                .into_iter()
                .find(|t| t.name == theme)
                .unwrap_or_else(|| panic!("no theme {theme}")),
            settings: Settings::default(),
            config: home.join("config"),
            background: false,
        }
    }

    fn of(app: App, home: PathBuf, w: u16, h: u16) -> Shot {
        let mut s = Shot {
            app,
            term: Terminal::new(TestBackend::new(w, h)).unwrap(),
            armed: false,
            home,
        };
        s.app.home = Some(s.home.clone());
        s.app.frame = 57;
        s.draw();
        s
    }

    /// The first start, when there's no book yet.
    fn door(tag: &str, theme: &str) -> Shot {
        let home = Self::home(tag);
        let app = App::welcome(
            Self::setup(&home, theme, false),
            home.join("Grimoire Books"),
        );
        Self::of(app.unwrap(), home, W, H)
    }

    /// The desk in the middle of a morning's writing.
    fn new(tag: &str, theme: &str) -> Shot {
        Self::with(tag, theme, (W, H), |_| {})
    }

    /// The same, after `first` has done something to the book's files.
    fn with(tag: &str, theme: &str, (w, h): (u16, u16), first: impl FnOnce(&Path)) -> Shot {
        let home = Self::home(tag);
        let root = home.join("Alice in Wonderland");
        lay_out(&root);
        first(&root);
        let setup = Self::setup(&home, theme, true);
        let mut app = App::with(Project::load(&root).unwrap(), setup).unwrap();
        // A song playing, repeat on, some of the day's words written.
        app.music.state = MusicState::Playing(Track {
            title: "Low Tide".into(),
            artist: "The Harbour Lights".into(),
            progress: 131.0,
            duration: 244.0,
            playing: true,
        });
        app.music.modes.repeat = Some(Repeat::All);
        app.music.modes.volume = Some(100);
        app.baseline = app.project.total_words().saturating_sub(412);
        app.pomo.run_for_shots(Duration::from_secs(12 * 60 + 20));
        Self::of(app, home, w, h)
    }

    fn draw(&mut self) {
        let app = &mut self.app;
        self.term.draw(|f| ui::draw(f, app)).unwrap();
    }

    fn key(&mut self, code: KeyCode) {
        let key = KeyEvent::new(code, KeyModifiers::NONE);
        on_key(&mut self.app, key, &mut self.armed);
        self.draw();
    }

    fn typed(&mut self, words: &str) {
        for c in words.chars() {
            self.key(KeyCode::Char(c));
        }
    }

    fn run(&mut self, action: Action) {
        self.app.run_action(action);
        self.draw();
    }

    /// `key` until the screen says `words`.
    fn until(&mut self, words: &str, key: KeyCode) {
        for _ in 0..40 {
            if self.shows(words) {
                return;
            }
            self.key(key);
        }
        panic!("{words:?} never came:\n{}", self.text_rows().join("\n"));
    }

    /// Esc, until there's no box left.
    fn until_closed(&mut self) {
        while !matches!(self.app.overlay, Overlay::None) {
            self.key(KeyCode::Esc);
        }
    }

    fn visualizer(&mut self) {
        self.app.pane_mode = scene::Mode::Visualizer;
        let n = self.app.viz.levels.len();
        let levels: Vec<f32> = (0..n)
            .map(|i| {
                let x = i as f32 / n as f32;
                (0.25 + 0.55 * (x * 9.0).sin().abs() * (1.0 - 0.6 * x) + 0.12 * (x * 23.0).cos())
                    .clamp(0.05, 0.95)
            })
            .collect();
        let peaks = levels.iter().map(|l| (l + 0.14).min(1.0)).collect();
        self.app.viz.set_for_shots(levels, peaks);
        self.draw();
    }

    /// Where `needle` is on the page.
    fn at(&self, needle: &str) -> (u16, u16) {
        let buf = self.term.backend().buffer();
        let n: Vec<char> = needle.chars().collect();
        for y in 0..buf.area.height {
            let row: Vec<char> = (0..buf.area.width)
                .map(|x| buf[(x, y)].symbol().chars().next().unwrap_or(' '))
                .collect();
            for x in 31..row.len().saturating_sub(n.len()) {
                if row[x..x + n.len()] == n[..] {
                    return (x as u16, y);
                }
            }
        }
        panic!("{needle:?} not on screen");
    }

    fn text_rows(&self) -> Vec<String> {
        let buf = self.term.backend().buffer();
        (0..buf.area.height)
            .map(|y| (0..buf.area.width).map(|x| buf[(x, y)].symbol()).collect())
            .collect()
    }

    fn shows(&self, s: &str) -> bool {
        self.text_rows().iter().any(|r| r.contains(s))
    }

    fn row_with(&self, s: &str) -> String {
        self.text_rows()
            .into_iter()
            .find(|r| r.contains(s))
            .unwrap_or_default()
    }

    /// The frame as JSON: `crop` is the part to cut out for a grid, if any.
    fn json(&self, name: &str, crop: Option<Rect>) -> String {
        let buf = self.term.backend().buffer();
        let hex = |c: Color| match c {
            Color::Rgb(r, g, b) => format!("\"#{r:02x}{g:02x}{b:02x}\""),
            _ => "null".into(),
        };
        let mut rows = Vec::new();
        for y in 0..buf.area.height {
            let mut cells = Vec::new();
            for x in 0..buf.area.width {
                let c = &buf[(x, y)];
                let m = c.modifier;
                let style = (m.contains(Modifier::BOLD) as u8)
                    | (m.contains(Modifier::ITALIC) as u8) << 1
                    | (m.contains(Modifier::UNDERLINED) as u8) << 2;
                let sym = c.symbol().replace('\\', "\\\\").replace('"', "\\\"");
                cells.push(format!("[\"{sym}\",{},{},{style}]", hex(c.fg), hex(c.bg)));
            }
            rows.push(format!("[{}]", cells.join(",")));
        }
        let crop = crop.map_or("null".into(), |r| {
            format!("[{},{},{},{}]", r.x, r.y, r.width, r.height)
        });
        let caret = match self.term.backend() {
            b if b.cursor_visible() => {
                format!("[{},{}]", b.cursor_position().x, b.cursor_position().y)
            }
            _ => "null".into(),
        };
        // What the window's title says.
        let theme = self.app.theme.name.replace('"', "\\\"");
        let title = match self.app.no_book() {
            true => theme.clone(),
            false => format!("{} · {theme}", self.app.project.meta.title),
        };
        format!(
            "{{\"name\":\"{name}\",\"title\":\"{title}\",\"theme\":\"{theme}\",\"w\":{},\"h\":{},\"crop\":{crop},\"caret\":{caret},\"rows\":[{}]}}",
            buf.area.width,
            buf.area.height,
            rows.join(",")
        )
    }

    /// The timer's pane, or the visualizer's, with its frame.
    fn pane(&self) -> Rect {
        let r = self.app.rect_scene;
        Rect::new(
            r.x.saturating_sub(1),
            r.y.saturating_sub(1),
            r.width + 2,
            r.height + 2,
        )
    }
}

impl Drop for Shot {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.home);
    }
}

#[test]
#[ignore]
fn shots() {
    let Ok(out) = std::env::var("GRIMOIRE_SHOTS") else {
        return;
    };
    let mut frames = Vec::new();

    // The first start.
    let s = Shot::door("first", "Grimoire");
    frames.push(s.json("welcome", None));

    // The desk, writing, in the house theme.
    let mut s = Shot::new("desk", "Lost Forest");
    s.key(KeyCode::Tab);
    frames.push(s.json("desk", None));

    // Rainbow, mid-session.
    let mut s = Shot::new("rainbow", "Rainbow");
    s.key(KeyCode::Tab);
    frames.push(s.json("rainbow", None));

    // Custom: Kanagawa's world with Synthwave '84's visualizer.
    let mut s = Shot::new("custom", "Lost Forest");
    s.key(KeyCode::F(9));
    s.until("▸ Custom…", KeyCode::Up);
    s.key(KeyCode::Enter);
    assert!(matches!(s.app.overlay, Overlay::Custom { .. }));
    for (row, want) in [("timer", "Kanagawa"), ("visualizer", "Synthwave '84")] {
        s.until(&format!("▸ {row}"), KeyCode::Down);
        for _ in 0..24 {
            if s.row_with(&format!("▸ {row}")).contains(want) {
                break;
            }
            s.key(KeyCode::Right);
        }
        assert!(s.row_with(&format!("▸ {row}")).contains(want));
    }
    s.visualizer();
    frames.push(s.json("custom", None));

    // Focus mode.
    let mut s = Shot::new("focus", "Kanagawa");
    s.key(KeyCode::Tab);
    s.app.toggle_focus_mode();
    s.draw();
    frames.push(s.json("focus", None));

    // The menu, in one of its groups, saying what a row does.
    let mut s = Shot::new("menu", "Tokyo Night");
    s.key(KeyCode::Tab);
    s.key(KeyCode::Esc);
    s.key(KeyCode::Down);
    s.key(KeyCode::Enter);
    s.until("▸ Show repeated words", KeyCode::Down);
    frames.push(s.json("menu", None));

    // Progress, with a day to be done by.
    let mut s = Shot::with("progress", "Dracula", (W, H), evenings);
    s.key(KeyCode::Tab);
    s.run(Action::Progress);
    frames.push(s.json("progress", None));

    // Goals.
    let mut s = Shot::with("goals", "Gruvbox Dark", (W, H), evenings);
    s.key(KeyCode::Tab);
    s.run(Action::Goals);
    s.key(KeyCode::Down);
    frames.push(s.json("goals", None));

    // Bringing in a draft: the ones it found.
    let mut s = Shot::new("files", "Nord");
    for (days, file) in [
        (0, "Documents/The Long Night.docx"),
        (3, "Documents/Harbour stories/The Ferry.docx"),
        (9, "Downloads/The Long Night, with Ada's notes.docx"),
        (41, "Desktop/Salt Road, chapters 1 to 6.docx"),
        (12, "Documents/Harbour stories/ideas.md"),
        (70, "Documents/old laptop/first try.txt"),
    ] {
        let path = s.home.join(file);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, "It was dark by four.\n").unwrap();
        let day = SystemTime::now() - Duration::from_secs(days * 86_400);
        let file = fs::File::options().write(true).open(&path).unwrap();
        file.set_modified(day).unwrap();
    }
    s.key(KeyCode::Tab);
    s.run(Action::BringInDraft);
    frames.push(s.json("files", None));

    // The corkboard.
    let mut s = Shot::new("board", "Everforest");
    s.key(KeyCode::Char('b'));
    s.key(KeyCode::Right);
    frames.push(s.json("board", None));

    // Starting a new book.
    let mut s = Shot::new("new-book", "One Dark");
    s.key(KeyCode::Tab);
    s.run(Action::NewBook);
    s.typed("The Long Night");
    s.key(KeyCode::Down);
    frames.push(s.json("new-book", None));

    // The help, opened with F1 from the page: on the topic for writing.
    let mut s = Shot::new("help", "Catppuccin Mocha");
    s.key(KeyCode::Tab);
    s.key(KeyCode::F(1));
    assert!(matches!(s.app.overlay, Overlay::Help { .. }));
    frames.push(s.json("help", None));

    // Click a misspelt word.
    let mut s = Shot::with("spelling", "Rosé Pine", (W, H), |root| {
        let text = first_with(root, "remarkable in that", "remarkible in that");
        fs::write(root.join(FIRST), text).unwrap();
    });
    s.app.load_speller_now();
    s.key(KeyCode::Tab);
    let (x, y) = s.at("remarkible");
    s.app.on_click(x + 1, y);
    s.draw();
    frames.push(s.json("spelling", None));

    // An earlier version of a scene, beside what's in it now.
    let mut s = Shot::with("history", "Night Owl", (W, H), earlier);
    s.key(KeyCode::Tab);
    s.run(Action::History);
    s.key(KeyCode::Down);
    frames.push(s.json("history", None));

    // The export box, author details filled in.
    let mut s = Shot::new("export", "Grimoire");
    s.key(KeyCode::Tab);
    s.run(Action::Export);
    frames.push(s.json("export", None));

    // A copy that Dropbox left beside its scene, being settled.
    let mut s = Shot::with("conflicts", "Ayu Mirage", (W, H), |root| {
        let theirs = first_with(
            root,
            "Alice was beginning to get very tired of sitting by her sister on the bank, \
             and of having nothing to do",
            "Alice was sitting by her sister on the bank, very tired of having nothing to do",
        );
        let name = FIRST.replace(".md", " (Ada's conflicted copy 2026-12-22).md");
        fs::write(root.join(name), theirs).unwrap();
    });
    s.key(KeyCode::Tab);
    s.run(Action::Conflicts);
    s.key(KeyCode::Enter);
    frames.push(s.json("conflicts", None));

    // The book kept for the page renders (manuscript and paperback PDFs): it
    // goes into a folder that isn't there yet.
    if let Ok(dir) = std::env::var("GRIMOIRE_SHOTS_BOOK") {
        lay_out(Path::new(&dir));
    }

    // Every theme's timer and visualizer, for the grids.
    for t in theme::presets() {
        let mut s = Shot::with("grid", &t.name, (W, 42), |_| {});
        let pane = s.pane();
        frames.push(s.json(&format!("pomodoro/{}", t.name), Some(pane)));
        s.visualizer();
        let pane = s.pane();
        frames.push(s.json(&format!("visualizer/{}", t.name), Some(pane)));
    }

    // The desk in every theme, for the theme switchers on the site and in
    // the README.
    for t in theme::presets() {
        let mut s = Shot::new("theme", &t.name);
        s.key(KeyCode::Tab);
        frames.push(s.json(&format!("theme/{}", t.name), None));
    }

    fs::write(out, format!("[{}]", frames.join(",\n"))).unwrap();
}

/// The film for the README and the site: the first start, the example book, a
/// sentence being written, the menu, the board, the themes going by, and the
/// progress page. Each frame is the real interface, drawn here, with how long
/// to hold it.
///
///     GRIMOIRE_DEMO=/tmp/demo.json cargo test --locked demo -- --ignored
///     python3 tools/demo.py /tmp/demo.json assets/readme/demo
#[test]
#[ignore]
fn demo() {
    let Ok(out) = std::env::var("GRIMOIRE_DEMO") else {
        return;
    };
    let mut frames: Vec<String> = Vec::new();
    let mut hold = |s: &Shot, ms: u32| {
        frames.push(format!(
            "{{\"ms\":{ms},\"frame\":{}}}",
            s.json("demo", None)
        ));
    };

    // The first start: a warm door, and a book to look around in.
    let mut s = Shot::door("demo", "Grimoire");
    hold(&s, 2200);
    while !s.shows("▸ Look at an example book") {
        s.key(KeyCode::Down);
        hold(&s, 500);
    }
    hold(&s, 600);
    s.key(KeyCode::Enter);
    hold(&s, 2600);

    // The page for the first scene, without its last paragraph yet.
    let root = s.app.project.root.clone();
    let text = first_with(&root, &format!("\n{LAST_WORDS}\n"), "");
    fs::write(root.join(FIRST), text).unwrap();
    evenings(&root);
    s.app.reload_for_shots();
    s.app.baseline = s.app.project.total_words().saturating_sub(391);
    s.draw();
    while s.app.project.nodes[s.app.visible[s.app.sel]].title != "A Rabbit with a Watch" {
        s.key(KeyCode::Down);
        hold(&s, 260);
    }
    s.key(KeyCode::Enter);
    hold(&s, 900);

    // Writing: Carroll's own words, at the end of the scene.
    s.app.editor.cy = s.app.editor.lines.len() - 1;
    s.app.editor.cx = s.app.editor.lines[s.app.editor.cy].chars().count();
    s.draw();
    hold(&s, 900);
    s.key(KeyCode::Enter);
    let last = LAST_WORDS.chars().count() - 1;
    for (i, c) in LAST_WORDS.chars().enumerate() {
        s.key(KeyCode::Char(c));
        if i % 3 == 2 || i == last {
            s.app.frame += 1;
            s.draw();
            hold(&s, 70);
        }
    }
    s.app.commit_saves();
    s.draw();
    hold(&s, 1300);

    // Esc: everything in one place, and every row says what it does.
    s.key(KeyCode::Esc);
    hold(&s, 1700);
    s.key(KeyCode::Down);
    hold(&s, 1000);
    s.key(KeyCode::Enter);
    hold(&s, 600);
    while !s.shows("▸ Show repeated words") {
        s.key(KeyCode::Down);
        hold(&s, 380);
    }
    hold(&s, 2000);
    s.until_closed();

    // The board: every scene on a card.
    s.run(Action::Corkboard);
    hold(&s, 1500);
    for _ in 0..3 {
        s.key(KeyCode::Right);
        hold(&s, 420);
    }
    hold(&s, 900);
    s.until_closed();

    // The themes, each one live as it's highlighted, ending on Rainbow.
    s.run(Action::Themes);
    hold(&s, 700);
    for i in 0..24 {
        if s.shows("▸ Rainbow") {
            break;
        }
        s.key(KeyCode::Down);
        if i % 2 == 1 || s.shows("▸ Rainbow") {
            hold(&s, 420);
        }
    }
    hold(&s, 900);
    s.key(KeyCode::Enter);
    hold(&s, 900);

    // Progress: the weeks, the pace, and no streaks.
    s.run(Action::Progress);
    hold(&s, 3000);
    s.key(KeyCode::Esc);
    hold(&s, 1800);

    fs::write(&out, format!("[{}]", frames.join(","))).unwrap();
}
