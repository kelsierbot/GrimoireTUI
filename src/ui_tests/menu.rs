//! The Esc menu: every group in view, one sentence for each row, and typing
//! that looks for things. Ctrl-K reads the same table, so it's tested here.

use super::*;
use crate::app::overlays::about_row;
use crate::palette::{Action, Item, entries, filter};
use crate::text::wrap_words;

/// Everything the menu can ever hold, whether it's offered now or not.
pub(super) fn every_row(app: &App) -> Vec<(Sub, Item)> {
    Sub::ALL
        .into_iter()
        .flat_map(|sub| app.group(sub).into_iter().map(move |row| (sub, row)))
        .collect()
}

fn names(rows: Vec<Item>) -> Vec<String> {
    rows.into_iter().map(|row| row.name).collect()
}

/// Every switch the other way, so a row that reads two ways reads both.
fn switched(app: &mut App, on: bool) {
    app.focus_mode = on;
    app.echo_on = on;
    app.spell_on = on;
    app.icons_on = on;
    app.typewriter = on;
    app.music.enabled = on;
    if app.pomo.running() != on {
        app.pomo.toggle();
    }
}

/// What Ctrl-K puts first for these words.
fn first_for(app: &App, words: &str) -> String {
    let found = filter(&entries(app), words);
    found.first().map_or(String::new(), |e| e.label.clone())
}

#[test]
fn esc_shows_every_group_and_what_the_first_one_holds() {
    let mut d = Desk::open(book("menu-all", true), 80, 24);
    d.key(KeyCode::Tab);
    d.key(KeyCode::Esc);
    for words in Sub::ALL.map(Sub::name) {
        assert!(d.shows(words), "no {words}:\n{}", d.screen());
    }
    assert!(d.shows("Find anything…") && d.shows("Quit Grimoire"));
    assert!(
        d.shows("▸ Write") && d.shows("Focus mode"),
        "{}",
        d.screen()
    );
    // The next group shows what it holds before it's opened.
    d.key(KeyCode::Down);
    assert!(d.shows("▸ Revise") && d.shows("Find & replace…"));
    assert!(!d.shows("Focus mode"), "{}", d.screen());
}

/// A menu that has to be read is a page. Nine rows to choose from at the left,
/// ten at the most in a group, whatever is switched on.
#[test]
fn the_menu_stays_short_enough_to_look_over() {
    let mut d = Desk::open(book("menu-short", true), 120, 35);
    d.key(KeyCode::Tab);
    d.app.pomo.toggle();
    switched(&mut d.app, true);
    let doors = names(d.app.menu());
    assert_eq!(doors.first().unwrap(), "Find anything…");
    assert_eq!(doors.last().unwrap(), "Quit Grimoire");
    assert_eq!(doors.len(), 10, "{doors:?}");
    for i in 0..d.app.visible.len() {
        d.app.sel = i;
        for sub in Sub::ALL {
            let rows = names(d.app.submenu(sub));
            assert!(!rows.is_empty(), "{} is empty", sub.name());
            assert!(rows.len() <= 10, "{}: {rows:?}", sub.name());
        }
    }
}

#[test]
fn every_menu_row_says_what_it_does_and_has_a_help_topic() {
    let d = Desk::open(book("menu-about", true), 120, 35);
    let mut rows = d.app.menu();
    rows.push(Item::new("Settle conflicts…", Action::Conflicts));
    rows.extend(every_row(&d.app).into_iter().map(|(_, row)| row));
    for Item { name, action, .. } in rows {
        let (says, topic) = about_row(&action, "chapter");
        assert!(!says.is_empty(), "{name} says nothing");
        assert!(!says.contains('—'), "{name}: no em dashes");
        assert!(says.ends_with('.'), "{name}: {says}");
        // Two rows of the box, and no more.
        assert!(
            wrap_words(&says, 70).len() <= 2,
            "{name} says too much: {says}"
        );
        assert_eq!(
            crate::help::TOPICS[crate::help::index(topic)].id,
            topic,
            "{name}"
        );
    }
}

