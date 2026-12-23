//! The box that finds a draft or a book, so that nobody has to type a path.

use super::welcome::at_the_door;
use super::*;
use std::time::{Duration, SystemTime};

const DRAFT: &str = "# Chapter One\n\nIt was dark.\n\n# Chapter Two\n\nIt stayed dark.\n";

/// No book is open, and the home folder holds these files. The first one was
/// changed today, the next one yesterday, and so on.
fn home_with(tag: &str, w: u16, h: u16, files: &[&str]) -> Desk {
    let mut d = at_the_door(&format!("pick-{tag}"), w, h);
    d.app.home = Some(d.root.clone());
    for (days, file) in files.iter().enumerate() {
        let path = d.root.join(file);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, DRAFT).unwrap();
        let day = SystemTime::now() - Duration::from_secs(days as u64 * 86_400);
        let file = fs::File::options().write(true).open(&path).unwrap();
        file.set_modified(day).unwrap();
    }
    d
}

fn ask(d: &mut Desk, action: palette::Action) {
    d.app.run_action(action);
    d.draw();
}

fn asks_for_a_file(d: &Desk) -> bool {
    matches!(d.app.overlay, Overlay::Pick { .. })
}

/// The names in the list, from the top.
fn listed(d: &Desk) -> Vec<String> {
    let picking = d.app.picking.as_ref().expect("the box is open");
    let names: Vec<String> = picking.rows.iter().map(|f| f.name.clone()).collect();
    for name in &names {
        assert!(d.shows(name), "{name} can't be seen:\n{}", d.screen());
    }
    names
}

/// What the box says, without its frame, however it was broken into lines.
fn lines(d: &Desk) -> String {
    d.rows()
        .iter()
        .filter_map(|r| r.split('│').nth(1))
        .flat_map(str::split_whitespace)
        .collect::<Vec<_>>()
        .join(" ")
}

/// The row with the mark in front of it.
fn on(d: &Desk) -> String {
    d.rows()
        .iter()
        .find_map(|r| r.split_once("▸ "))
        .map(|(_, r)| r.split("  ").next().unwrap().trim().to_string())
        .unwrap_or_else(|| panic!("nothing is picked:\n{}", d.screen()))
}

#[test]
fn a_draft_is_found_and_comes_in_with_one_enter() {
    let mut d = home_with("draft", 80, 24, &["Documents/Writing/The Long Night.md"]);
    // From the page: down to the second way, and in.
    d.key(KeyCode::Down);
    d.key(KeyCode::Enter);
    assert!(asks_for_a_file(&d), "{}", d.screen());
    assert_eq!(listed(&d), ["The Long Night.md"]);
    assert_eq!(on(&d), "The Long Night.md");
    for said in [
        "In Documents",
        "Writing",
        "today",
        "1 file",
        "Enter bring it in",
    ] {
        assert!(d.shows(said), "{said}:\n{}", d.screen());
    }
    d.key(KeyCode::Enter);
    assert!(!d.app.no_book() && !asks_for_a_file(&d), "{}", d.screen());
    assert_eq!(d.app.project.meta.title, "The Long Night");
    assert_eq!(
        fs::read_to_string(d.root.join("Documents/Writing/The Long Night.md")).unwrap(),
        DRAFT
    );
}

/// A folder full of notes doesn't hide the one Word file.
#[test]
fn word_files_come_first_and_the_newest_on_top() {
    let files = [
        "Documents/a note.md",
        "Documents/another.txt",
        "Desktop/Second.docx",
        "Downloads/Third.odt",
        "Documents/Old/Fourth.docx",
    ];
    let mut d = home_with("order", 120, 35, &files);
    ask(&mut d, palette::Action::BringInDraft);
    assert_eq!(
        listed(&d),
        [
            "Second.docx",
            "Third.odt",
            "Fourth.docx",
            "a note.md",
            "another.txt"
        ]
    );
    assert!(d.shows("yesterday") && d.shows("5 files"), "{}", d.screen());
}

/// Where the picked file is starts at the home folder, not at the drive.
#[test]
fn the_way_to_a_file_starts_at_home() {
    let mut d = home_with("short", 100, 30, &["Documents/another.txt"]);
    ask(&mut d, palette::Action::BringInDraft);
    let way = ["~", "Documents", "another.txt"].join(std::path::MAIN_SEPARATOR_STR);
    assert!(d.shows(&way), "{}", d.screen());
}

