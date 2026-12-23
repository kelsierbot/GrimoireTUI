//! Export for readers and the boxes behind it: what's ticked, what's written,
//! and what novel.toml says afterwards.

use super::*;

/// A seen book with words in its first scene, the export box open.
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

/// The rows under the formats and the acts, each by its number.
struct Rows {
    how_much: usize,
    look: usize,
    paperback: usize,
    ebook: usize,
    author: usize,
    button: usize,
}

fn export_rows(d: &Desk) -> Rows {
    let Overlay::Export { parts, .. } = &d.app.overlay else {
        panic!("the export box isn't up");
    };
    // Word, PDF, paperback, ebook, Markdown; then each act.
    let how_much = 5 + parts.len();
    Rows {
        how_much,
        look: how_much + 1,
        paperback: how_much + 2,
        ebook: how_much + 3,
        author: how_much + 4,
        button: how_much + 5,
    }
}

fn go_to(d: &mut Desk, row: usize) {
    for _ in 0..20 {
        if picked(d) == Some(row) {
            return;
        }
        d.key(KeyCode::Down);
    }
    panic!("row {row} not reached");
}

/// The row the export box is on; `None` when it isn't up.
fn picked(d: &Desk) -> Option<usize> {
    match d.app.overlay {
        Overlay::Export { sel, .. } => Some(sel),
        _ => None,
    }
}

fn toml(d: &Desk) -> String {
    fs::read_to_string(d.root.join("novel.toml")).unwrap()
}

/// Rub out what's in the row that's picked, and paste `words` there.
fn fill(d: &mut Desk, words: &str) {
    d.keys(&[KeyCode::Backspace; 80]);
    d.app.paste_in_box(words);
    d.draw();
}