/// Every row can be reached, read whole and understood in a plain 80x24
/// window: its name, its key and all of its sentence.
#[test]
fn every_row_can_be_read_whole_in_a_small_window() {
    let mut d = Desk::open(book("menu-whole", true), 80, 24);
    d.key(KeyCode::Tab);
    for on in [false, true] {
        switched(&mut d.app, on);
        d.app.focus_mode = false;
        for sub in Sub::ALL {
            let rows = d.app.submenu(sub);
            for (sel, row) in rows.iter().enumerate() {
                d.app.overlay = Overlay::Sub { sub, sel };
                d.draw();
                let screen = d.screen();
                assert!(screen.contains(&format!("▸ {}", row.name)), "{screen}");
                assert!(screen.contains(&row.is), "{} › {}", row.name, row.is);
                assert!(screen.contains(&row.key), "{} › {}", row.name, row.key);
                let (says, _) = about_row(&row.action, "act");
                assert!(d.said().contains("GRIMOIRE"));
                for l in wrap_words(&says, 70) {
                    assert!(screen.contains(&l), "{} lost {l:?}:\n{screen}", row.name);
                }
            }
        }
    }
}

#[test]
fn the_highlighted_row_explains_itself_and_question_mark_opens_its_page() {
    let mut d = Desk::open(book("menu-explain", true), 120, 35);
    d.key(KeyCode::Tab);
    d.key(KeyCode::Esc);
    d.choose("Revise");
    for _ in 0..10 {
        if d.shows("▸ Show repeated words") {
            break;
        }
        d.key(KeyCode::Down);
    }
    assert!(d.shows("like “the lamp… the lamp”"), "{}", d.screen());
    let inside = d.app.overlay.clone();
    d.key(KeyCode::Char('?'));
    assert_eq!(help_topic(&d), Some("revision"));
    d.key(KeyCode::Esc);
    assert_eq!(
        d.app.overlay, inside,
        "closing the help comes back to the row"
    );
}

#[test]
fn esc_goes_back_one_step_at_a_time() {
    let mut d = Desk::open(book("menu-steps", true), 120, 35);
    d.key(KeyCode::Esc);
    d.choose("Settings");
    assert!(d.shows("▸ Themes…"), "{}", d.screen());
    d.key(KeyCode::Esc);
    assert!(d.shows("▸ Settings"), "back on the group: {}", d.screen());
    d.key(KeyCode::Esc);
    assert_eq!(d.app.overlay, Overlay::None);
}

/// The arrows only ever move. Going right on Quit doesn't quit, and going
/// right in a group doesn't do what the row says.
#[test]
fn arrows_go_in_and_out_and_never_do_anything() {
    let mut d = Desk::open(book("menu-arrows", true), 120, 35);
    d.key(KeyCode::Tab);
    d.key(KeyCode::Esc);
    d.key(KeyCode::Right);
    assert!(d.shows("▸ Focus mode"), "{}", d.screen());
    let inside = d.app.overlay.clone();
    d.key(KeyCode::Right);
    d.key(KeyCode::Char('l'));
    assert_eq!(d.app.overlay, inside);
    assert!(!d.app.focus_mode);
    d.key(KeyCode::Left);
    assert!(d.shows("▸ Write"), "{}", d.screen());
    d.key(KeyCode::Left);
    assert!(d.menu_open(), "nothing further left");
    d.key(KeyCode::Up);
    d.key(KeyCode::Up);
    assert!(
        d.shows("▸ Quit Grimoire"),
        "round to the end: {}",
        d.screen()
    );
    d.key(KeyCode::Right);
    assert!(d.menu_open() && !d.left);
}

/// A switch stays where it is and shows how it stands now.
#[test]
fn a_switch_stays_open_and_shows_its_new_state() {
    let mut d = Desk::open(book("menu-switch", true), 120, 35);
    d.key(KeyCode::Esc);
    d.choose("Settings");
    let was = d.app.icons_on;
    d.choose("Outline icons");
    assert_eq!(d.app.icons_on, !was);
    let row = d.rows().into_iter().find(|r| r.contains("▸ Outline icons"));
    let row = row.unwrap_or_else(|| panic!("the menu closed:\n{}", d.screen()));
    assert!(row.contains(if was { " off" } else { " on" }), "{row}");
}

