//! The example book: how it opens, and what its first page says to try.

use super::menu::every_row;
use super::welcome::at_the_door;
use super::*;

/// The example, just picked on the first page there is.
fn at_the_example(tag: &str, w: u16, h: u16) -> Desk {
    let mut d = at_the_door(tag, w, h);
    d.click_on("Look at an example book");
    d
}

fn title_of(d: &Desk, i: Option<usize>) -> &str {
    i.map_or("nothing", |i| &d.app.project.nodes[i].title)
}

/// Down the outline to a row by its name, the way a hand does it.
fn go_to(d: &mut Desk, title: &str) {
    assert_eq!(d.app.focus, Focus::Tree);
    d.key(KeyCode::Home);
    for _ in 0..40 {
        if title_of(d, d.app.visible.get(d.app.sel).copied()) == title {
            return;
        }
        d.key(KeyCode::Down);
    }
    panic!("{title} is nowhere in the outline:\n{}", d.screen());
}

fn first_page() -> &'static str {
    include_str!("../../example/Novel-Format.md")
}

#[test]
fn the_example_opens_on_the_page_that_says_what_to_try() {
    for (w, h) in [(80, 24), (120, 35), (200, 60)] {
        let mut d = at_the_example(&format!("open-{w}"), w, h);
        assert_eq!(
            d.app.project.root,
            d.root
                .join("Grimoire Books/Alice in Wonderland")
                .canonicalize()
                .unwrap()
        );
        assert_eq!(title_of(&d, d.app.open), "Start here");
        assert_eq!(
            title_of(&d, d.app.visible.get(d.app.sel).copied()),
            "Start here"
        );
        assert_eq!(d.app.focus, Focus::Tree);
        let said = d.said();
        for words in [
            "Alice in Wonderland",
            "Start here",
            "an example to play with",
            "Act One",
        ] {
            assert!(said.contains(words), "{words} at {w}x{h}:\n{}", d.screen());
        }
        // A finished story isn't today's work.
        assert_eq!(d.app.today_words(), 0, "{}", d.screen());
        d.key(KeyCode::Down);
        assert!(d.app.commit_saves());
    }
}

/// A whole novel is long: the outline goes by the screenful, and to its ends.
#[test]
fn the_outline_of_a_long_book_goes_by_pages() {
    let mut d = at_the_example("pages", 80, 24);
    let last = d.app.visible.len() - 1;
    d.key(KeyCode::End);
    assert_eq!(d.app.sel, last);
    d.key(KeyCode::PageDown);
    assert_eq!(d.app.sel, last);
    let row = title_of(&d, d.app.visible.last().copied()).to_string();
    assert!(d.shows(&row), "{row}:\n{}", d.screen());
    d.key(KeyCode::PageUp);
    let page = last - d.app.sel;
    assert!((5..20).contains(&page), "{page} rows");
    // The row it came from is still there to find the way by.
    assert!(d.shows(&row), "{row}:\n{}", d.screen());
    d.key(KeyCode::Home);
    assert_eq!(d.app.sel, 0);
    d.key(KeyCode::PageUp);
    assert_eq!(d.app.sel, 0);
    d.key(KeyCode::PageDown);
    assert_eq!(d.app.sel, page);
    assert!(d.shows("Start here"), "{}", d.screen());
}

