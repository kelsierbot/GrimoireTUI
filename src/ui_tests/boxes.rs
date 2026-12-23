//! The boxes around a book: its writing sessions, the conflicts to settle,
//! the words that were recovered, where it's kept, and the spelling lists.
//! Each one says what it's for, takes a click, and fits a small window.

use super::*;
use grimoire_core::sessions;

const FIRST: &str = "---\ntitle: The Crossing\nstatus: draft\n---\n\nThe ferry left at dawn.\n";
const SECOND: &str =
    "---\ntitle: The Crossing\nstatus: draft\n---\n\nThe ferry left at noon, and late.\n";

/// A book with writing sessions on and two of them kept, or `None` where
/// there's no Git to keep them with.
fn two_sessions(tag: &str) -> Option<(PathBuf, PathBuf)> {
    if !sessions::git_available() {
        eprintln!("skipping {tag}: git isn't installed");
        return None;
    }
    let root = book(tag, true);
    let scene = first_scene(&root);
    fs::write(&scene, FIRST).unwrap();
    // Turning them on keeps the book as it is: that's the first one.
    sessions::enable(&root).unwrap();
    let _ = sessions::commit_session(&root, chrono::Local::now()).unwrap();
    fs::write(&scene, SECOND).unwrap();
    let kept = sessions::commit_session(&root, chrono::Local::now()).unwrap();
    assert!(kept.is_some(), "the second one is kept");
    Some((root, scene))
}

/// The desk the way the program opens it: it knows whether sessions are on.
fn desk(root: &Path, w: u16, h: u16) -> Desk {
    let mut d = Desk::open(root.to_path_buf(), w, h);
    d.app.sessions_on = sessions::is_enabled(root);
    d
}

/// The newest session open, on what changed in its first scene.
fn in_the_newest(root: &Path, w: u16, h: u16) -> Desk {
    let mut d = desk(root, w, h);
    d.app.open_sessions();
    d.draw();
    d.key(KeyCode::Enter);
    d.key(KeyCode::Enter);
    assert!(
        matches!(d.app.overlay, Overlay::SessionDiff { .. }),
        "{}",
        d.screen()
    );
    d
}

fn said_and_wrote(d: &mut Desk, path: &Path) -> String {
    assert!(d.app.commit_saves(), "{}", d.said());
    fs::read_to_string(path).unwrap()
}

#[test]
fn a_session_brings_a_scene_back_and_undo_takes_it_away() {
    let Some((root, scene)) = two_sessions("session-back") else {
        return;
    };
    let mut d = in_the_newest(&root, 100, 32);
    assert!(
        d.shows("THE CROSSING") && d.shows("cut then"),
        "{}",
        d.screen()
    );
    // What it says now is what that session left: nothing to do.
    d.key(KeyCode::Enter);
    assert!(d.said().contains("just as it was then"), "{}", d.said());
    // `b` is the scene as it was before that session.
    d.key(KeyCode::Char('b'));
    assert!(matches!(d.app.overlay, Overlay::None));
    assert_eq!(said_and_wrote(&mut d, &scene), FIRST);
    assert!(d.shows("left at dawn"), "and it's open: {}", d.screen());
    d.ctrl('z');
    assert_eq!(said_and_wrote(&mut d, &scene), SECOND, "{}", d.said());
}

#[test]
fn a_session_finds_a_scene_that_has_moved_since() {
    let Some((root, scene)) = two_sessions("session-moved") else {
        return;
    };
    // Renamed and carried to another chapter, by hand or in Grimoire.
    let manuscript = root.join("manuscript");
    let moved = manuscript.join("05-At-the-Quay.md");
    fs::rename(&scene, &moved).unwrap();
    let mut d = in_the_newest(&root, 100, 32);
    d.key(KeyCode::Char('b'));
    assert_eq!(said_and_wrote(&mut d, &moved), FIRST, "{}", d.said());
    assert!(!scene.exists(), "no second scene where it used to be");
}

#[test]
fn a_session_brings_back_a_scene_that_was_deleted() {
    let Some((root, scene)) = two_sessions("session-gone") else {
        return;
    };
    fs::remove_file(&scene).unwrap();
    let mut d = in_the_newest(&root, 100, 32);
    let scenes = d.app.project.nodes.len();
    d.key(KeyCode::Enter);
    assert_eq!(said_and_wrote(&mut d, &scene), SECOND, "{}", d.said());
    assert_eq!(d.app.project.nodes.len(), scenes + 1);
    assert!(
        d.said().contains("The Crossing is back in the book"),
        "{}",
        d.said()
    );
    assert!(d.shows("left at noon"), "and it's open: {}", d.screen());
    d.ctrl('z');
    assert!(!scene.exists(), "{}", d.said());
    assert!(in_trash(&root, "left at noon"), "it's in the Trash");
}