#[test]
fn a_few_letters_find_it() {
    let files = [
        "Documents/Café.docx",
        "Documents/Harbour/Draft.docx",
        "Documents/Other.docx",
    ];
    let mut d = home_with("letters", 80, 24, &files);
    ask(&mut d, palette::Action::BringInDraft);
    d.typed("cafe");
    assert_eq!(listed(&d), ["Café.docx"]);
    for _ in 0..4 {
        d.key(KeyCode::Backspace);
    }
    assert_eq!(listed(&d).len(), 3);
    // The folder's name does it too, in any order.
    d.typed("draft harb");
    assert_eq!(listed(&d), ["Draft.docx"]);
    d.typed("x");
    assert!(listed(&d).is_empty());
    assert!(
        d.said().contains("Nothing called “draft harbx”"),
        "{}",
        d.said()
    );
    // The way through the folders is still there.
    assert_eq!(on(&d), "Look in another folder…");
}

#[test]
fn a_click_picks_and_a_second_one_brings_it_in() {
    let files = ["Documents/First.md", "Documents/Second.md"];
    let mut d = home_with("clicks", 120, 35, &files);
    ask(&mut d, palette::Action::BringInDraft);
    let (x, y) = d.place("Second.md").unwrap();
    d.click(x, y);
    assert_eq!(on(&d), "Second.md");
    assert!(d.app.no_book());
    d.click(x, y);
    assert_eq!(d.app.project.meta.title, "Second");
}

/// What isn't a draft stays out: files that Word leaves lying about, hidden
/// folders, a program's own files, the scenes of a book.
#[test]
fn only_what_could_be_a_draft_is_listed() {
    let files = [
        "Documents/Draft.docx",
        "Documents/~$Draft.docx",
        "Documents/.cache/Hidden.docx",
        "Documents/site/node_modules/readme.md",
        "Documents/A Book/manuscript/01-one.md",
        "Documents/picture.png",
        "Documents/Notes.app/Contents/Info.plist",
        "Documents/Notes.app/Contents/Licence.txt",
    ];
    let mut d = home_with("only", 120, 35, &files);
    ask(&mut d, palette::Action::BringInDraft);
    assert_eq!(listed(&d), ["Draft.docx"]);
}

/// Some programs keep a draft in a folder that looks like one file. It's
/// shown once, and what's in it is left alone. A dot in a folder's name
/// doesn't make it one of those.
#[test]
fn a_programs_own_folder_is_one_row() {
    let files = [
        "Documents/Novel.quill/project.quillx",
        "Documents/Novel.quill/Files/1.md",
        "Documents/Book.final/Draft.docx",
    ];
    let mut d = home_with("own", 120, 35, &files);
    ask(&mut d, palette::Action::BringInDraft);
    let mut names = listed(&d);
    names.sort();
    assert_eq!(names, ["Draft.docx", "Novel.quill"]);
}

#[test]
fn a_file_it_cant_read_says_what_to_do() {
    let mut d = home_with("foreign", 80, 24, &["Documents/Draft.odt"]);
    ask(&mut d, palette::Action::BringInDraft);
    assert_eq!(on(&d), "Draft.odt");
    let said = lines(&d);
    assert!(
        said.contains("Grimoire can't read .odt files. Open it in the program that made it")
            && said.contains("save it as Word (.docx)"),
        "{said}"
    );
    assert!(!d.shows("Enter bring it in"), "{}", d.screen());
    d.key(KeyCode::Enter);
    assert!(asks_for_a_file(&d) && d.app.no_book());
}