#[test]
fn everything_the_first_page_says_to_try_works_just_so() {
    let mut d = at_the_example("tries", 120, 35);

    // Read a little.
    assert!(first_page().contains("Go down to A Rabbit with a Watch and press Enter."));
    go_to(&mut d, "A Rabbit with a Watch");
    d.key(KeyCode::Enter);
    assert!(
        d.shows("Alice was beginning to get very tired"),
        "{}",
        d.screen()
    );

    // Write a little.
    assert!(first_page().contains("just type. It saves itself as you go. Ctrl-Z takes back"));
    let scene = d.app.project.nodes[d.app.open.unwrap()].path.clone();
    let before = std::fs::read_to_string(&scene).unwrap();
    d.typed("Hello! ");
    assert!(d.app.commit_saves());
    assert!(
        std::fs::read_to_string(&scene)
            .unwrap()
            .contains("Hello! Alice was")
    );
    d.ctrl('z');
    assert!(d.app.commit_saves());
    assert_eq!(std::fs::read_to_string(&scene).unwrap(), before);

    // Meet somebody.
    assert!(first_page().contains("put the cursor on White Rabbit and press Ctrl-O"));
    d.click_on("White Rabbit with pink");
    assert_eq!(d.app.focus, Focus::Editor);
    d.ctrl('o');
    for words in ["White kid gloves", "Appears in"] {
        assert!(d.said().contains(words), "{words}:\n{}", d.screen());
    }
    d.ctrl('o');
    assert!(!d.shows("White kid gloves"), "{}", d.screen());
    assert!(first_page().contains("Shift-Tab goes back to the list"));
    d.press(KeyEvent::new(KeyCode::BackTab, KeyModifiers::SHIFT));
    assert_eq!(d.app.focus, Focus::Tree);

    // See the whole story.
    assert!(first_page().contains("go to Act One and press b"));
    go_to(&mut d, "Act One");
    d.key(KeyCode::Char('b'));
    for card in ["A Rabbit with a Watch", "The Fall", "Alice is bored"] {
        assert!(d.said().contains(card), "{card}:\n{}", d.screen());
    }
    assert!(first_page().contains("< and > move it along, and Esc goes back"));
    d.key(KeyCode::Char('>'));
    let order = |d: &Desk| {
        let at = |t: &str| d.app.project.nodes.iter().position(|n| n.title == t);
        (at("The Fall"), at("A Rabbit with a Watch"))
    };
    assert!(
        order(&d).0 < order(&d).1,
        "the card stayed:\n{}",
        d.screen()
    );
    d.key(KeyCode::Char('<'));
    assert!(order(&d).0 > order(&d).1);
    d.key(KeyCode::Esc);
    assert_eq!(d.app.focus, Focus::Tree);

    // Find something.
    assert!(first_page().contains("In the list, press / and type grin."));
    d.key(KeyCode::Char('/'));
    d.typed("grin");
    assert!(d.said().contains("a grin without a cat"), "{}", d.screen());
    d.key(KeyCode::Esc);
}

/// The menu words on the page are the ones in the menu.
#[test]
fn the_first_page_calls_the_menus_rows_by_their_names() {
    let d = at_the_example("names", 120, 35);
    let rows: Vec<String> = every_row(&d.app)
        .into_iter()
        .map(|(_, row)| row.name)
        .collect();
    for (group, row) in [
        ("Export", "Export for readers"),
        ("Books", "Start a new book"),
    ] {
        assert!(first_page().contains(&format!("choose {group}, then {row}.")));
        assert!(
            rows.iter().any(|r| r.trim_end_matches('…') == row),
            "{row} isn't in {rows:?}"
        );
    }
}

#[test]
fn a_real_book_comes_out_of_the_example() {
    let mut d = at_the_example("export", 120, 35);
    d.key(KeyCode::Esc);
    d.choose("Export");
    d.choose("Export for readers…");
    d.key(KeyCode::Char('x'));
    let out = d.app.project.root.join("exports");
    let made: Vec<_> = std::fs::read_dir(&out)
        .unwrap_or_else(|e| panic!("{e}\n{}", d.screen()))
        .flatten()
        .map(|e| e.file_name().to_string_lossy().to_string())
        .collect();
    assert!(
        made.iter().any(|f| f.ends_with(".epub")),
        "{made:?}\n{}",
        d.screen()
    );
}