#[test]
fn typing_in_the_menu_looks_for_it() {
    let mut d = Desk::open(book("menu-type", true), 120, 35);
    d.key(KeyCode::Tab);
    let query = |d: &Desk| match &d.app.overlay {
        Overlay::Palette { query, .. } => Some(query.clone()),
        _ => None,
    };
    d.key(KeyCode::Esc);
    d.typed("theme");
    assert_eq!(query(&d).as_deref(), Some("theme"));
    d.key(KeyCode::Enter);
    assert!(matches!(d.app.overlay, Overlay::Themes { .. }));
    d.key(KeyCode::Esc);

    // A word that starts with a letter that moves is still that word.
    for word in ["help", "look", "keep"] {
        d.app.overlay = Overlay::None;
        d.key(KeyCode::Esc);
        d.typed(word);
        assert_eq!(query(&d).as_deref(), Some(word));
    }
    // Moving with j and then typing isn't a word with a j in it.
    d.app.overlay = Overlay::None;
    d.key(KeyCode::Esc);
    d.typed("jj");
    assert!(d.shows("▸ Outline"), "{}", d.screen());
    d.typed("n");
    assert_eq!(query(&d).as_deref(), Some("n"));
    // From inside a group too, and / opens the search with nothing in it.
    d.app.overlay = Overlay::None;
    d.key(KeyCode::Esc);
    d.choose("Books");
    d.typed("/");
    assert_eq!(query(&d).as_deref(), Some(""));
    // Ctrl-K is on the menu's first row, so it works in the menu.
    d.app.overlay = Overlay::None;
    d.key(KeyCode::Esc);
    d.ctrl('k');
    assert_eq!(query(&d).as_deref(), Some(""));
}

/// The menu answers the mouse: a click on a group shows what it holds, and a
/// click on a row at the right does it.
#[test]
fn the_menu_answers_the_mouse() {
    let mut d = Desk::open(book("menu-mouse", true), 120, 40);
    d.key(KeyCode::Esc);
    d.click_on("Goals & progress");
    assert!(
        d.menu_open() && d.shows("Writing sessions…"),
        "{}",
        d.screen()
    );
    d.click_on("Settings");
    assert!(d.menu_open() && d.shows("Outline icons"), "{}", d.screen());
    let was = d.app.icons_on;
    d.click_on("Outline icons");
    assert_eq!(d.app.icons_on, !was);
    assert!(d.shows("▸ Outline icons"), "{}", d.screen());
    d.click_on("Find anything…");
    assert!(matches!(d.app.overlay, Overlay::Palette { .. }));
    d.key(KeyCode::Esc);
    d.key(KeyCode::Esc);
    d.click_on("Quit Grimoire");
    assert!(d.app.quit, "the last row leaves");
}

/// A right-click in the outline offers what can be done with the row under
/// the pointer.
#[test]
fn a_right_click_in_the_outline_offers_what_fits_the_row() {
    let mut d = Desk::open(book("menu-right", true), 120, 40);
    let (x, y) = (d.app.rect_tree.x + 2, d.app.rect_tree.y + 1);
    d.app.on_right_click(x, y);
    d.draw();
    assert_eq!(d.app.sel, d.app.tree_scroll + 1);
    for words in ["New scene…", "Rename…", "Move up", "Delete…"] {
        assert!(d.shows(words), "no {words}:\n{}", d.screen());
    }
    d.key(KeyCode::Esc);
    assert!(d.shows("▸ Outline"), "{}", d.screen());
}