#[test]
fn the_folders_can_be_gone_through_by_hand() {
    let files = ["Elsewhere/Deep/Draft.md", "Elsewhere/Notes.md"];
    let mut d = home_with("hand", 120, 35, &files);
    ask(&mut d, palette::Action::BringInDraft);
    // Nobody's home folder is looked through whole.
    assert!(listed(&d).is_empty());
    assert_eq!(on(&d), "Look in another folder…");
    d.key(KeyCode::Enter);
    assert_eq!(listed(&d), ["Elsewhere"]);
    assert!(
        d.shows("a folder") && d.shows("Enter look inside"),
        "{}",
        d.screen()
    );
    d.key(KeyCode::Enter);
    // The drafts first, then the folders.
    assert_eq!(listed(&d), ["Notes.md", "Deep"]);
    d.key(KeyCode::Down);
    d.key(KeyCode::Tab);
    assert_eq!(listed(&d), ["Draft.md"]);
    d.key(KeyCode::BackTab);
    assert_eq!(listed(&d), ["Notes.md", "Deep"]);
    d.key(KeyCode::Down);
    d.key(KeyCode::Enter);
    d.key(KeyCode::Enter);
    assert_eq!(d.app.project.meta.title, "Draft");
}

#[test]
fn a_path_is_followed_as_it_is_typed() {
    let files = ["Elsewhere/Deep/Draft.md", "Elsewhere/Notes.md"];
    let mut d = home_with("typed", 120, 35, &files);
    ask(&mut d, palette::Action::BringInDraft);
    let there = d.root.join("Elsewhere").display().to_string();
    let bar = std::path::MAIN_SEPARATOR;
    d.typed(&format!("{there}{bar}"));
    assert_eq!(listed(&d), ["Notes.md", "Deep"]);
    d.typed("no");
    assert_eq!(listed(&d), ["Notes.md"]);
    d.typed("where");
    assert!(listed(&d).is_empty());
    assert!(d.shows("No draft there"), "{}", d.screen());
    d.typed(&bar.to_string());
    assert!(lines(&d).contains("There's no folder"), "{}", d.screen());
    d.key(KeyCode::Enter);
    assert!(asks_for_a_file(&d) && d.app.no_book());
}

#[test]
fn a_dropped_file_takes_the_place_of_what_was_typed() {
    let files = ["Documents/One.md", "Elsewhere/My Draft.md"];
    let mut d = home_with("dropped", 120, 35, &files);
    ask(&mut d, palette::Action::BringInDraft);
    d.typed("nothing like it");
    let file = d.root.join("Elsewhere").join("My Draft.md");
    d.app.on_paste(&format!("'{}' ", file.display()));
    d.draw();
    assert_eq!(listed(&d), ["My Draft.md"]);
    d.key(KeyCode::Enter);
    assert_eq!(d.app.project.meta.title, "My Draft");
}

/// The recent ones first, then the others, wherever they are. A copy goes by
/// the day in its name; any other `.zip` is somebody's holiday pictures.
#[test]
fn books_are_found_wherever_they_are() {
    let files = [
        "Documents/Old/Winter/manuscript/01-one.md",
        "Downloads/Winter 2026-11-16.zip",
        "Downloads/holiday.zip",
    ];
    let mut d = home_with("books", 120, 35, &files);
    let recent = d.root.join("Grimoire Books").join("Summer");
    fs::create_dir_all(recent.join("manuscript")).unwrap();
    fs::write(recent.join("novel.toml"), "title = 'Summer'").unwrap();
    let other = d.root.join("Documents/Old/Winter/novel.toml");
    fs::write(other, "title = 'Winter'").unwrap();
    ask(&mut d, palette::Action::OpenBook);
    assert_eq!(listed(&d), ["Summer", "Winter", "Winter 2026-11-16.zip"]);
    assert!(
        d.shows("3 books") && d.shows("Enter open it"),
        "{}",
        d.screen()
    );
    d.typed("winter");
    d.key(KeyCode::Down);
    assert!(d.shows("A copy of a book"), "{}", d.screen());
    d.key(KeyCode::Up);
    d.key(KeyCode::Enter);
    assert_eq!(d.app.project.meta.title, "Winter");
    assert!(d.app.project.root.ends_with("Documents/Old/Winter"));

    // From an open book its own row isn't there: it's open.
    ask(&mut d, palette::Action::OpenBook);
    assert!(d.shows("OPEN ANOTHER BOOK"));
    assert!(
        !listed(&d).contains(&"Winter".to_string()),
        "{}",
        d.screen()
    );
}