/// Going back from what changed leaves the session as it stood, and from
/// there it's back to the list.
#[test]
fn a_session_leads_back_step_by_step() {
    let Some((root, _)) = two_sessions("session-steps") else {
        return;
    };
    let mut d = in_the_newest(&root, 100, 32);
    let in_one = "The scenes and notes you worked on in this one.";
    d.key(KeyCode::Esc);
    assert!(d.shows(in_one), "{}", d.screen());
    d.key(KeyCode::Esc);
    assert!(d.shows("newest first"), "{}", d.screen());
    d.key(KeyCode::Esc);
    assert!(matches!(d.app.overlay, Overlay::None));
    // The same with the mouse: a click picks, a second one opens.
    d.app.open_sessions();
    d.draw();
    d.click_on("2 sessions");
    assert!(d.shows("newest first"), "a heading is no row");
    let newest = d.rows().iter().position(|r| r.contains("Today")).unwrap();
    d.click(20, newest as u16);
    assert!(d.shows(in_one), "{}", d.screen());
    d.click_on("The Crossing");
    assert!(d.shows("written then"), "{}", d.screen());
}

/// The first session holds the whole book. Its scenes come before the people
/// in the notebook, although "characters" is before "manuscript" on disk.
#[test]
fn the_story_comes_first_in_a_session() {
    if !sessions::git_available() {
        eprintln!("skipping session-order: git isn't installed");
        return;
    }
    let root = book("session-order", true);
    fs::create_dir_all(root.join("characters")).unwrap();
    fs::write(
        root.join("characters/Ada.md"),
        "# Ada\n\nShe keeps the light.\n",
    )
    .unwrap();
    sessions::enable(&root).unwrap();
    let _ = sessions::commit_session(&root, chrono::Local::now()).unwrap();
    let mut d = desk(&root, 100, 40);
    d.app.open_sessions();
    d.keys(&[KeyCode::End, KeyCode::Enter]);
    assert!(d.shows("the way it was that day"), "{}", d.screen());
    let Overlay::Sessions { changes, .. } = &d.app.overlay else {
        panic!("{}", d.screen());
    };
    let kept = &changes.as_ref().unwrap().1;
    let story: Vec<bool> = kept
        .iter()
        .map(|c| c.path.starts_with("manuscript"))
        .collect();
    assert!(story.contains(&false), "the notebook is there too");
    assert!(story.is_sorted_by(|a, b| a >= b), "{story:?}");
}

/// A long scene with one change in the middle: the box opens at the change,
/// reads on in both directions, and stops at both ends.
#[test]
fn what_changed_reads_from_the_first_line_to_the_last() {
    let Some((root, scene)) = two_sessions("session-long") else {
        return;
    };
    let line = |n: usize| format!("Line {n} of the crossing.\n\n");
    let text = |middle: &str| {
        let before: String = (1..=60).map(line).collect();
        let after: String = (62..=120).map(line).collect();
        format!("---\ntitle: The Crossing\n---\n\n{before}{middle}\n\n{after}The last words.\n")
    };
    for middle in ["Fog.", "Clear skies."] {
        fs::write(&scene, text(middle)).unwrap();
        let kept = sessions::commit_session(&root, chrono::Local::now()).unwrap();
        assert!(kept.is_some());
    }
    let mut d = in_the_newest(&root, 100, 32);
    assert!(d.shows("Clear skies."), "it opens at the change");
    d.key(KeyCode::Home);
    assert!(d.shows("Line 1 of the crossing."), "{}", d.screen());
    let top = d.rows();
    d.keys(&[KeyCode::Up, KeyCode::PageUp]);
    assert_eq!(d.rows(), top, "there's nothing above the first line");
    d.key(KeyCode::End);
    assert!(d.shows("The last words."), "{}", d.screen());
    let end = d.rows();
    d.keys(&[KeyCode::PageDown, KeyCode::Down, KeyCode::PageDown]);
    assert_eq!(d.rows(), end, "nor below the last one");
    d.key(KeyCode::Up);
    assert_ne!(d.rows(), end, "and one step back is one step");
}