/// What couldn't do anything isn't offered, and what a row makes is called by
/// its name: a character among the characters.
#[test]
fn the_outline_group_fits_what_is_picked() {
    let root = book("menu-fits", true);
    let mut d = Desk::open(root, 120, 40);
    let pick = |d: &mut Desk, area: grimoire_core::project::Area| {
        let app = &mut d.app;
        app.sel = (0..app.visible.len())
            .find(|&i| app.project.nodes[app.visible[i]].area == area)
            .unwrap();
        names(app.submenu(Sub::Outline))
    };
    use grimoire_core::project::Area;
    let rows = pick(&mut d, Area::Manuscript);
    assert!(rows.contains(&"New scene…".into()), "{rows:?}");
    assert!(!rows.contains(&"New folder…".into()), "{rows:?}");
    assert!(!rows.contains(&"Restore from the Trash".into()), "{rows:?}");
    let rows = pick(&mut d, Area::Characters);
    assert!(rows.contains(&"New character…".into()), "{rows:?}");
    assert!(rows.contains(&"New folder…".into()), "{rows:?}");
    // With no scene open there's nothing to read aloud or to search in.
    d.app.open = None;
    let write = names(d.app.submenu(Sub::Write));
    assert!(!write.contains(&"Read aloud".into()), "{write:?}");
    assert!(write.contains(&"Start the timer".into()), "{write:?}");
}

/// A window too narrow for two columns shows them one after the other, and a
/// short one scrolls to every row.
#[test]
fn a_small_window_still_reaches_every_row() {
    let mut d = Desk::open(book("menu-small", true), 60, 24);
    d.key(KeyCode::Esc);
    assert!(d.shows("▸ Write") && !d.shows("Start a sprint…"));
    d.key(KeyCode::Enter);
    assert!(d.shows("GRIMOIRE › WRITE"), "{}", d.screen());
    assert!(d.shows("Start a sprint…") && !d.shows("Revise"));
    d.key(KeyCode::Esc);
    d.key(KeyCode::Esc);
    for (w, h) in [(60, 24), (80, 16), (40, 12), (120, 14)] {
        d.resize(w, h);
        d.key(KeyCode::Esc);
        for row in d.app.menu() {
            d.app.overlay = Overlay::Menu { sel: 0 };
            d.draw();
            if row.action != Action::FindAnything {
                for _ in 0..12 {
                    if d.shows(&format!("▸ {}", row.name)) {
                        break;
                    }
                    d.key(KeyCode::Down);
                }
                assert!(d.shows(&format!("▸ {}", row.name)), "{w}x{h}: {}", row.name);
            }
            assert!(d.shows("Esc close"), "{w}x{h}:\n{}", d.screen());
        }
        d.app.overlay = Overlay::None;
    }
}

/// A key typed in Ctrl-K finds what it does, so the one place where somebody
/// can ask "what was n again?" answers.
#[test]
fn a_key_typed_in_ctrl_k_finds_what_it_does() {
    let mut d = Desk::open(book("ctrlk-keys", true), 120, 40);
    d.key(KeyCode::Tab);
    let mut seen = 0;
    for (sub, row) in Sub::ALL
        .into_iter()
        .flat_map(|sub| d.app.submenu(sub).into_iter().map(move |r| (sub, r)))
    {
        if row.key.is_empty() {
            continue;
        }
        seen += 1;
        let first = first_for(&d.app, &row.key);
        assert_eq!(first, row.name, "{} › {}", sub.name(), row.key);
    }
    assert!(seen > 15, "only {seen} keys looked for");
}

/// The menu and Ctrl-K are one table: what's in the menu is found by the name
/// it has there.
#[test]
fn every_menu_row_is_found_first_by_its_own_name() {
    let mut d = Desk::open(book("ctrlk-names", true), 120, 40);
    d.key(KeyCode::Tab);
    for on in [false, true] {
        switched(&mut d.app, on);
        for sub in Sub::ALL {
            for row in d.app.submenu(sub) {
                let asked = row.name.trim_end_matches('…');
                assert_eq!(first_for(&d.app, asked), row.name);
            }
        }
    }
}

