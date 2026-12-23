//! A row of the outline, dragged with the mouse, lands where it's dropped.

use super::*;
use grimoire_core::project::Kind;

/// A book of these scenes ("01-One/01-A.md") and these empty folders
/// ("03-Three/"), with every chapter closed.
fn chapters(tag: &str, files: &[&str]) -> Desk {
    let root = book(tag, true);
    let ms = root.join("manuscript");
    fs::remove_dir_all(&ms).unwrap();
    for file in files {
        let path = ms.join(file);
        if file.ends_with('/') {
            fs::create_dir_all(path).unwrap();
            continue;
        }
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, format!("The words of {file}.\n")).unwrap();
    }
    let settings = root.join("novel.toml");
    let said = fs::read_to_string(&settings).unwrap();
    fs::write(&settings, said.replace("\"Act\"", "\"Part\"")).unwrap();
    let mut d = Desk::open(root, 120, 90);
    d.app.focus = Focus::Tree;
    for i in 0..d.app.project.nodes.len() {
        let n = &mut d.app.project.nodes[i];
        n.expanded = n.kind == Kind::Category && n.in_manuscript;
    }
    d.app.refresh_visible();
    d.draw();
    d
}

impl Desk {
    fn row_of(&self, title: &str) -> usize {
        let nodes = &self.app.project.nodes;
        self.app
            .visible
            .iter()
            .position(|&v| nodes[v].title == title)
            .unwrap_or_else(|| panic!("{title:?} has no row:\n{}", self.screen()))
    }

    /// Press on one row, go to the other with the button down, and let go.
    fn drag_row(&mut self, from: &str, to: &str) {
        let r = self.app.rect_tree;
        let row = |d: &Desk, title: &str| r.y + (d.row_of(title) - d.app.tree_scroll) as u16;
        self.app.on_click(r.x + 4, row(self, from));
        self.draw();
        self.app.on_drag(r.x + 4, row(self, to));
        self.draw();
        self.app.drop_tree_drag();
        self.draw();
    }

    fn open_folder(&mut self, title: &str) {
        let row = self.row_of(title);
        let i = self.app.visible[row];
        self.app.project.nodes[i].expanded = true;
        self.app.refresh_visible();
        self.draw();
    }

    /// The manuscript as the outline has it: "One: A B", chapter by chapter.
    fn manuscript(&self) -> Vec<String> {
        let nodes = &self.app.project.nodes;
        let mut out: Vec<String> = Vec::new();
        for n in nodes.iter().filter(|n| n.in_manuscript) {
            match n.kind {
                Kind::Category => {}
                Kind::Container => out.push(format!("{}:", n.title)),
                Kind::Scene => {
                    let line = out.last_mut().unwrap();
                    line.push(' ');
                    line.push_str(&n.title);
                }
            }
        }
        out
    }
}

#[test]
fn a_scene_dropped_past_closed_chapters_lands_where_it_was_dropped() {
    let files = [
        "01-One/01-A.md",
        "01-One/02-B.md",
        "02-Two/01-C.md",
        "02-Two/02-D.md",
        "02-Two/03-E.md",
        "03-Three/01-F.md",
        "03-Three/02-G.md",
        "03-Three/03-H.md",
        "04-Four/01-I.md",
    ];
    let mut d = chapters("drag-closed", &files);
    d.open_folder("One");
    d.drag_row("A", "Four");
    assert_eq!(
        d.manuscript(),
        ["One: B", "Two: C D E", "Three: F G H", "Four: A I"],
        "{}",
        d.status()
    );
}

#[test]
fn a_long_drag_goes_all_the_way_and_is_one_thing_to_undo() {
    let files: Vec<String> = (1..=50).map(|n| format!("01-One/{n:02}-S{n}.md")).collect();
    let files: Vec<&str> = files.iter().map(String::as_str).collect();
    let mut d = chapters("drag-long", &files);
    d.open_folder("One");
    let before = d.manuscript();
    d.drag_row("S1", "S48");
    let mut want: Vec<String> = (2..=50).map(|n| format!("S{n}")).collect();
    want.insert(47, "S1".into());
    assert_eq!(d.manuscript(), [format!("One: {}", want.join(" "))]);
    d.ctrl('z');
    assert_eq!(d.manuscript(), before);
}