/// Whoever looks a second time finds what they left, and a book of their own
/// that happens to have the name is not the example.
#[test]
fn there_is_one_example_and_a_book_of_that_name_is_let_be() {
    let mut d = at_the_example("again", 120, 35);
    let example = d.app.project.root.clone();
    let books = d.root.join("Grimoire Books");
    let count = || std::fs::read_dir(&books).unwrap().count();
    go_to(&mut d, "The Fall");
    d.key(KeyCode::Enter);
    d.typed("Mind the marmalade! ");

    // With it open, the row in the menu leads to its first page.
    d.app.run_action(palette::Action::Example);
    d.draw();
    assert_eq!(title_of(&d, d.app.open), "Start here");
    assert_eq!(count(), 1);

    // From another book, it's the same one again.
    let own = book("example-own", true);
    assert!(d.app.open_book(&own));
    d.app.run_action(palette::Action::Example);
    d.draw();
    assert_eq!(d.app.project.root, example);
    assert_eq!(title_of(&d, d.app.open), "Start here");
    assert_eq!(count(), 1);
    assert!(
        d.app
            .project
            .nodes
            .iter()
            .any(|n| n.body.starts_with("Mind the marmalade!")),
        "what was typed in it is gone"
    );

    // Thrown away, and a book of that name written since: a new one, beside it.
    assert!(d.app.open_book(&own));
    std::fs::remove_dir_all(&example).unwrap();
    std::fs::create_dir_all(&example).unwrap();
    grimoire_core::project::scaffold(&example).unwrap();
    let theirs = std::fs::read_to_string(example.join("novel.toml")).unwrap();
    d.app.run_action(palette::Action::Example);
    d.draw();
    assert_eq!(
        d.app.project.root,
        books.canonicalize().unwrap().join("Alice in Wonderland 2")
    );
    assert_eq!(title_of(&d, d.app.open), "Start here");
    assert_eq!(
        std::fs::read_to_string(example.join("novel.toml")).unwrap(),
        theirs
    );
    let _ = std::fs::remove_dir_all(&own);
}

#[test]
fn no_room_for_the_example_is_said_and_nothing_is_lost() {
    let mut d = at_the_door("example-room", 120, 35);
    std::fs::write(d.root.join("Grimoire Books"), "a file is in the way").unwrap();
    d.click_on("Look at an example book");
    assert!(
        d.said().contains("Couldn't put the example in"),
        "{}",
        d.screen()
    );
    assert!(matches!(d.app.overlay, Overlay::Welcome { .. }));
    assert!(d.app.no_book());
}

/// Every word a book's own pages get underlined for, whichever English
/// somebody checks with.
fn marked_in(root: &Path) -> Vec<String> {
    use grimoire_core::spell::{Language, Speller, book_words, names_from_titles};
    let book = Project::load(root).unwrap();
    let names: Vec<String> = book
        .nodes
        .iter()
        .filter(|n| n.area.is_notebook())
        .map(|n| n.title.clone())
        .collect();
    let mut marked = Vec::new();
    for language in Language::ALL {
        let mut speller = Speller::for_language(language);
        speller.add_words(names_from_titles(&names));
        speller.add_words(book_words(root));
        for page in &book.nodes {
            let lines: Vec<String> = page.body.lines().map(String::from).collect();
            let notes = grimoire_core::notes::line_spans(&lines);
            for (line, spans) in lines.iter().zip(&notes) {
                let found = speller.misspellings(line);
                for (a, b) in App::misspellings_outside_marks(found, spans) {
                    let word: String = line.chars().skip(a).take(b - a).collect();
                    marked.push(format!("{language:?}: {word} in {}", page.title));
                }
            }
        }
    }
    marked
}

/// Carroll made words up, and none of them is a mistake.
#[test]
fn nothing_in_the_example_is_marked_as_misspelt() {
    let marked = marked_in(&Path::new(env!("CARGO_MANIFEST_DIR")).join("example"));
    assert!(marked.is_empty(), "{marked:#?}");
}

/// A stranger's first pages are Grimoire's own: the guide, the title pages,
/// the blank forms. A line under a word there looks like a fault.
#[test]
fn nothing_in_a_new_book_is_marked_as_misspelt() {
    use grimoire_core::project::{Shape, scaffold_with};
    let home = std::env::temp_dir().join(format!("grimoire-own-words-{}", std::process::id()));
    let _ = fs::remove_dir_all(&home);
    for (name, shape) in [
        ("A Novel", Shape::novel()),
        ("A Story", Shape::short_story()),
        ("A Blank", Shape::blank()),
    ] {
        let root = home.join(name);
        fs::create_dir_all(&root).unwrap();
        scaffold_with(&root, None, &shape).unwrap();
        let marked = marked_in(&root);
        assert!(marked.is_empty(), "{name}: {marked:#?}");
    }
    fs::remove_dir_all(&home).unwrap();
}
