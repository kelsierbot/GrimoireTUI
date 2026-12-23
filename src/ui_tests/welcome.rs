//! The page there is before there's a book.

use super::*;

/// A window with no book in it, in a folder of its own where nothing is yet.
pub(super) fn at_the_door(tag: &str, w: u16, h: u16) -> Desk {
    let root = std::env::temp_dir().join(format!("grimoire-door-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    let _ = std::fs::remove_dir_all(own_config(&root));
    let app = App::welcome(setup(&root), root.join("Grimoire Books")).unwrap();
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

fn nothing_made(d: &Desk) -> bool {
    std::fs::read_dir(&d.root).unwrap().next().is_none()
}

fn at_door(d: &Desk) -> bool {
    matches!(d.app.overlay, Overlay::Welcome { .. })
}

/// The way that's picked, by the mark in front of it.
fn way(d: &Desk) -> String {
    d.rows()
        .iter()
        .find_map(|r| r.split_once("▸ "))
        .map(|(_, r)| r.split("  ").next().unwrap().trim().to_string())
        .unwrap_or_else(|| panic!("nothing is picked:\n{}", d.screen()))
}

const WAYS: [&str; 5] = [
    "Start a new book",
    "Bring in a draft",
    "Look at an example book",
    "Open a book you already have",
    "Quit",
];

/// The ones that ask something first, in a box.
const ASKS: [&str; 3] = [WAYS[0], WAYS[1], WAYS[3]];

#[test]
fn every_way_in_is_on_the_page_at_any_size() {
    let mut d = at_the_door("sizes", 80, 24);
    for (w, h) in [(80, 24), (120, 35), (200, 60), (60, 16), (40, 12), (34, 8)] {
        d.resize(w, h);
        for way in WAYS {
            assert!(d.shows(way), "{way} at {w}x{h}:\n{}", d.screen());
        }
        assert!(d.shows("Enter go"), "{w}x{h}:\n{}", d.screen());
        // Nothing of a desk that has nothing on it.
        for no in ["words", "OUTLINE", "Act", "Part"] {
            assert!(!d.shows(no), "{no} at {w}x{h}:\n{}", d.screen());
        }
    }
}

/// In a window with fewer rows than ways, the picked one is always seen.
#[test]
fn a_tiny_window_follows_the_pick() {
    let mut d = at_the_door("tiny", 40, 5);
    for want in WAYS {
        assert!(d.shows(&format!("▸ {want}")), "{want}:\n{}", d.screen());
        d.key(KeyCode::Down);
    }
    for (w, h) in [(3, 2), (1, 1), (12, 4), (200, 3)] {
        d.resize(w, h);
        d.keys(&[KeyCode::Down, KeyCode::F(1), KeyCode::Esc]);
    }
}

#[test]
fn nothing_is_made_by_looking_around() {
    let mut d = at_the_door("around", 120, 35);
    for c in ['k', 's', 'f', 't', 'd', 'g', 'o', 'b', 'i', 'z', 'y'] {
        d.ctrl(c);
    }
    let keys = (1..=12).map(KeyCode::F).chain([
        KeyCode::Tab,
        KeyCode::Char('?'),
        KeyCode::Char('/'),
        KeyCode::Char('n'),
        KeyCode::Delete,
        KeyCode::Backspace,
    ]);
    for k in keys {
        d.key(k);
        d.key(KeyCode::Esc);
        d.key(KeyCode::Esc);
        assert!(at_door(&d), "{k:?} led away:\n{}", d.screen());
    }
    for _ in 0..3 {
        d.key(KeyCode::Enter);
        d.key(KeyCode::Esc);
        d.key(KeyCode::Down);
    }
    d.app.on_right_click(20, 10);
    d.draw();
    assert!(at_door(&d) && d.app.no_book());
    assert!(d.app.try_quit() && d.app.rescue());
    assert!(nothing_made(&d), "something was made");
}

#[test]
fn a_new_book_from_the_door_is_a_book_like_any_other() {
    let mut d = at_the_door("start", 120, 35);
    d.key(KeyCode::Enter);
    d.typed("The Salt Road");
    d.key(KeyCode::Enter);
    assert!(!d.app.no_book(), "{}", d.screen());
    let book = d.root.join("Grimoire Books/The Salt Road");
    assert_eq!(d.app.project.root, book.canonicalize().unwrap());
    assert!(matches!(d.app.overlay, Overlay::None), "{}", d.screen());
    assert!(d.shows("The Salt Road"), "{}", d.screen());
    // The book is what the next start opens; the page isn't a book to go
    // back to.
    let state = std::fs::read_to_string(books::state_in(&d.app.config)).unwrap();
    assert!(state.contains("The Salt Road"), "{state}");
    assert!(!state.contains("no book"), "{state}");
}

#[test]
fn a_draft_comes_in_from_the_door() {
    let mut d = at_the_door("draft", 120, 35);
    let file = d.root.join("The Long Way.md");
    std::fs::write(
        &file,
        "# Chapter One\n\nIt was late.\n\n# Chapter Two\n\nLater.\n",
    )
    .unwrap();
    d.key(KeyCode::Down);
    assert_eq!(way(&d), "Bring in a draft");
    d.key(KeyCode::Enter);
    assert!(d.shows("BRING IN A DRAFT"), "{}", d.screen());
    d.typed(file.to_str().unwrap());
    d.key(KeyCode::Enter);
    assert!(!d.app.no_book(), "{}", d.screen());
    assert!(d.shows("Chapter Two"), "{}", d.screen());
    assert_eq!(
        std::fs::read_to_string(&file).unwrap().lines().next(),
        Some("# Chapter One"),
        "the file itself stays as it was"
    );
}

/// A file dropped on the window arrives as its path, pasted.
#[test]
fn a_file_dropped_on_the_page_is_taken_for_what_it_is() {
    let mut d = at_the_door("drop", 120, 35);
    let file = d.root.join("Draft.md");
    std::fs::write(&file, "# One\n\nWords.\n").unwrap();
    assert!(d.app.overlay_takes_text());
    d.app.paste_in_box(&format!("'{}' ", file.display()));
    d.draw();
    assert!(d.shows("BRING IN A DRAFT"), "{}", d.screen());
    d.key(KeyCode::Enter);
    assert!(!d.app.no_book(), "{}", d.screen());

    let book = book("door-drop", true);
    let mut d = at_the_door("drop-book", 120, 35);
    d.app.paste_in_box(book.to_str().unwrap());
    d.draw();
    assert!(!d.shows("BRING IN A DRAFT"), "{}", d.screen());
    d.key(KeyCode::Enter);
    assert_eq!(d.app.project.root, book.canonicalize().unwrap());
}

#[test]
fn a_box_leads_back_to_the_way_that_opened_it() {
    let mut d = at_the_door("back", 80, 24);
    for want in ASKS {
        while way(&d) != want {
            d.key(KeyCode::Down);
        }
        d.key(KeyCode::Enter);
        assert!(!at_door(&d), "{want} opened nothing:\n{}", d.screen());
        d.key(KeyCode::F(1));
        d.key(KeyCode::Esc);
        d.key(KeyCode::Esc);
        assert!(at_door(&d), "{}", d.screen());
        assert_eq!(way(&d), want);
    }
}

#[test]
fn the_page_works_with_the_mouse_alone() {
    let mut d = at_the_door("mouse", 80, 24);
    for want in ASKS {
        d.click_on(want);
        assert!(!at_door(&d), "{want} opened nothing:\n{}", d.screen());
        d.key(KeyCode::Esc);
        assert_eq!(way(&d), want);
    }
    d.app.on_scroll(40, 12, false);
    d.draw();
    assert_eq!(way(&d), WAYS[2]);
    d.click_on("F9 colours");
    assert!(
        matches!(d.app.overlay, Overlay::Themes { .. }),
        "{}",
        d.screen()
    );
    d.key(KeyCode::Esc);
    d.click_on("F1 help");
    assert_eq!(help_topic(&d), Some("getting-started"));
    d.key(KeyCode::Esc);
    d.click_on("Quit");
    assert!(d.left || d.app.quit, "{}", d.screen());
}

#[test]
fn a_letter_goes_to_the_way_that_starts_with_it() {
    let mut d = at_the_door("letter", 80, 24);
    for (c, want) in [('q', 4), ('b', 1), ('o', 3), ('l', 2), ('s', 0)] {
        d.key(KeyCode::Char(c));
        assert_eq!(way(&d), WAYS[want]);
        assert!(at_door(&d) && !d.left);
    }
}

#[test]
fn esc_and_then_enter_leaves_and_so_does_ctrl_q() {
    let mut d = at_the_door("leave", 80, 24);
    d.key(KeyCode::Esc);
    assert!(!d.left, "one Esc is not enough");
    assert_eq!(way(&d), "Quit");
    d.key(KeyCode::Enter);
    assert!(d.left || d.app.quit);

    let mut d = at_the_door("leave-q", 80, 24);
    d.ctrl('q');
    assert!(d.left);
    assert!(nothing_made(&d));
}

/// What can't be read is said where it can be seen, box or no box.
#[test]
fn what_went_wrong_is_said_on_the_page() {
    let mut d = at_the_door("wrong", 80, 24);
    d.app.msg = "The book you had open last isn't there.".into();
    d.draw();
    assert!(d.shows("isn't there"), "{}", d.screen());
    d.click_on("isn't there");
    assert!(!d.shows("isn't there"), "{}", d.screen());

    // A file by the name of a Word file that isn't one. The box that asked
    // for it is still there, and says so.
    let file = d.root.join("Draft.docx");
    std::fs::write(&file, "no such thing").unwrap();
    d.key(KeyCode::Down);
    d.key(KeyCode::Enter);
    d.app.on_paste(file.to_str().unwrap());
    d.key(KeyCode::Enter);
    let said = d.app.picking.as_ref().unwrap().wrong.clone();
    assert!(said.starts_with("Draft.docx isn't"), "{said}");
    assert!(d.app.no_book(), "{}", d.screen());
    let first: String = said.chars().take(20).collect();
    for (w, h) in [(80, 24), (40, 12), (120, 35)] {
        d.resize(w, h);
        assert!(d.said().contains(&first), "{w}x{h}:\n{}", d.screen());
    }
    // It's said until the next key.
    d.key(KeyCode::Down);
    assert!(!d.said().contains(&first), "{}", d.screen());
}

/// Every theme has its world above the ways in, and none runs into them.
#[test]
fn every_world_fits_over_the_door() {
    let mut d = at_the_door("worlds", 120, 35);
    for t in theme::presets() {
        d.app.theme = t.clone();
        for (w, h) in [(80, 24), (120, 35), (200, 60), (50, 20)] {
            d.resize(w, h);
            for frame in [0, 35, 400] {
                d.app.frame = frame;
                d.draw();
                for way in WAYS {
                    assert!(d.shows(way), "{} {w}x{h}:\n{}", t.name, d.screen());
                }
                assert!(
                    d.shows("A quiet place"),
                    "{} {w}x{h}:\n{}",
                    t.name,
                    d.screen()
                );
            }
        }
    }
}