const TWO_PARTS: [&str; 6] = [
    "01-Part-One/01-One/01-A.md",
    "01-Part-One/01-One/02-B.md",
    "01-Part-One/02-Two/01-C.md",
    "02-Part-Two/01-Three/01-D.md",
    "02-Part-Two/02-Chapter-Four/",
    "03-Part-Three/",
];

impl Desk {
    /// Every folder of the manuscript open.
    fn open_all(&mut self) {
        for n in &mut self.app.project.nodes {
            n.expanded |= n.in_manuscript;
        }
        self.app.refresh_visible();
        self.draw();
    }
}

#[test]
fn a_drop_says_where_it_went() {
    let mut d = chapters("drag-says", &TWO_PARTS);
    d.open_all();
    // From lower down in the book, into a chapter with nothing in it yet.
    d.drag_row("A", "Chapter Four");
    assert_eq!(d.app.msg, "moved scene A to Chapter Four");
    assert_eq!(d.app.project.nodes[d.app.visible[d.app.sel]].title, "A");
    // Ctrl-Z takes back the move, not something on the page.
    d.ctrl('z');
    assert!(d.app.msg.contains("undid: move A"), "{}", d.status());
    d.drag_row("B", "A");
    assert_eq!(d.app.msg, "moved scene B up");
    d.drag_row("Two", "Three");
    assert_eq!(d.app.msg, "moved chapter Two to Part Two");
    d.drag_row("Three", "Part Three");
    assert_eq!(d.app.msg, "moved chapter Three to Part Three");
    d.drag_row("Part Three", "Part One");
    assert_eq!(d.app.msg, "moved part Part Three up");
    let now = [
        "Part Three:",
        "Three: D",
        "Part One:",
        "One: B A",
        "Part Two:",
        "Two: C",
        "Chapter Four:",
    ];
    assert_eq!(d.manuscript(), now);
}

#[test]
fn a_drop_where_it_cant_go_says_why() {
    let mut d = chapters("drag-cant", &TWO_PARTS);
    d.open_all();
    let before = d.manuscript();
    for (from, to, why) in [
        ("A", "Part Three", "there's no chapter in Part Three yet"),
        ("A", "Characters", "A stays in Manuscript"),
        ("Part One", "Characters", "Part One stays in Manuscript"),
    ] {
        d.drag_row(from, to);
        assert_eq!(d.app.msg, why, "{from} on {to}");
        assert_eq!(d.manuscript(), before, "{from} on {to}");
    }
}

#[test]
fn a_drop_on_the_trash_asks_first() {
    let mut d = chapters("drag-trash", &TWO_PARTS);
    d.open_all();
    d.app.focus = Focus::Tree;
    d.app.sel = d.row_of("B");
    d.key(KeyCode::Char('d'));
    d.key(KeyCode::Char('y'));
    assert_eq!(d.manuscript()[1], "One: A");
    d.drag_row("C", "Trash");
    assert!(d.shows("y delete"), "{}", d.screen());
    d.key(KeyCode::Char('n'));
    assert_eq!(d.manuscript()[2], "Two: C");
    d.drag_row("C", "Trash");
    d.key(KeyCode::Char('y'));
    assert_eq!(d.manuscript()[2], "Two:");
}

