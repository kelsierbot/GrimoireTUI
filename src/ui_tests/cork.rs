//! The corkboard: what's on it, what's written on a card, and taking it back.

use super::*;
use grimoire_core::cork;

/// Two acts. In Act One, two chapters with one name and one with no scenes;
/// Act Two has nothing in it yet.
fn act_book(tag: &str) -> PathBuf {
    let root = book(tag, true);
    let all = root.join("manuscript");
    fs::remove_dir_all(&all).unwrap();
    let scene = |at: &str, title: &str, front: &str, words: &str| {
        let path = all.join(at);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(
            &path,
            format!("---\ntitle: \"{title}\"\n{front}---\n\n{words}\n"),
        )
        .unwrap();
    };
    scene(
        "01-Act-One/01-Interlude/01-The-Boat.md",
        "The Boat",
        "status: draft\npov: Maren\nsynopsis: Maren rows out alone.\n",
        "The boat was late.",
    );
    scene(
        "01-Act-One/01-Interlude/02-The-Quay.md",
        "The Quay",
        "status: idea\npov: Tobias\n",
        "Somebody was whistling on the quay.",
    );
    scene(
        "01-Act-One/02-Interlude/01-The-Flood.md",
        "The Flood",
        "status: draft\npov: maren\ntarget: 100\n",
        "Water, and then more water.",
    );
    fs::create_dir_all(all.join("01-Act-One/03-After")).unwrap();
    fs::create_dir_all(all.join("02-Act-Two")).unwrap();
    root
}

pub(super) fn board_desk(tag: &str, w: u16, h: u16) -> Desk {
    let mut d = Desk::open(act_book(tag), w, h);
    d.key(KeyCode::Home);
    d.key(KeyCode::Char('b'));
    assert!(on_board(&d), "{}", d.screen());
    d
}

fn on_board(d: &Desk) -> bool {
    matches!(d.app.overlay, Overlay::Cork { .. })
}

/// The board as it stands: which part, and its cards by chapter.
fn cards(d: &Desk) -> Vec<cork::Card> {
    let Overlay::Cork { scope, .. } = &d.app.overlay else {
        panic!("the board isn't up\n{}", d.screen());
    };
    cork::board(&d.app.project, d.app.cork_scope(scope))
        .into_iter()
        .flat_map(|g| g.cards)
        .collect()
}

fn titles(d: &Desk) -> Vec<String> {
    cards(d).into_iter().map(|c| c.title).collect()
}

/// The card that's picked.
fn picked(d: &Desk) -> cork::Card {
    let Overlay::Cork { sel, .. } = &d.app.overlay else {
        panic!("the board isn't up\n{}", d.screen());
    };
    cards(d).swap_remove(*sel)
}

/// The file behind the picked card, as it is once it's saved.
fn on_disk(d: &mut Desk) -> String {
    assert!(d.app.commit_saves());
    fs::read_to_string(&d.app.project.nodes[picked(d).idx].path).unwrap()
}

#[test]
fn what_is_written_on_a_card_is_one_step_to_undo() {
    let mut d = board_desk("cork-undo", 120, 40);
    assert_eq!(picked(&d).title, "The Boat");
    let before = on_disk(&mut d);

    // How far along it is.
    d.key(KeyCode::Char('s'));
    let revised = on_disk(&mut d);
    assert!(revised.contains("status: revised"), "{revised}");
    assert!(d.status().contains("saved: the status of The Boat"));
    // What happens in it.
    d.key(KeyCode::Char('e'));
    d.typed(" It's a trap.");
    d.key(KeyCode::Enter);
    let told = on_disk(&mut d);
    assert!(
        told.contains("Maren rows out alone. It's a trap."),
        "{told}"
    );
    // Whose eyes.
    d.key(KeyCode::Char('v'));
    for _ in 0..5 {
        d.key(KeyCode::Backspace);
    }
    d.typed("Ilse");
    d.key(KeyCode::Enter);
    let seen = on_disk(&mut d);
    assert!(seen.contains("pov: Ilse"), "{seen}");
    assert!(d.shows("Ilse"));

    // Back, one step at a time, on the board and on disk alike.
    for (was, pov, status) in [
        (&told, "Maren", "revised"),
        (&revised, "Maren", "revised"),
        (&before, "Maren", "draft"),
    ] {
        d.ctrl('z');
        assert!(on_board(&d));
        assert_eq!(&on_disk(&mut d), was);
        assert_eq!(picked(&d).pov.as_deref(), Some(pov));
        assert_eq!(picked(&d).status.as_deref(), Some(status));
    }
    // And forward again.
    for now in [&revised, &told, &seen] {
        d.ctrl('y');
        assert_eq!(&on_disk(&mut d), now);
    }
    assert_eq!(picked(&d).title, "The Boat");
}