/// The words other programs use, and the ones that come to mind.
#[test]
fn words_people_know_find_the_row() {
    let mut d = Desk::open(book("ctrlk-words", true), 120, 40);
    d.key(KeyCode::Tab);
    for (words, row) in [
        ("dark mode", "Themes…"),
        ("colours", "Themes…"),
        ("word count", "Progress…"),
        ("statistics", "Progress…"),
        ("import", "Bring in a draft…"),
        ("backup", "Save a copy"),
        ("replace", "Find & replace…"),
        ("typewriter", "Keep the line in the middle"),
        ("echo", "Show repeated words"),
        ("pomodoro", "Start the timer"),
        ("music player", "Music"),
        ("pdf", "Export for readers…"),
        ("docx", "Export for readers…"),
        ("epub", "Export for readers…"),
        ("synopsis", "Scene details…"),
        ("deadline", "Goals…"),
        ("shortcuts", "Every key…"),
        ("comments", "Notes to yourself…"),
        ("versions", "Scene history…"),
        ("cards", "Corkboard…"),
        ("full screen", "Focus mode"),
        ("exit", "Quit Grimoire"),
    ] {
        assert_eq!(first_for(&d.app, words), row, "for {words:?}");
    }
}

/// Somebody who comes from an older version types the names they know.
#[test]
fn the_names_rows_used_to_have_still_find_them() {
    let mut d = Desk::open(book("ctrlk-old-names", true), 120, 40);
    d.key(KeyCode::Tab);
    for (was, row) in [
        ("Notes & TKs", "Notes to yourself…"),
        ("Next TK", "Next note to yourself"),
        ("Echo words", "Show repeated words"),
        ("Find in this scene", "Find & replace…"),
        ("Find in the whole book", "Search the whole book…"),
        ("Check names for near-miss spellings", "Check names…"),
        (
            "Open the note for the name under the cursor",
            "Look up the name here",
        ),
        ("Rename book", "Rename this book…"),
        ("Compile to Markdown", "One Markdown file"),
        ("Update the project map", "One-page map of the book"),
        ("Typewriter scrolling", "Keep the line in the middle"),
        ("Tree icons", "Outline icons"),
        ("Pomodoro", "Start the timer"),
        ("Help & about", "Help…"),
        ("near-miss", "Check names…"),
        ("ko-fi", "Donate…"),
    ] {
        assert_eq!(first_for(&d.app, was), row, "{was}");
    }
}

#[test]
fn nothing_in_ctrl_k_is_missing_from_the_menu() {
    use Action as A;
    let mut d = Desk::open(book("ctrlk-menu", true), 120, 40);
    d.key(KeyCode::Tab); // writing, so what helps with that is offered
    let mut menu: Vec<A> = d.app.menu().into_iter().map(|row| row.action).collect();
    menu.extend(every_row(&d.app).into_iter().map(|(_, row)| row.action));
    let missing: Vec<String> = entries(&d.app)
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
            )
        })
        .filter(|e| !menu.contains(&e.action))
        .map(|e| e.label)
        .collect();
    assert!(missing.is_empty(), "only in Ctrl-K: {missing:#?}");
}

/// The rule: what the app can do, the help says. Every row of the menu is
/// named under its group's heading in the help's "The menu, row by row". A new
/// row without its line there fails here.
#[test]
fn every_menu_row_is_in_the_menu_help() {
    let topic = &crate::help::TOPICS[crate::help::index("menu")];
    let body = topic.body.replace(['`', '*'], "");
    // What a heading holds, to the next heading.
    let under = |heading: &str| {
        let at = body
            .find(&format!("\n## {heading}\n"))
            .unwrap_or_else(|| panic!("no heading {heading:?}"));
        let rest = &body[at + 4..];
        rest[..rest.find("\n## ").unwrap_or(rest.len())].to_lowercase()
    };
    let mut d = Desk::open(book("menu-help", true), 120, 40);
    d.key(KeyCode::Tab);
    let mut missing = Vec::new();
    for on in [false, true] {
        switched(&mut d.app, on);
        for (sub, row) in every_row(&d.app) {
            let name = row.name.trim_end_matches('…').to_lowercase();
            if !under(sub.name()).contains(&name) {
                missing.push(format!("{} › {}", sub.name(), row.name));
            }
        }
    }
    for name in ["Find anything", "Settle conflicts", "Quit Grimoire"] {
        if !body.contains(name) {
            missing.push(name.to_string());
        }
    }
    missing.dedup();
    assert!(
        missing.is_empty(),
        "assets/help/27-the-menu.md never names these menu rows: {missing:#?}"
    );
}