#[test]
fn a_section_goes_where_its_dropped() {
    let mut d = chapters("drag-section", &TWO_PARTS);
    let sections = |d: &Desk| -> Vec<String> {
        let nodes = &d.app.project.nodes;
        let roots = d.app.project.roots.iter();
        roots.map(|&r| nodes[r].title.clone()).collect()
    };
    let before = sections(&d);
    assert_eq!(before.last().unwrap(), "Trash");
    d.drag_row("Research", "Manuscript");
    let mut want = before.clone();
    want.retain(|s| s != "Research");
    want.insert(1, "Research".into());
    assert_eq!(sections(&d), want);
    assert_eq!(d.app.msg, "moved section Research up");
    d.ctrl('z');
    assert_eq!(sections(&d), before);
    // On something in a section is on that section.
    d.open_all();
    d.drag_row("Characters", "Part Two");
    assert_eq!(sections(&d)[1..3], ["Characters", "Manuscript"]);
    // The trash stays at the bottom, with everything else above it.
    d.drag_row("Characters", "Trash");
    let now = sections(&d);
    assert_eq!(now[now.len() - 2..], ["Characters", "Trash"]);
    d.drag_row("Trash", "Characters");
    assert_eq!(d.app.msg, "the trash stays at the bottom");
    assert_eq!(sections(&d), now);
}

#[test]
fn a_drag_goes_on_with_the_same_row_when_the_book_changes_under_it() {
    let mut d = chapters("drag-reload", &TWO_PARTS);
    d.open_all();
    let r = d.app.rect_tree;
    let row = |d: &Desk, title: &str| r.y + d.row_of(title) as u16;
    let y = row(&d, "C");
    d.app.on_click(r.x + 4, y);
    let y = row(&d, "D");
    d.app.on_drag(r.x + 4, y);
    // Another computer sends a scene, and every row below it is one further.
    let one = d.root.join("manuscript/01-Part-One/01-One");
    fs::write(one.join("03-New.md"), "New.\n").unwrap();
    d.app.reload_tree().unwrap();
    d.draw();
    let y = row(&d, "D");
    d.app.on_drag(r.x + 4, y);
    d.app.drop_tree_drag();
    assert_eq!(
        d.manuscript(),
        [
            "Part One:",
            "One: A B New",
            "Two:",
            "Part Two:",
            "Three: D C",
            "Chapter Four:",
            "Part Three:"
        ]
    );
    // What was held isn't in the book any more: nothing else moves for it.
    let before = d.manuscript();
    let y = row(&d, "New");
    d.app.on_click(r.x + 4, y);
    let y = row(&d, "D");
    d.app.on_drag(r.x + 4, y);
    fs::remove_file(one.join("03-New.md")).unwrap();
    d.app.reload_tree().unwrap();
    d.app.on_drag(r.x + 4, y);
    d.app.drop_tree_drag();
    let after: Vec<String> = before.iter().map(|l| l.replace(" New", "")).collect();
    assert_eq!(d.manuscript(), after);
}

#[test]
fn an_undo_that_stops_half_way_leaves_the_book_as_it_was() {
    // Out of its part to a place before it: the part gets another number
    // first, so the move is two groups of names.
    let mut d = chapters("drag-half", &TWO_PARTS);
    d.open_all();
    d.drag_row("Two", "Manuscript");
    let ms = d.root.join("manuscript");
    assert!(ms.join("01-Two/01-C.md").exists(), "{}", d.status());
    assert!(ms.join("02-Part-One").exists());
    let moved = d.manuscript();
    // Something else has the place that the second group needs.
    fs::create_dir_all(ms.join("01-Part-One/01-One")).unwrap();
    d.ctrl('z');
    assert!(
        d.app.msg.starts_with("couldn't undo move Two"),
        "{}",
        d.status()
    );
    fs::remove_dir(ms.join("01-Part-One/01-One")).unwrap();
    fs::remove_dir(ms.join("01-Part-One")).unwrap();
    d.app.reload_tree().unwrap();
    assert_eq!(d.manuscript(), moved);
}

/// Where a row is on the screen now.
fn on_row(d: &Desk, title: &str) -> (u16, u16) {
    let r = d.app.rect_tree;
    (r.x + 4, r.y + (d.row_of(title) - d.app.tree_scroll) as u16)
}