#[test]
fn an_empty_computer_gets_a_friendly_line() {
    let mut d = home_with("none", 80, 24, &["Documents/picture.png"]);
    for (action, says) in [
        (
            palette::Action::BringInDraft,
            "No Word, Markdown or text files in Documents.",
        ),
        (palette::Action::OpenBook, "No other books in Documents."),
    ] {
        ask(&mut d, action);
        let said = d.said();
        assert!(said.contains(says), "{said}");
        assert!(said.contains("Drop it on this window"), "{said}");
        assert_eq!(on(&d), "Look in another folder…");
        d.key(KeyCode::Esc);
    }
}

/// The help opens over the box and goes away again, and the list is as it was.
#[test]
fn help_and_back_leaves_the_list_alone() {
    let files = ["Documents/One.docx", "Documents/Two.docx"];
    let mut d = home_with("help", 120, 35, &files);
    ask(&mut d, palette::Action::BringInDraft);
    d.key(KeyCode::Down);
    d.key(KeyCode::F(1));
    assert_eq!(help_topic(&d), Some("books"));
    d.key(KeyCode::Esc);
    assert_eq!(on(&d), "Two.docx", "{}", d.screen());
    assert_eq!(listed(&d), ["One.docx", "Two.docx"]);
    // With the box gone, so is the look round.
    d.key(KeyCode::Esc);
    assert!(d.app.picking.is_none());
}

/// It never says no to somebody in a small window, or in a huge one.
#[test]
fn it_fits_every_window() {
    let long = "Documents/A very long folder name for a draft/that goes on and on/\
                And a name that is much too long for a row in a small window (final).docx";
    let mut d = home_with("fits", 80, 24, &[long, "Documents/Two.docx"]);
    ask(&mut d, palette::Action::BringInDraft);
    for (w, h) in [(80, 24), (120, 35), (200, 60), (60, 16), (40, 12)] {
        d.resize(w, h);
        assert!(d.shows("And a name"), "{w}x{h}:\n{}", d.screen());
        assert!(d.shows("Two.docx"), "{w}x{h}:\n{}", d.screen());
        assert!(d.shows("Esc cancel"), "{w}x{h}:\n{}", d.screen());
    }
}

/// A Mac asks once, and a "no" said in passing would hide a draft for good.
#[cfg(unix)]
#[test]
fn a_folder_it_isnt_let_into_is_named() {
    use std::os::unix::fs::PermissionsExt;
    let mut d = home_with(
        "closed",
        80,
        24,
        &["Documents/One.docx", "Desktop/Two.docx"],
    );
    let shut = d.root.join("Documents");
    fs::set_permissions(&shut, fs::Permissions::from_mode(0o000)).unwrap();
    // Somebody who may do anything is let in everywhere.
    let let_in = fs::read_dir(&shut).is_ok();
    ask(&mut d, palette::Action::BringInDraft);
    let (names, said) = (listed(&d), d.said());
    fs::set_permissions(&shut, fs::Permissions::from_mode(0o700)).unwrap();
    if !let_in {
        assert_eq!(names, ["Two.docx"]);
        assert!(said.contains("Not let into Documents"), "{said}");
    }
}

/// In the real program the look round goes on beside the screen. It finds the
/// same, and the row a writer picked stays picked.
#[test]
fn it_looks_round_beside_the_screen() {
    let files = ["Documents/One.docx", "Documents/Deep/Two.docx"];
    let mut d = home_with("beside", 120, 35, &files);
    d.app.background = true;
    ask(&mut d, palette::Action::BringInDraft);
    let until = Instant::now() + Duration::from_secs(20);
    while d.app.picking.as_ref().unwrap().looking() {
        assert!(Instant::now() < until, "it never comes to an end");
        std::thread::sleep(Duration::from_millis(5));
        d.app.tick_pick();
    }
    d.draw();
    assert_eq!(listed(&d), ["One.docx", "Two.docx"]);
    assert_eq!(on(&d), "One.docx");
}

/// A test, or anybody else who names no home folder, looks at nobody's files.
#[test]
fn without_a_home_folder_nothing_is_looked_at() {
    let mut d = at_the_door("pick-nobody", 80, 24);
    ask(&mut d, palette::Action::BringInDraft);
    assert!(listed(&d).is_empty());
    assert!(d.app.picking.as_ref().unwrap().places.is_empty());
}