/// Forty scenes in one session, a window with room for a few: the picked one
/// is always in sight.
#[test]
fn a_long_session_follows_the_pick() {
    let Some((root, scene)) = two_sessions("session-many") else {
        return;
    };
    for n in 2..=40 {
        let path = scene.with_file_name(format!("{n:02}-Scene-{n}.md"));
        fs::write(path, format!("---\ntitle: Scene {n}\n---\n\nWords.\n")).unwrap();
    }
    sessions::commit_session(&root, chrono::Local::now()).unwrap();
    let mut d = desk(&root, 80, 24);
    d.app.open_sessions();
    d.draw();
    d.key(KeyCode::Enter);
    assert!(
        d.shows("Scene 2 ") && !d.shows("Scene 40"),
        "{}",
        d.screen()
    );
    d.key(KeyCode::End);
    assert!(d.shows("Scene 40"), "{}", d.screen());
}

/// Turning sessions on asks first, says what for, and Esc leaves it off.
#[test]
fn sessions_are_offered_in_plain_words() {
    let root = book("session-offer", true);
    if !sessions::git_available() {
        return;
    }
    let mut d = desk(&root, 80, 24);
    d.app.open_sessions();
    d.draw();
    assert!(d.shows("Act Two · 1,240 words"), "{}", d.screen());
    d.key(KeyCode::Esc);
    assert!(!sessions::is_enabled(&root), "Esc is no");
    d.app.open_sessions();
    d.draw();
    d.click_on("Enter turn it on for this book");
    assert!(sessions::is_enabled(&root), "{}", d.screen());
    assert!(
        d.shows("The book when you turned this on"),
        "{}",
        d.screen()
    );
}

/// The scene it belonged to is gone: the copy can be the scene, or go. It
/// can't be a second scene beside nothing, so that isn't offered.
#[test]
fn a_copy_whose_scene_is_gone_becomes_the_scene() {
    let (root, scene, copy) = conflicted("conflict-lone");
    fs::remove_file(&scene).unwrap();
    let mut d = Desk::open(root, 100, 32);
    d.app.open_conflicts();
    d.draw();
    d.key(KeyCode::Enter);
    assert!(d.shows("Make it the scene"), "{}", d.screen());
    assert!(!d.shows("Keep both"), "{}", d.screen());
    d.key(KeyCode::Char('3'));
    assert!(
        matches!(d.app.overlay, Overlay::Settle { .. }),
        "3 is nothing here"
    );
    d.key(KeyCode::Enter);
    assert!(fs::read_to_string(&scene).unwrap().contains("at noon"));
    assert!(!copy.exists());
    d.ctrl('z');
    assert!(copy.exists() && !scene.exists(), "{}", d.said());
}

/// A click picks a way, a second one goes that way: the same in the box for
/// a conflict, for recovered words and for where a book is kept.
#[test]
fn the_ways_to_go_on_take_a_click() {
    let (root, scene, copy) = conflicted("ways-click");
    let mut d = Desk::open(root, 100, 32);
    d.app.open_conflicts();
    d.draw();
    d.click_on("Dropbox copy");
    assert!(d.shows("Take the Dropbox copy"), "{}", d.screen());
    d.click_on("Keep the scene as it is");
    assert!(copy.exists(), "the first click only picks");
    d.click_on("Keep the scene as it is");
    assert!(!copy.exists() && scene.exists(), "{}", d.said());

    let root = book("ways-recover", true);
    let scene = first_scene(&root);
    left_behind(&root, &scene, "Words from before.\n");
    let mut d = Desk::open(root, 80, 24);
    assert!(d.shows("RECOVERED WORDS"), "{}", d.screen());
    d.click_on("Put them back");
    assert!(matches!(d.app.overlay, Overlay::None), "{}", d.screen());
    assert!(d.shows("Words from before."), "{}", d.screen());

    let mut d = Desk::open(book("ways-kept", true), 80, 24);
    d.app.open_kept();
    d.draw();
    let picked = |d: &Desk| match d.app.overlay {
        Overlay::Kept { sel, .. } => sel,
        _ => panic!("{}", d.screen()),
    };
    assert_eq!(picked(&d), 0);
    d.click_on("Save a copy");
    assert_eq!(picked(&d), 1, "{}", d.screen());
}