#[test]
fn a_chapter_opens_when_the_button_goes_up_not_while_its_dragged() {
    let mut d = chapters("drag-fold", &TWO_PARTS);
    d.open_all();
    let open = |d: &Desk, title: &str| {
        let i = d.app.visible[d.row_of(title)];
        d.app.project.nodes[i].expanded
    };
    let rows = d.app.visible.len();
    let (x, y) = on_row(&d, "One");
    d.app.on_click(x, y);
    d.draw();
    assert_eq!(d.app.visible.len(), rows, "no row moves under the hand");
    // A drag that comes back to its own row was no click.
    let (_, away) = on_row(&d, "Two");
    d.app.on_drag(x, away);
    d.app.on_drag(x, y);
    d.app.drop_tree_drag();
    assert!(open(&d, "One"), "{}", d.screen());
    // A click is: press, and let go.
    d.click(x, y);
    assert!(!open(&d, "One") && d.app.visible.len() < rows);
    d.click(x, y);
    assert!(open(&d, "One") && d.app.visible.len() == rows);
}

#[test]
fn a_row_held_at_the_edge_takes_the_outline_along() {
    let files: Vec<String> = (1..=60).map(|n| format!("01-One/{n:02}-S{n}.md")).collect();
    let files: Vec<&str> = files.iter().map(String::as_str).collect();
    let mut d = chapters("drag-edge", &files);
    d.open_all();
    d.resize(120, 30);
    let r = d.app.rect_tree;
    assert!(d.app.visible.len() > r.height as usize + 10);
    let (x, y) = on_row(&d, "S1");
    d.app.on_click(x, y);
    d.app.on_drag(x, y + 1);
    let still = d.app.tree_scroll;
    d.app.tick_drag();
    assert_eq!(d.app.tree_scroll, still, "only at the edge");
    // Held below the last row, the outline goes on until the end of the book.
    d.app.on_drag(x, r.y + r.height + 2);
    for _ in 0..200 {
        d.app.tick_drag();
        d.draw();
    }
    let bottom = d.app.visible.len() - r.height as usize;
    assert_eq!(d.app.tree_scroll, bottom, "to the end, and not past it");
    let (_, to) = on_row(&d, "S60");
    d.app.on_drag(x, to);
    d.app.drop_tree_drag();
    d.draw();
    let order = d.manuscript();
    let one = order.iter().find(|l| l.starts_with("One:")).unwrap();
    assert!(one.ends_with("S59 S60 S1"), "{one}");
    // And back up again.
    let (x, y) = on_row(&d, "S1");
    d.app.on_click(x, y);
    d.app.on_drag(x, r.y);
    for _ in 0..200 {
        d.app.tick_drag();
        d.draw();
    }
    assert_eq!(d.app.tree_scroll, 0);
    let (_, to) = on_row(&d, "S2");
    d.app.on_drag(x, to);
    d.app.drop_tree_drag();
    let order = d.manuscript();
    let one = order.iter().find(|l| l.starts_with("One:")).unwrap();
    assert!(one.starts_with("One: S1 S2 S3"), "{one}");
}

#[test]
fn only_a_row_that_takes_the_drop_is_marked() {
    let mut d = chapters("drag-mark", &TWO_PARTS);
    d.open_all();
    let marked = |d: &Desk, title: &str| {
        let (x, y) = on_row(d, title);
        let cell = &d.term.backend().buffer()[(x + 6, y)];
        cell.modifier.contains(Modifier::UNDERLINED)
    };
    let (x, y) = on_row(&d, "A");
    d.app.on_click(x, y);
    let (_, to) = on_row(&d, "C");
    d.app.on_drag(x, to);
    d.draw();
    assert!(marked(&d, "C"), "{}", d.screen());
    // A scene of the story has no place among the characters.
    let notebook = d
        .app
        .project
        .roots
        .iter()
        .find(|&&r| !d.app.project.nodes[r].in_manuscript);
    let title = d.app.project.nodes[*notebook.unwrap()].title.clone();
    let (_, to) = on_row(&d, &title);
    d.app.on_drag(x, to);
    d.draw();
    assert!(!marked(&d, &title), "{}", d.screen());
    d.app.tree_drag = None;
}
