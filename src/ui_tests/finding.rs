//! Find and replace, in a draft that came from somewhere else: the page has
//! curly quotes and long dashes, the keyboard has none.

use super::*;
use grimoire_core::search;

/// The words of a draft the way Word sets them.
const DRAFT: &str = "“Don’t,” Mara said, “I don’t know—I don’t.”\n\n* * *\n\nThey don’t.\n";

/// A book of two scenes, both with these words in them.
fn a_draft(tag: &str, words: &str) -> (Desk, Vec<PathBuf>) {
    let root = book(tag, true);
    let first = first_scene(&root);
    let second = first.with_file_name("09-The-Mill.md");
    for (path, title) in [(&first, "The Crossing"), (&second, "The Mill")] {
        fs::write(path, format!("---\ntitle: {title}\n---\n\n{words}")).unwrap();
    }
    (Desk::open(root, 120, 40), vec![first, second])
}

/// What stands in a scene's file under its front matter.
fn words_in(path: &Path) -> String {
    let text = fs::read_to_string(path).unwrap();
    let (_, body) = text.split_once("---\n\n").unwrap();
    body.to_string()
}

/// Type a search and what goes in its place.
fn look_for(d: &mut Desk, find: &str, with: &str) {
    d.typed(find);
    d.key(KeyCode::Tab);
    d.typed(with);
}

#[test]
fn a_word_with_an_apostrophe_is_found_as_the_keyboard_types_it() {
    let (mut d, scenes) = a_draft("find-curly", DRAFT);
    d.app.run_action(palette::Action::Open(scenes[0].clone()));
    d.ctrl('f');
    d.typed("don't");
    assert!(d.shows("1 of 3"), "{}", d.screen());
    assert_eq!(d.app.editor.selected_text().as_deref(), Some("don’t"));
    d.ctrl('f');
    d.draw();
    let Overlay::FindBook { hits, .. } = &d.app.overlay else {
        panic!("the search across the book is up")
    };
    assert_eq!(hits.len(), 6, "{}", d.screen());
}

/// One at a time or all at once, on the page or across the book: the same
/// words go in, in the kind of quotes and dashes the draft has.
#[test]
fn every_way_to_replace_puts_in_the_same_words() {
    for (find, with) in [
        ("don't", "won't"),
        ("know--I", "see--I"),
        ("\"I", "\"We"),
        ("I don't", "\"no\""),
    ] {
        let want = search::replace_all(DRAFT, find, with, search::Opts::default());
        assert!(want.1 > 0 && !want.0.contains(['\'', '"']), "{want:?}");
        for way in 0..4 {
            let (mut d, scenes) = a_draft("replace-ways", DRAFT);
            let on_the_page = way < 2;
            if on_the_page {
                d.app.run_action(palette::Action::Open(scenes[0].clone()));
                d.ctrl('f');
            } else {
                d.key(KeyCode::Char('/'));
            }
            look_for(&mut d, find, with);
            match way {
                0 => d.keys(&vec![KeyCode::Enter; want.1]),
                1 => d.ctrl('r'),
                2 => d.keys(&vec![KeyCode::Enter; 2 * want.1]),
                _ => {
                    d.ctrl('r');
                    d.key(KeyCode::Char('y'));
                }
            }
            // The question closes by itself, the bar and the list don't.
            if way < 3 {
                d.key(KeyCode::Esc);
            }
            assert!(matches!(d.app.overlay, Overlay::None), "{}", d.screen());
            d.ctrl('s');
            let when = format!("{find} with {with}, way {way}: {}", d.app.msg);
            assert_eq!(words_in(&scenes[0]), want.0, "{when}");
            let other = if on_the_page { DRAFT } else { &want.0 };
            assert_eq!(words_in(&scenes[1]), other, "{when}");
            // And all of it can be taken back.
            for _ in 0..2 * want.1 {
                d.ctrl('z');
            }
            d.ctrl('s');
            for scene in &scenes {
                assert_eq!(words_in(scene), DRAFT, "{when}");
            }
        }
    }
}

/// Only what is lit up is replaced. A part of a word that somebody selected
/// is no match, even when it would be one on its own.
#[test]
fn a_piece_of_a_word_is_not_replaced_as_a_word() {
    let (mut d, scenes) = a_draft("replace-piece", "Don’t ask Donovan.\n");
    d.app.run_action(palette::Action::Open(scenes[0].clone()));
    d.ctrl('f');
    look_for(&mut d, "Don", "Bob");
    d.app.editor.select((0, 0), (0, 3));
    d.key(KeyCode::Enter);
    d.key(KeyCode::Esc);
    d.ctrl('s');
    assert_eq!(words_in(&scenes[0]), "Don’t ask Donovan.\n");
}