#[test]
fn a_card_left_as_it_was_leaves_nothing_to_undo() {
    let mut d = board_desk("cork-same", 120, 40);
    let before = on_disk(&mut d);
    d.key(KeyCode::Char('e'));
    d.key(KeyCode::Enter);
    assert!(d.status().contains("nothing changed"), "{}", d.status());
    d.key(KeyCode::Char('e'));
    d.typed(" Or not.");
    d.key(KeyCode::Esc);
    assert_eq!(on_disk(&mut d), before);
    // Nothing was done, so there's nothing to take back.
    d.ctrl('z');
    assert_eq!(on_disk(&mut d), before);
    assert!(d.status().contains("nothing to undo"), "{}", d.status());
}

#[test]
fn a_card_moved_added_or_deleted_goes_back_with_the_board_still_up() {
    let mut d = board_desk("cork-undo-tree", 120, 40);
    let before = titles(&d);
    assert_eq!(before, ["The Boat", "The Quay", "The Flood"]);

    d.key(KeyCode::Char('>'));
    assert_eq!(titles(&d), ["The Quay", "The Boat", "The Flood"]);
    assert_eq!(picked(&d).title, "The Boat");
    d.ctrl('z');
    assert_eq!(titles(&d), before);
    assert_eq!(picked(&d).title, "The Boat", "it stays picked");

    d.key(KeyCode::Char('n'));
    d.typed("The Lamp");
    d.key(KeyCode::Enter);
    assert_eq!(picked(&d).title, "The Lamp");
    d.ctrl('z');
    assert_eq!(titles(&d), before);

    d.key(KeyCode::Home);
    d.key(KeyCode::Right);
    d.key(KeyCode::Char('d'));
    d.key(KeyCode::Char('y'));
    assert_eq!(titles(&d), ["The Boat", "The Flood"]);
    d.ctrl('z');
    assert_eq!(titles(&d), before);
    assert_eq!(picked(&d).title, "The Quay", "it comes back picked");
}

/// The book is read again when a card moves or changes its name. What was
/// written on it before that still comes off, one step after the other.
#[test]
fn steps_go_back_through_a_move_and_a_new_name() {
    let mut d = board_desk("cork-undo-many", 120, 40);
    let before = on_disk(&mut d);
    d.key(KeyCode::Char('s'));
    d.key(KeyCode::Char('>'));
    d.key(KeyCode::Char('e'));
    d.typed(" In fog.");
    d.key(KeyCode::Enter);
    d.key(KeyCode::Char('r'));
    d.typed("The Ferry");
    d.key(KeyCode::Enter);
    d.key(KeyCode::Char('s'));
    assert_eq!(titles(&d), ["The Quay", "The Ferry", "The Flood"]);
    assert_eq!(picked(&d).status.as_deref(), Some("done"));
    for left in (0..5).rev() {
        d.ctrl('z');
        assert!(!d.status().contains("couldn't"), "{left}: {}", d.status());
    }
    assert_eq!(titles(&d), ["The Boat", "The Quay", "The Flood"]);
    assert_eq!(picked(&d).title, "The Boat");
    assert_eq!(on_disk(&mut d), before);
    for left in (0..5).rev() {
        d.ctrl('y');
        assert!(!d.status().contains("couldn't"), "{left}: {}", d.status());
    }
    assert_eq!(titles(&d), ["The Quay", "The Ferry", "The Flood"]);
    let last = picked(&d);
    assert_eq!(last.title, "The Ferry");
    assert_eq!(last.status.as_deref(), Some("done"));
    assert_eq!(
        last.synopsis.as_deref(),
        Some("Maren rows out alone. In fog.")
    );
}