/// A path of this test's own, outside any book.
fn elsewhere(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("grimoire-elsewhere-{tag}-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    dir
}

const JPEG: &[u8] = b"\xFF\xD8\xFF\xE0 not much of a picture";

#[test]
fn export_says_what_tks_are_left_before_it_writes_anything() {
    let mut d = export_desk("tk-warn", "She took the TK from her coat.");
    d.typed("x");
    assert!(d.shows("1 TK is still in the text"), "warned first");
    assert!(d.shows("took the TK from her coat"));
    assert!(!d.root.join("exports").exists(), "nothing written yet");
    d.typed("x");
    assert!(
        d.shows("_Manuscript.docx") && d.shows("Done. You'll find them"),
        "the second x exports anyway"
    );
    assert!(d.shows("1 TK is left in the text"));
    assert!(d.root.join("exports").exists());
}

/// The last export has an editor's comments in it. It stays, and the box
/// says where.
#[test]
fn an_export_somebody_wrote_in_is_kept_and_the_box_says_so() {
    let mut d = export_desk("wrote-in", "She took the lamp.");
    d.typed("x");
    assert!(d.shows("Done.") && !d.shows("it's kept"));
    let words = || -> Vec<PathBuf> {
        let mut all: Vec<_> = fs::read_dir(d.root.join("exports"))
            .unwrap()
            .map(|e| e.unwrap().path())
            .filter(|f| f.extension().is_some_and(|x| x == "docx"))
            .collect();
        all.sort();
        all
    };
    let docx = words().remove(0);
    fs::write(&docx, "Cut the lamp.").unwrap();
    let before = words().len();
    d.key(KeyCode::Esc);
    d.app.open_export();
    d.resize(80, 24);
    d.typed("x");
    assert!(d.shows("it's kept"), "{}", d.screen());
    assert!(d.shows("(changed "), "{}", d.screen());
    let all: Vec<_> = fs::read_dir(d.root.join("exports"))
        .unwrap()
        .map(|e| fs::read(e.unwrap().path()).unwrap())
        .collect();
    assert_eq!(all.iter().filter(|b| *b == b"Cut the lamp.").count(), 1);
    assert_eq!(before, 1);
}

#[test]
fn t_goes_from_the_word_about_tks_to_where_they_are() {
    let mut d = export_desk("tk-show", "She took the TK from her coat.");
    d.typed("t");
    assert!(picked(&d).is_some(), "nothing said about TKs yet");
    d.typed("x");
    assert!(d.shows("t show them"));
    d.typed("t");
    assert!(matches!(d.app.overlay, Overlay::Marks { .. }));
    assert!(d.shows("took the TK from her coat"));
}

/// Whatever is changed after the word about TKs has it said again: other
/// chapters can have other gaps.
#[test]
fn a_change_after_the_word_about_tks_asks_again() {
    let mut d = export_desk("tk-again", "She took the TK from her coat.");
    d.typed("x");
    assert!(d.shows("still in the text"));
    let rows = export_rows(&d);
    go_to(&mut d, rows.how_much);
    assert!(d.shows("still in the text"), "only looking around");
    d.key(KeyCode::Right);
    assert!(!d.shows("still in the text"));
    d.typed("x");
    assert!(d.shows("still in the text"));
    assert!(!d.root.join("exports").exists(), "nothing written yet");
}

#[test]
fn how_much_takes_a_number_and_names_the_sample() {
    let mut d = export_desk("sample", "Words.");
    let rows = export_rows(&d);
    go_to(&mut d, rows.how_much);
    assert!(d.shows("◂ the whole book ▸"));
    d.typed("2");
    assert!(
        d.shows("◂ the first 2 chapters ▸"),
        "typing a number asks for chapters"
    );
    d.key(KeyCode::Right);
    assert!(d.shows("◂ chapters 1-3 ▸"));
    d.key(KeyCode::Right);
    assert!(d.shows("◂ the first 10,000 words ▸"));
    d.typed("x");
    assert!(
        d.shows("_First-10000-Words.docx"),
        "the sample's own file name"
    );
}

/// Enter says "that's how much", and goes on to the button: a number that's
/// half typed is never exported by it.
#[test]
fn enter_after_a_number_goes_to_the_button_and_the_button_exports() {
    let mut d = export_desk("sample-enter", "Words.");
    let rows = export_rows(&d);
    go_to(&mut d, rows.how_much);
    d.typed("2");
    d.key(KeyCode::Enter);
    assert_eq!(picked(&d), Some(rows.button));
    assert!(!d.root.join("exports").exists());
    assert!(d.shows("Export: Word document, ebook"), "it names them");
    d.key(KeyCode::Enter);
    assert!(d.shows("_Chapters-1-2.docx"), "{}", d.screen());
}

#[test]
fn nothing_ticked_says_so_and_writes_nothing() {
    let mut d = export_desk("nothing-ticked", "Words.");
    d.typed(" ");
    for _ in 0..3 {
        d.key(KeyCode::Down);
    }
    d.typed(" ");
    assert!(d.shows("Tick something to make first"));
    d.typed("x");
    assert!(d.app.msg.contains("nothing is ticked"), "{}", d.app.msg);
    assert!(!d.root.join("exports").exists());
}

#[test]
fn the_export_box_offers_a_paperback_and_its_page_size() {
    let mut d = Desk::open(book("paperback-row", true), 120, 35);
    d.app.open_export();
    d.draw();
    assert!(d.shows("[ ] Paperback"), "offered, off by default");
    assert!(d.shows("◂ 6 × 9 in ▸"), "the usual one of novel.toml");
    d.key(KeyCode::Down);
    d.key(KeyCode::Down);
    assert!(d.shows("←→ page size"));
    d.key(KeyCode::Right);
    assert!(d.shows("◂ 5 × 8 in ▸"), "→ changes the size");
    assert!(d.shows("[x] Paperback"), "and ticks it");
    d.key(KeyCode::Left);
    d.key(KeyCode::Left);
    assert!(d.shows("◂ 5.5 × 8.5 in ▸"), "← goes back round");
}

#[test]
fn the_export_box_fits_a_short_terminal_and_scrolls_to_the_cursor() {
    // Three acts, a TK to warn about, 80×24: more rows than fit.
    let mut d = export_desk(
        "export-short",
        "She took the TK from her coat.\n\nThe TK was cold.\n\nHe said TK and left.",
    );
    d.term = Terminal::new(TestBackend::new(80, 24)).unwrap();
    d.draw();
    assert!(d.shows("Word document"), "the top shows at first");
    assert!(d.shows("x export"), "the keys are always there");
    d.typed("x"); // the word about TKs takes rows too
    assert!(d.shows("still in the text"));
    let button = export_rows(&d).button;
    go_to(&mut d, button);
    assert!(d.shows("Export: Word document, ebook"), "in view");
    assert!(d.shows("x export anyway"), "and the keys");
    // Every row can be reached and seen, one at a time, going back up.
    for row in (0..button).rev() {
        d.key(KeyCode::Up);
        assert_eq!(picked(&d), Some(row));
        assert!(
            d.rows().iter().any(|r| r.contains("▸ ")),
            "row {row}: the cursor is on screen"
        );
    }
}

#[test]
fn the_export_box_works_with_the_mouse() {
    let mut d = export_desk("export-mouse", "Words.");
    let rows = export_rows(&d);
    d.click_on("Markdown");
    assert!(d.shows("[x] Markdown"));
    d.click_on("Ebook (EPUB)");
    assert!(d.shows("[ ] Ebook (EPUB)"));
    // The arrows of the page size, and of how much.
    let right_arrow = |d: &Desk, words: &str| {
        let (x, y) = d.place(words).expect(words);
        (x + crate::text::width(words) as u16 - 1, y)
    };
    let (x, y) = right_arrow(&d, "◂ 6 × 9 in ▸");
    d.click(x, y);
    assert!(d.shows("◂ 5 × 8 in ▸") && d.shows("[x] Paperback"));
    let (x, y) = right_arrow(&d, "◂ the whole book ▸");
    d.click(x, y);
    assert!(d.shows("◂ the first 3 chapters ▸"), "{}", d.screen());
    // Its name only picks the row: there's a number to type.
    d.click_on("[x] Word document");
    d.click_on("How much");
    assert_eq!(picked(&d), Some(rows.how_much));
    assert!(!d.root.join("exports").exists());
    d.typed("1");
    assert!(d.shows("◂ the first 1 chapter ▸"));
    // The button, and then a file that was made.
    d.click_on("Export: paperback, Markdown");
    assert!(d.shows("Done. You'll find them"), "{}", d.screen());
    d.click_on("_Paperback_");
    let opened = d.app.last_opened.clone().unwrap_or_default();
    assert!(opened.ends_with("exports"), "{opened}");
    assert!(d.shows("Done."), "the list stays up to read");
    d.key(KeyCode::Esc);
    assert_eq!(d.app.overlay, Overlay::None);
}

// ---- the boxes behind it ---------------------------------------------------

#[test]
fn the_look_box_saves_to_novel_toml_and_goes_back_to_export() {
    let mut d = export_desk("look", "Words.");
    let rows = export_rows(&d);
    go_to(&mut d, rows.look);
    d.key(KeyCode::Enter);
    assert!(d.shows("MANUSCRIPT LOOK"));
    d.key(KeyCode::Right); // Format: Modern → Classic
    d.key(KeyCode::Down);
    d.key(KeyCode::Right); // Paper: Letter → A4
    d.key(KeyCode::Esc);
    assert_eq!(picked(&d), Some(rows.look), "back where it was");
    let toml = toml(&d);
    assert!(
        toml.contains("format = \"classic\"") && toml.contains("paper = \"a4\""),
        "{toml}"
    );
    assert!(toml.contains("part_label"), "the rest of novel.toml stays");
    assert!(d.shows("Courier · A4 · double-spaced"));
}

#[test]
fn author_details_are_typed_in_and_kept() {
    let mut d = export_desk("author", "Words.");
    let rows = export_rows(&d);
    go_to(&mut d, rows.author);
    d.key(KeyCode::Enter);
    assert!(d.shows("AUTHOR DETAILS"));
    d.key(KeyCode::Down); // legal name
    d.typed("Jane Q Smith");
    for _ in 0..5 {
        d.key(KeyCode::Down); // to email
    }
    d.typed("jane@example.com");
    d.key(KeyCode::Esc);
    assert_eq!(picked(&d), Some(rows.author));
    assert!(d.shows("Jane Q Smith · jane@example.com"));
    let toml = toml(&d);
    assert!(toml.contains("legal_name = \"Jane Q Smith\""), "{toml}");
    assert!(toml.contains("email = \"jane@example.com\""));
    // A fresh desk reads them back.
    let p = Project::load(&d.root).unwrap();
    assert_eq!(p.meta.contact.legal_name, "Jane Q Smith");
}

/// A long address and a third line about the agent have rows of their own:
/// they used to go when the box was saved.
#[test]
fn every_line_of_an_address_and_an_agent_is_kept() {
    let root = book("long-address", true);
    let file = root.join("novel.toml");
    let mut text = fs::read_to_string(&file).unwrap();
    text.push_str(
        "\n[contact]\nlegal_name = \"Jane Q Smith\"\n\
         address = [\"Flat 4\", \"The Old Mill\", \"12 Weir Lane\", \"Little Haven\", \"Wales\"]\n\
         agent = [\"Sam Vane\", \"Vane & Co\", \"sam@example.com\"]\n",
    );
    fs::write(&file, text).unwrap();
    let mut d = Desk::open(root, 120, 40);
    d.app.open_author(None);
    d.draw();
    assert!(d.shows("Little Haven") && d.shows("sam@example.com"));
    // Byline, legal name, five lines and an empty one, and then the phone.
    d.keys(&[KeyCode::Down; 8]);
    d.typed("01234 567890");
    d.key(KeyCode::Esc);
    let c = Project::load(&d.root).unwrap().meta.contact;
    assert_eq!(c.address.len(), 5, "{:?}", c.address);
    assert_eq!(c.address[4], "Wales");
    assert_eq!(c.agent, ["Sam Vane", "Vane & Co", "sam@example.com"]);
    assert_eq!(c.phone, "01234 567890");
}

#[test]
fn the_paperback_look_is_saved_and_its_size_shows_in_the_export_box() {
    let mut d = export_desk("paper-look", "Words.");
    let rows = export_rows(&d);
    go_to(&mut d, rows.paperback);
    d.key(KeyCode::Enter);
    assert!(d.shows("PAPERBACK LOOK"));
    d.key(KeyCode::Right); // 6 × 9 → 5 × 8
    d.key(KeyCode::Down);
    fill(&mut d, "Georgia");
    d.key(KeyCode::Down);
    d.key(KeyCode::Right); // 11 → 11.5
    d.key(KeyCode::Down);
    fill(&mut d, "~");
    d.key(KeyCode::Down);
    d.key(KeyCode::Right); // small capitals → a drop cap
    d.key(KeyCode::Esc);
    assert_eq!(picked(&d), Some(rows.paperback));
    assert!(d.shows("◂ 5 × 8 in ▸"), "{}", d.screen());
    assert!(d.shows("Georgia · 11.5 pt · ~"));
    let look = Project::load(&d.root).unwrap().meta.paperback;
    assert_eq!(
        (look.trim.as_str(), look.font.as_str(), look.size),
        ("5x8", "Georgia", 11.5)
    );
    assert_eq!((look.ornament.as_str(), look.drop_cap), ("~", true));
}

/// The size picked in the export box is the one the look box starts with.
#[test]
fn the_page_size_goes_along_to_the_paperback_look() {
    let mut d = export_desk("paper-size", "Words.");
    d.keys(&[KeyCode::Down, KeyCode::Down, KeyCode::Left]);
    assert!(d.shows("◂ 5.5 × 8.5 in ▸"));
    let rows = export_rows(&d);
    go_to(&mut d, rows.paperback);
    d.key(KeyCode::Enter);
    d.key(KeyCode::Esc);
    assert!(d.shows("◂ 5.5 × 8.5 in ▸"));
    assert!(toml(&d).contains("trim = \"5.5x8.5\""), "{}", toml(&d));
}

#[test]
fn ebook_details_are_saved_and_a_cover_from_elsewhere_comes_along() {
    let away = elsewhere("cover");
    fs::write(away.join("Sea at night.jpg"), JPEG).unwrap();
    let mut d = export_desk("ebook-details", "Words.");
    let rows = export_rows(&d);
    go_to(&mut d, rows.ebook);
    d.key(KeyCode::Enter);
    assert!(d.shows("EBOOK DETAILS"));
    fill(&mut d, "A keeper,\r\na storm.\n");
    d.key(KeyCode::Enter);
    assert!(d.shows("None yet. Type where a JPEG or a PNG is"));
    fill(&mut d, &away.join("Sea at night.jpg").to_string_lossy());
    assert!(
        d.shows("A copy goes in the book's folder"),
        "{}",
        d.screen()
    );
    d.key(KeyCode::Enter);
    fill(&mut d, "Fantasy, Sea stories,");
    d.key(KeyCode::Enter);
    fill(&mut d, "The Lights");
    d.key(KeyCode::Enter);
    fill(&mut d, "x1.5.5");
    d.keys(&[KeyCode::Down, KeyCode::Down]);
    fill(&mut d, "9780306406158");
    assert!(!d.shows("Thirteen digits"), "a slip in the ISBN is said");
    d.key(KeyCode::Down);
    fill(&mut d, "March 1, 2027");
    assert!(d.shows("That's March 1, 2027."));
    d.key(KeyCode::Esc);
    assert_eq!(picked(&d), Some(rows.ebook));
    let e = Project::load(&d.root).unwrap().meta.ebook;
    assert_eq!(e.description, "A keeper, a storm.");
    assert_eq!(e.cover, "cover.jpg");
    assert_eq!(fs::read(d.root.join("cover.jpg")).unwrap(), JPEG);
    assert_eq!(e.subjects, ["Fantasy", "Sea stories"]);
    assert_eq!(
        (e.series.as_str(), e.series_number),
        ("The Lights", Some(1.55))
    );
    assert_eq!(e.published, "2027-03-01");
    assert!(d.shows("so far: cover, description, subjects, series"));
    fs::remove_dir_all(&away).unwrap();
}

/// A cover that isn't there is said, and what was typed isn't lost.
#[test]
fn a_cover_that_isnt_there_is_said() {
    let mut d = export_desk("no-cover", "Words.");
    d.app.open_ebook(None);
    d.key(KeyCode::Down);
    fill(&mut d, "~/Pictures/nowhere-at-all.png");
    assert!(d.shows("There's no picture there."));
    d.key(KeyCode::Esc);
    assert_eq!(d.app.overlay, Overlay::None);
    assert!(d.app.msg.contains("there's no picture"), "{}", d.app.msg);
}

/// What was written into novel.toml by hand stays the way it is when another
/// row changes: paragraphs, and a comma inside a subject.
#[test]
fn the_ebook_rows_that_arent_touched_stay_as_they_are() {
    let root = book("paragraphs", true);
    let file = root.join("novel.toml");
    let was = fs::read_to_string(&file).unwrap();
    let words = "\n[ebook]\nsubjects = [\"Fiction, general\", \"Sea\"]\n\
                 description = \"\"\"\nOne.\n\nTwo.\n\"\"\"  # the blurb\n";
    fs::write(&file, format!("{was}{words}")).unwrap();
    let mut d = Desk::open(root, 120, 40);
    d.app.open_ebook(None);
    d.draw();
    assert!(d.shows("One.¶¶Two.¶"), "{}", d.screen());
    d.keys(&[KeyCode::Down; 5]);
    fill(&mut d, "Lantern & Tide");
    d.key(KeyCode::Esc);
    let now = toml(&d);
    assert!(now.contains(words), "{now}");
    assert!(now.contains("publisher = \"Lantern & Tide\""), "{now}");
}

/// Looking in a box is not changing it.
#[test]
fn a_look_into_every_box_leaves_novel_toml_alone() {
    let mut d = export_desk("only-looking", "Words.");
    let was = toml(&d);
    let rows = export_rows(&d);
    for row in [rows.look, rows.paperback, rows.ebook, rows.author] {
        go_to(&mut d, row);
        d.key(KeyCode::Enter);
        assert_eq!(picked(&d), None, "row {row} opens a box");
        d.keys(&[KeyCode::Down, KeyCode::Up, KeyCode::Esc]);
        assert_eq!(picked(&d), Some(row));
    }
    assert_eq!(toml(&d), was);
}

/// novel.toml has a mistake in it, so nothing can be saved there. The box
/// stays, with everything in it; and nobody is shut in.
#[test]
fn a_box_that_cant_save_says_so_and_a_second_esc_leaves_it() {
    let mut d = export_desk("cant-save", "Words.");
    let broken = "title = \"The Lamplighters\nauthor = \"\"\n";
    fs::write(d.root.join("novel.toml"), broken).unwrap();
    d.app.open_author(None);
    d.draw();
    d.typed("Jane");
    d.key(KeyCode::Esc);
    assert!(d.shows("AUTHOR DETAILS") && d.shows("Jane"));
    assert!(d.app.msg.contains("Esc again closes"), "{}", d.app.msg);
    // Something else is typed: that's one more try.
    d.typed("t");
    d.key(KeyCode::Esc);
    assert!(d.shows("Janet"));
    d.key(KeyCode::Esc);
    assert_eq!(d.app.overlay, Overlay::None);
    assert_eq!(toml(&d), broken, "left the way it was");
}

/// A box has one line for each thing: lines that are pasted become one, and
/// the words on both sides of a break stay apart.
#[test]
fn pasted_lines_stay_apart_in_a_box() {
    let mut d = export_desk("paste-lines", "Words.");
    d.app.open_author(None);
    d.app.paste_in_box("Jane\tQ\r\nSmith\n\n");
    d.draw();
    assert!(d.shows("Jane Q Smith"), "{}", d.screen());
    d.key(KeyCode::Esc);
    assert!(
        toml(&d).contains("author = \"Jane Q Smith\""),
        "{}",
        toml(&d)
    );
}

#[test]
fn the_look_and_the_details_open_with_the_mouse() {
    let mut d = export_desk("boxes-mouse", "Words.");
    d.click_on("Ebook details");
    assert!(d.shows("EBOOK DETAILS"));
    d.click_on("Language");
    assert!(d.shows("An e-reader picks its dictionary by it"));
    d.key(KeyCode::Esc);
    d.click_on("Paperback look");
    d.click_on("Chapters open with");
    assert!(d.shows("one big first letter"));
    d.click_on("a drop cap");
    d.key(KeyCode::Esc);
    assert!(toml(&d).contains("drop_cap = true"), "{}", toml(&d));
}

#[test]
fn f1_in_each_box_opens_its_own_page() {
    let mut d = export_desk("boxes-help", "Words.");
    let rows = export_rows(&d);
    for (row, topic) in [
        (rows.look, "compile"),
        (rows.paperback, "paperback"),
        (rows.ebook, "paperback"),
        (rows.author, "compile"),
    ] {
        go_to(&mut d, row);
        d.key(KeyCode::Enter);
        d.key(KeyCode::F(1));
        assert_eq!(help_topic(&d), Some(topic), "row {row}");
        d.keys(&[KeyCode::F(1), KeyCode::Esc]);
        assert_eq!(picked(&d), Some(row));
    }
}

/// Ten rows, the sentence over them and what's said about each, in the
/// smallest window: only the air between them goes.
#[test]
fn the_ebook_box_fits_a_short_terminal() {
    let mut d = export_desk("ebook-short", "Words.");
    d.term = Terminal::new(TestBackend::new(80, 24)).unwrap();
    d.app.open_ebook(None);
    d.draw();
    for words in [
        "What a shop shows about the ebook",
        "Description",
        "Language",
        "Paste it here from anywhere",
        "Esc save and close",
    ] {
        assert!(d.shows(words), "{words}\n{}", d.screen());
    }
    d.key(KeyCode::Down);
    assert!(d.shows("None yet. Type where a JPEG or a PNG is"));
    d.key(KeyCode::Esc);
    d.app.open_author(None);
    d.draw();
    assert!(d.shows("Who wrote the book and how to reach you"));
    assert!(d.shows("agency"), "{}", d.screen());
}