/// Every one of these boxes stands whole in the smallest window: its title,
/// its keys and the way back.
#[test]
fn the_boxes_around_a_book_fit_a_small_window() {
    let Some((root, _)) = two_sessions("boxes-fit") else {
        return;
    };
    let mut d = desk(&root, 80, 24);
    for (w, h) in [(80, 24), (60, 20)] {
        d.app.sessions_on = true;
        d.resize(w, h);
        let whole = |d: &Desk, title: &str| {
            assert!(
                d.shows(title) && d.shows("Esc ") && d.shows("└") && d.shows("┘"),
                "{w}x{h} {title}:\n{}",
                d.screen()
            );
        };
        d.app.open_sessions();
        d.draw();
        whole(&d, "WRITING SESSIONS");
        d.key(KeyCode::Enter);
        whole(&d, "WRITING SESSIONS");
        d.key(KeyCode::Enter);
        whole(&d, "THE CROSSING");
        d.keys(&[KeyCode::Esc, KeyCode::Esc, KeyCode::Esc]);
        d.app.open_kept();
        d.draw();
        whole(&d, "WHERE THIS BOOK IS KEPT");
        d.key(KeyCode::Esc);
        d.app.sessions_on = false;
        d.app.open_sessions();
        d.draw();
        whole(&d, "WRITING SESSIONS");
        d.key(KeyCode::Esc);
    }
}

/// Names in the notebook, and each of them a letter short in the first scene.
const NAMES: [&str; 16] = [
    "Vaelthar", "Oskeldin", "Brimwick", "Tamsorel", "Quenrith", "Halvorne", "Jesperik", "Mirandel",
    "Cordovan", "Ysoldine", "Farrowen", "Grelmond", "Lucentia", "Pellagor", "Rothgarn", "Zephyrin",
];

/// More names than the box has rows: every one can be reached, and says which
/// scenes it's in.
#[test]
fn every_name_that_drifted_can_be_reached() {
    let root = book("names-many", true);
    for name in NAMES {
        let note = root.join(format!("characters/{}.md", name.to_lowercase()));
        fs::write(note, format!("---\ntitle: {name}\n---\n\nSomebody.\n")).unwrap();
    }
    let short = |n: &str| n[..n.len() - 1].to_string();
    let words: Vec<String> = NAMES.iter().map(|n| short(n)).collect();
    let scene = first_scene(&root);
    let text = format!(
        "---\ntitle: The Crossing\n---\n\n{} left.\n",
        words.join(" and ")
    );
    fs::write(&scene, text).unwrap();
    let mut d = Desk::open(root, 80, 18);
    d.app.check_names();
    d.draw();
    let Overlay::Names { drifts, .. } = &d.app.overlay else {
        panic!("{}", d.screen());
    };
    assert_eq!(drifts.len(), NAMES.len());
    let last = drifts.last().unwrap().variant.clone();
    assert!(!d.shows(&last), "it's further down: {}", d.screen());
    d.key(KeyCode::End);
    assert!(d.shows(&format!("▸ {last} →")), "{}", d.screen());
    assert!(d.shows("In The Crossing"), "{}", d.screen());
    // A click picks the one above it, a second one goes to the word.
    let Overlay::Names { drifts, sel } = &d.app.overlay else {
        panic!("{}", d.screen());
    };
    let above = drifts[sel - 1].variant.clone();
    d.click_on(&format!("{above} →"));
    assert!(d.shows(&format!("▸ {above} →")), "{}", d.screen());
    d.click_on(&format!("{above} →"));
    assert!(matches!(d.app.overlay, Overlay::None), "{}", d.screen());
    assert_eq!(d.app.focus, Focus::Editor);
}

/// A click in the list of taught words picks one and no more: `d` is what
/// forgets it.
#[test]
fn a_click_on_a_taught_word_only_picks_it() {
    let root = book("taught-click", true);
    fs::write(root.join("dictionary.txt"), "Vaelthar\nOren\nZephyrin\n").unwrap();
    let mut d = Desk::open(root.clone(), 80, 24);
    d.key(KeyCode::Esc);
    d.choose("Settings");
    d.choose("Words spellcheck was taught…");
    assert!(d.shows("WORDS SPELLCHECK WAS TAUGHT"), "{}", d.screen());
    for _ in 0..2 {
        d.click_on("Vaelthar");
        assert!(d.shows("▸ Vaelthar"), "{}", d.screen());
    }
    d.click_on("d check it again");
    let left = fs::read_to_string(root.join("dictionary.txt")).unwrap();
    assert_eq!(left, "Oren\nZephyrin\n", "{}", d.screen());
}