/// Details changed in their own box are a step in the outline's undo; and
/// while writing, of the page's, until something is typed.
#[test]
fn a_scenes_details_are_one_step_to_undo() {
    let root = act_book("details-undo");
    let file = root.join("manuscript/01-Act-One/01-Interlude/01-The-Boat.md");
    let before = fs::read_to_string(&file).unwrap();
    let saved = |d: &mut Desk| {
        assert!(d.app.commit_saves());
        fs::read_to_string(&file).unwrap()
    };
    let mut d = Desk::open(root, 120, 40);
    d.app.reveal(
        d.app
            .project
            .nodes
            .iter()
            .position(|n| n.path == file)
            .unwrap(),
    );
    d.app.focus = Focus::Tree;
    let change = |d: &mut Desk| {
        d.app.open_details();
        d.draw();
        // Status first: one on from draft; then the synopsis.
        d.key(KeyCode::Right);
        d.key(KeyCode::Down);
        d.key(KeyCode::Down);
        d.typed(" At night.");
        d.key(KeyCode::Enter);
        let now = saved(d);
        assert!(now.contains("status: revised"), "{now}");
        assert!(now.contains("alone. At night."), "{now}");
        now
    };
    let after = change(&mut d);
    d.ctrl('z');
    assert_eq!(saved(&mut d), before);
    d.ctrl('y');
    assert_eq!(saved(&mut d), after);
    d.ctrl('z');

    // The same from the page it belongs to.
    d.key(KeyCode::Enter);
    assert_eq!(d.app.focus, Focus::Editor);
    change(&mut d);
    d.ctrl('z');
    assert_eq!(saved(&mut d), before);
    change(&mut d);
    // Once something is typed, Ctrl-Z is the words' again.
    d.typed("Fog. ");
    d.ctrl('z');
    let now = saved(&mut d);
    assert!(!now.contains("Fog."), "{now}");
    assert!(now.contains("status: revised"), "{now}");
}

#[test]
fn a_step_that_was_overtaken_says_so_and_changes_nothing() {
    let mut d = board_desk("cork-overtaken", 120, 40);
    d.key(KeyCode::Char('s'));
    let i = picked(&d).idx;
    // Another program, or the same scene's file, says otherwise by now.
    d.app.project.nodes[i].set_meta("status", "done");
    d.app.project.nodes[i].dirty = true;
    d.ctrl('z');
    assert!(d.status().contains("couldn't undo"), "{}", d.status());
    assert_eq!(picked(&d).status.as_deref(), Some("done"));
}

#[test]
fn the_board_works_with_the_mouse() {
    let mut d = board_desk("cork-mouse", 120, 40);
    // A click picks, and a click on the picked one opens.
    d.click_on("The Quay");
    assert_eq!(picked(&d).title, "The Quay");
    // Its border is the card too.
    let (x, y) = d.place(" The Flood ").unwrap();
    d.click(x + 1, y + 5);
    assert_eq!(picked(&d).title, "The Flood");
    d.click_on("Somebody was whistling");
    assert_eq!(picked(&d).title, "The Quay");

    // A name lights its scenes, the same name again lights everyone's.
    let lit = |d: &Desk| match &d.app.overlay {
        Overlay::Cork { pov, .. } => pov.clone(),
        _ => panic!("the board isn't up"),
    };
    d.click_on("■ Maren");
    assert_eq!(lit(&d).as_deref(), Some("Maren"));
    assert_eq!(picked(&d).title, "The Boat", "one of hers is picked");
    d.click_on("■ Tobias");
    assert_eq!(lit(&d).as_deref(), Some("Tobias"));
    d.click_on("■ Tobias");
    assert_eq!(lit(&d), None);

    // The arrows beside the name turn to the other boards.
    assert!(d.shows("◂ Act One ▸"));
    let (x, y) = d.place("◂ Act One ▸").unwrap();
    d.click(x + 10, y);
    assert!(d.shows("◂ Act Two ▸"), "{}", d.screen());
    let (x, y) = d.place("◂ Act Two ▸").unwrap();
    d.click(x, y);
    assert!(d.shows("◂ Act One ▸"), "{}", d.screen());

    d.click_on("Water, and then");
    d.click_on("Water, and then");
    assert!(!on_board(&d));
    let open = d.app.open.expect("a scene is open");
    assert_eq!(d.app.project.nodes[open].title, "The Flood");
}

/// What a card asks in a box of its own comes back to that card, and not to
/// whichever scene is open.
#[test]
fn a_box_asked_for_by_a_card_comes_back_to_it() {
    let mut d = board_desk("cork-back", 120, 40);
    d.key(KeyCode::Enter);
    assert!(!on_board(&d));
    d.app.open_cork();
    d.key(KeyCode::Down);
    assert_eq!(picked(&d).title, "The Flood");
    d.key(KeyCode::Char('i'));
    assert!(matches!(d.app.overlay, Overlay::Details { .. }));
    d.key(KeyCode::Esc);
    assert_eq!(picked(&d).title, "The Flood");
    d.key(KeyCode::Char('r'));
    d.typed("High Water");
    d.key(KeyCode::Enter);
    assert_eq!(picked(&d).title, "High Water");
    // And the page has the keys again once it closes.
    d.key(KeyCode::Esc);
    assert_eq!(d.app.focus, Focus::Editor);
}

/// An act without a chapter can't hold a scene yet: it gets a chapter first,
/// and its first scene right after.
#[test]
fn a_board_with_nothing_on_it_starts_with_a_chapter() {
    let mut d = board_desk("cork-empty", 120, 40);
    d.key(KeyCode::Char(']'));
    assert!(d.shows("No scenes here yet"), "{}", d.screen());
    assert!(d.shows("n first scene"));
    d.key(KeyCode::Char('n'));
    d.typed("The Lighthouse");
    d.key(KeyCode::Enter);
    assert!(
        matches!(d.app.overlay, Overlay::Create { .. }),
        "{}",
        d.screen()
    );
    d.typed("The Stairs");
    d.key(KeyCode::Enter);
    assert_eq!(titles(&d), ["The Stairs"]);
    assert!(d.shows("◂ Act Two ▸"), "{}", d.screen());
    assert!(d.shows("The Lighthouse"));

    // A chapter with no scenes, alone on its board, takes the scene itself.
    d.key(KeyCode::Char('d'));
    d.key(KeyCode::Char('y'));
    assert!(d.shows("No scenes here yet"), "{}", d.screen());
    d.key(KeyCode::Char('n'));
    d.typed("The Lamp Room");
    d.key(KeyCode::Enter);
    assert_eq!(titles(&d), ["The Lamp Room"]);
}

#[test]
fn chapters_with_one_name_and_none_of_their_own_scenes_each_have_a_heading() {
    let d = board_desk("cork-heads", 120, 40);
    let rows = d.rows();
    let heads = |words: &str| rows.iter().filter(|r| r.contains(words)).count();
    assert_eq!(heads("Interlude"), 2, "{}", d.screen());
    assert!(
        rows.iter()
            .any(|r| r.contains("After") && r.contains("no scenes yet"))
    );
    assert!(d.shows("3 chapters · 3 scenes"));
}

#[test]
fn the_whole_book_is_one_board_and_says_which_act_each_chapter_is_in() {
    let mut d = board_desk("cork-whole", 120, 40);
    d.key(KeyCode::Char('['));
    assert!(d.shows("◂ The whole book ▸"), "{}", d.screen());
    assert!(d.shows("Act One › Interlude"));
    // A step shown there doesn't turn the board to one act.
    d.key(KeyCode::Char('s'));
    d.ctrl('z');
    assert!(d.shows("◂ The whole book ▸"), "{}", d.screen());
}

/// However long the line gets, the place where the next letter goes shows.
#[test]
fn a_long_line_on_a_card_shows_where_it_is_typed() {
    let mut d = board_desk("cork-long", 120, 40);
    d.key(KeyCode::Right);
    d.key(KeyCode::Char('e'));
    assert!(d.shows("what happens, in a line"), "{}", d.screen());
    for n in 0..30 {
        d.typed(&format!("word{n} "));
        assert!(d.shows("█"), "after {n}\n{}", d.screen());
        assert!(d.shows(&format!("word{n}")), "after {n}\n{}", d.screen());
    }
    d.key(KeyCode::Home);
    assert!(d.shows("▏word0"), "{}", d.screen());
}

/// In a small window: the whole foot, and all of the picked card, wherever
/// it is on the board.
#[test]
fn the_board_fits_a_small_window() {
    let root = act_book("cork-small");
    for n in 3..=9 {
        fs::write(
            root.join(format!(
                "manuscript/01-Act-One/01-Interlude/{n:02}-Wave-{n}.md"
            )),
            format!(
                "---\ntitle: \"Wave {n}\"\nsynopsis: It comes in.\ntarget: {n}00\n---\n\nSalt.\n"
            ),
        )
        .unwrap();
    }
    let mut d = Desk::open(root, 80, 24);
    d.app.open_cork();
    d.draw();
    assert!(d.shows("Esc close"), "{}", d.screen());
    assert!(d.shows("d delete"), "{}", d.screen());
    for _ in 0..12 {
        let card = picked(&d);
        let (x, y) = d
            .place(&format!(" {} ", card.title))
            .unwrap_or_else(|| panic!("{} isn't in view\n{}", card.title, d.screen()));
        let last: String = d.rows()[y as usize + 5]
            .chars()
            .skip(x as usize - 2)
            .take(3)
            .collect();
        assert!(
            last.starts_with(['└', '┖']),
            "{}\n{}",
            card.title,
            d.screen()
        );
        d.key(KeyCode::Right);
    }
}

/// A scene that isn't saved yet keeps what's written about it when the book
/// is read again, and shows it.
#[test]
fn an_unsaved_scene_shows_its_own_details_after_the_book_is_read_again() {
    let mut d = board_desk("cork-reload", 120, 40);
    let i = picked(&d).idx;
    d.app.project.nodes[i].set_meta("status", "done");
    d.app.project.nodes[i].set_meta("pov", "Ilse");
    d.app.project.nodes[i].dirty = true;
    d.app.reload_tree().unwrap();
    assert_eq!(picked(&d).status.as_deref(), Some("done"));
    assert_eq!(picked(&d).pov.as_deref(), Some("Ilse"));
}

/// The bar only says the numbers again: a name is worth more than it.
#[test]
fn a_name_on_a_card_is_whole_before_there_is_a_bar() {
    let mut d = board_desk("cork-name", 120, 40);
    let i = picked(&d).idx;
    d.app.project.nodes[i].set_meta("target", "1500");
    d.app.project.nodes[i].set_meta("pov", "Bo");
    d.draw();
    let bar = |d: &Desk| d.rows().iter().any(|r| r.contains("Bo") && r.contains('━'));
    assert!(bar(&d), "{}", d.screen());
    d.app.project.nodes[i].set_meta("pov", "Lighthouse Man");
    d.draw();
    let whole = |r: &String| r.contains("Lighthouse Man") && r.contains("of 1,500 words");
    assert!(d.rows().iter().any(whole), "{}", d.screen());
}
