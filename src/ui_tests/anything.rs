//! Anything a writer can press, click, paste or resize, in any order, while
//! other programs change the book: nothing stops the app, and no words that
//! were in the book are gone from the computer afterwards.

use super::*;
use std::panic::{AssertUnwindSafe, catch_unwind};

/// Random numbers that are the same on every computer.
struct Luck(u64);

impl Luck {
    fn below(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 33) as usize % n
    }

    fn pick<'a, T>(&mut self, from: &'a [T]) -> &'a T {
        &from[self.below(from.len())]
    }
}

const TYPED: &[char] = &[
    'a', 'e', 'n', 'c', 'p', 'N', 'r', 'd', 'y', 'q', 'j', 'k', 'h', 'l', 'K', 'J', 'x', 'm', 's',
    't', 'u', 'o', 'b', 'g', 'v', 'w', 'z', 'f', ' ', ' ', ' ', '.', ',', '-', '-', '"', '\'', '*',
    '_', '%', '[', ']', '#', '>', '<', '~', '/', '\\', '|', '?', '!', '1', '2', '0', '9', '+', '=',
    'é', 'ß', 'İ', '“', '…', '—', '語', '한', 'א', 'ﬁ', '🙂', '👩', '\u{301}', '\u{200d}',
    '\u{a0}',
];

const KEYS: &[KeyCode] = &[
    KeyCode::Enter,
    KeyCode::Enter,
    KeyCode::Enter,
    KeyCode::Esc,
    KeyCode::Esc,
    KeyCode::Tab,
    KeyCode::BackTab,
    KeyCode::Backspace,
    KeyCode::Delete,
    KeyCode::Up,
    KeyCode::Down,
    KeyCode::Down,
    KeyCode::Left,
    KeyCode::Right,
    KeyCode::Home,
    KeyCode::End,
    KeyCode::PageUp,
    KeyCode::PageDown,
    KeyCode::Insert,
];

const PASTES: &[&str] = &[
    "one line",
    "two\nlines",
    "\r\n\r\n",
    "a\tb\u{b}c\u{2028}d",
    "[[Mara]] %% a note %% TK",
    "> quoted\n>\n> quoted",
    "👩‍👩‍👧 नमस्ते שלום e\u{301}\u{301}",
    "---\ntitle: \"No\"\n---\n\nwords",
    "/no/such/place",
    "***",
];

/// Which boxes a run has been in, and how many steps each.
static SEEN: std::sync::Mutex<std::collections::BTreeMap<String, usize>> =
    std::sync::Mutex::new(std::collections::BTreeMap::new());

/// One thing that happens at the desk; what it was, for the report.
fn step(d: &mut Desk, luck: &mut Luck, outside: &mut Vec<String>) -> String {
    let (w, h) = {
        let size = d.term.backend().buffer().area;
        (size.width.max(1) as usize, size.height.max(1) as usize)
    };
    let wild = wild();
    // Boxes that would start another program on this computer, or go to a
    // folder of whoever runs this.
    let outward = matches!(
        d.app.overlay,
        Overlay::Sources { .. } | Overlay::Pick { .. }
    );
    if outward && !wild {
        d.app.overlay = Overlay::None;
        d.draw();
        return "leave the box".into();
    }
    let exports = matches!(
        d.app.overlay,
        Overlay::Export { .. } | Overlay::Paperback { .. }
    );
    let finished_book = exports && !wild;
    match luck.below(100) {
        0..=33 => {
            let c = *luck.pick(TYPED);
            d.key(KeyCode::Char(c));
            format!("type {c:?}")
        }
        34..=59 => {
            let k = *luck.pick(KEYS);
            if finished_book && k == KeyCode::Enter {
                d.key(KeyCode::Down);
                return "Down".into();
            }
            let with = match luck.below(10) {
                0 | 1 => KeyModifiers::SHIFT,
                2 => KeyModifiers::CONTROL,
                3 => KeyModifiers::ALT,
                4 => KeyModifiers::CONTROL | KeyModifiers::SHIFT,
                _ => KeyModifiers::NONE,
            };
            d.press(KeyEvent::new(k, with));
            format!("{k:?} with {with:?}")
        }
        60..=65 => {
            let n = 1 + luck.below(12) as u8;
            d.key(KeyCode::F(n));
            format!("F{n}")
        }
        66..=77 => {
            let c = *luck.pick(&[
                's', 'c', 'x', 'v', 'a', 'b', 'i', 'k', 'f', 'r', 'o', 't', 'd', 'z', 'y', 'z',
                'e', 'u', 'w', 'l', 'k', 'k',
            ]);
            d.ctrl(c);
            format!("Ctrl-{c}")
        }
        78..=86 => {
            let (x, y) = (luck.below(w) as u16, luck.below(h) as u16);
            if finished_book {
                return "no click".into();
            }
            match luck.below(8) {
                0 => {
                    d.app.on_right_click(x, y);
                    d.draw();
                    format!("right click {x},{y}")
                }
                1 | 2 => {
                    d.app.on_drag(x, y);
                    d.draw();
                    format!("drag to {x},{y}")
                }
                3 => {
                    d.app.drop_tree_drag();
                    d.draw();
                    "let go".into()
                }
                4 => {
                    let down = luck.below(2) == 0;
                    d.app.on_scroll(x, y, down);
                    d.draw();
                    format!("wheel at {x},{y}, down: {down}")
                }
                _ => {
                    d.click(x, y);
                    format!("click {x},{y}")
                }
            }
        }
        87..=90 => {
            let small = luck.below(3) == 0;
            let (w, h) = match small {
                true => (1 + luck.below(30), 1 + luck.below(10)),
                false => (30 + luck.below(150), 8 + luck.below(50)),
            };
            d.resize(w as u16, h as u16);
            format!("resize to {w}x{h}")
        }
        91 | 92 => {
            let all = palette::entries(&d.app);
            if all.is_empty() {
                return "nothing to choose".into();
            }
            let action = luck.pick(&all).action.clone();
            let what = format!("choose {action:?}");
            d.app.run_action(action);
            d.draw();
            what
        }
        93 => {
            let text = *luck.pick(PASTES);
            d.app.on_paste(text);
            d.draw();
            format!("paste {text:?}")
        }
        94 => {
            // Closed and started again; or gone with the power, and started.
            let (stopped, w, h) = (luck.below(3) == 0, w as u16, h as u16);
            if !stopped && !d.app.try_quit() {
                return "it stays open".into();
            }
            let mut again = Desk::open(d.app.project.root.clone(), w, h);
            std::mem::swap(d, &mut again);
            // The book of the desk that is left stays where it is.
            again.root = PathBuf::new();
            format!("start again, without a goodbye: {stopped}")
        }
        95 => {
            d.app.autosave_tick();
            d.app.tick_today();
            d.app.tick_speller();
            d.app.tick_sprint();
            d.app.tick_reading();
            d.draw();
            "ticks".into()
        }
        _ => {
            let open = d.app.project.root == d.root;
            let what = from_outside(&d.root, open, luck, outside);
            // Words that go and come back between two looks were never seen;
            // the app can keep only what it had when it looked.
            let took = ["now", "zeros", "else"].iter().any(|w| what.ends_with(w));
            let looks = if took { 2 } else { luck.below(3) };
            for _ in 0..looks {
                d.app.look_at_the_disk();
            }
            d.draw();
            what
        }
    }
}

/// Every box, also the ones that open folders and start programs: only for a
/// run in a closed room of its own (no home, no network, nothing to start).
fn wild() -> bool {
    std::env::var_os("GRIMOIRE_WILD").is_some()
}

/// Another program works in the book's folder. The words that it takes away
/// itself go on the list, and so do all that it touches in a book that isn't
/// open here: nobody can look after those.
fn from_outside(root: &Path, open: bool, luck: &mut Luck, gone: &mut Vec<String>) -> String {
    let mut files = Vec::new();
    all_files(&root.join("manuscript"), &mut files);
    files.retain(|p| p.extension().is_some_and(|e| e == "md"));
    files.sort();
    if files.is_empty() {
        return "nothing left to change".into();
    }
    let file = luck.pick(&files).clone();
    let name = file.file_stem().unwrap().to_string_lossy().into_owned();
    let text = fs::read_to_string(&file).unwrap_or_default();
    let folder = file.parent().unwrap().to_path_buf();
    if !open {
        gone.push(text.clone());
    }
    match luck.below(16) {
        6 => {
            let _ = fs::write(&file, "");
            format!("{name} is empty now")
        }
        14 => {
            let _ = fs::write(&file, vec![0; text.len()]);
            format!("{name} is full of zeros")
        }
        15 => {
            let _ = fs::write(&file, "Somebody else wrote this.\n");
            format!("{name} says something else")
        }
        7 => {
            let mut bytes = text.into_bytes();
            bytes.extend([0xff, 0xfe, 0x00, b'\n']);
            let _ = fs::write(&file, bytes);
            format!("{name} is no text any more")
        }
        8 => {
            let name = folder.file_name().unwrap().to_string_lossy().into_owned();
            let _ = fs::rename(&folder, folder.with_file_name(format!("{name} moved")));
            format!("the folder {name} has another name")
        }
        9 => {
            let inside = folder.join("05-New-Folder/02-Inside");
            let _ = fs::create_dir_all(&inside);
            let _ = fs::write(inside.join("01-Deep.md"), "Deep words.");
            "a new folder".into()
        }
        10 => {
            let _ = fs::write(root.join("novel.toml"), "title = \n[");
            "novel.toml is broken".into()
        }
        11 => {
            // From here on, what the writer deletes is only in the Trash.
            gone.push("lantern".into());
            let _ = fs::remove_dir_all(root.join(".grimoire/history"));
            "the earlier versions are gone".into()
        }
        12 => {
            let told = format!("---\ntitle: \"Other\"\nstatus: draft\n---\n{text}");
            let _ = fs::write(&file, told);
            format!("{name} has another title")
        }
        13 => {
            let _ = fs::copy(&file, folder.join(format!("01-{name}.md")));
            format!("{name} is there twice")
        }
        0 | 1 => {
            let _ = fs::write(&file, format!("{text}\n\nA line from another computer.\n"));
            format!("{name} gets a line from outside")
        }
        2 => {
            let copy = file.with_file_name(format!("{name} (conflicted copy 2026-12-23).md"));
            let _ = fs::write(copy, format!("{text}\n\nThe other version.\n"));
            format!("{name} gets a conflict copy")
        }
        3 => {
            let _ = fs::rename(&file, file.with_file_name(format!("{name} moved.md")));
            format!("{name} has another name")
        }
        4 => {
            let _ = fs::write(file.with_file_name("09-From-Outside.md"), "New words.\n");
            "a new file".into()
        }
        _ => {
            let _ = fs::remove_file(&file);
            gone.push(text);
            format!("{name} is deleted outside")
        }
    }
}

fn all_files(dir: &Path, out: &mut Vec<PathBuf>) {
    for e in fs::read_dir(dir).into_iter().flatten().flatten() {
        let path = e.path();
        match path.is_dir() {
            true => all_files(&path, out),
            false => out.push(path),
        }
    }
}

/// Plays one evening at the desk; what went wrong, if anything did.
fn evening(seed: u64, steps: usize) -> Option<String> {
    let mut luck = Luck(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
    let root = book(&format!("anything-{seed}"), true);
    // Words of its own in each of a few scenes.
    let place = first_scene(&root).parent().unwrap().to_path_buf();
    let mut marks: Vec<String> = Vec::new();
    for n in 0..4 {
        let mark = format!("lantern{seed}x{n}y");
        let file = match n {
            0..=2 => place.join(format!("0{}-Room-{n}.md", n + 2)),
            _ => root.join("characters/Mara.md"),
        };
        let text = format!(
            "---\ntitle: \"Room {n}\"\n---\n\nMara held the {mark} up.\n\n\u{201c}Not yet,\u{201d} [[Mara]] said. TK\n"
        );
        fs::write(&file, text).unwrap();
        marks.push(mark);
    }
    let mut d = Desk::open(root.clone(), 100, 30);
    let mut gone = Vec::new();
    let mut story: Vec<String> = Vec::new();
    for n in 0..steps {
        match catch_unwind(AssertUnwindSafe(|| step(&mut d, &mut luck, &mut gone))) {
            Ok(what) => {
                if wild() {
                    let on = format!("{:?}", std::mem::discriminant(&d.app.overlay));
                    *SEEN.lock().unwrap().entry(on).or_insert(0usize) += 1;
                }
                story.push(what);
            }
            Err(_) => {
                let last = story[story.len().saturating_sub(12)..].join("\n  ");
                std::mem::forget(d);
                return Some(format!("seed {seed}, step {n}: it stopped after\n  {last}"));
            }
        }
        if d.left {
            break;
        }
    }
    d.app.overlay = Overlay::None;
    d.app.save();
    // A change from outside is taken in at the second look that finds it.
    for _ in 0..3 {
        d.app.look_at_the_disk();
    }
    d.app.save();
    // What the page shows is what the next start reads.
    if d.app.project.root == root && project::is_here(&root) {
        let there = Project::load(&root).unwrap();
        for node in &d.app.project.nodes {
            let away = node.disk.unavailable.is_some() || node.disk.missing > 0;
            if node.kind != project::Kind::Scene || away {
                continue;
            }
            let read = there.nodes.iter().find(|n| n.path == node.path);
            if read.is_none_or(|n| n.body.trim_matches('\n') != node.body.trim_matches('\n')) {
                return Some(format!(
                    "seed {seed}: {} is not as on the page\n  page: {:?}\n  disk: {:?}\n  said: {:?}\n  {}",
                    node.path.display(),
                    node.body,
                    read.map(|n| &n.body),
                    d.app.msg,
                    story.join("\n  ")
                ));
            }
        }
    }
    // The folder around the book is its own too: copies of the book go there.
    let around = root.parent().unwrap();
    assert_eq!(around.file_name(), root.file_name());
    let mut files = Vec::new();
    all_files(around, &mut files);
    all_files(&own_data(), &mut files);
    let everything: Vec<String> = files
        .iter()
        .map(|p| String::from_utf8_lossy(&fs::read(p).unwrap_or_default()).into_owned())
        .collect();
    let _ = fs::remove_dir_all(around);
    let lost: Vec<&String> = marks
        .iter()
        .filter(|mark| {
            !everything
                .iter()
                .chain(&gone)
                .any(|text| text.contains(*mark) || text == "lantern")
        })
        .collect();
    if lost.is_empty() {
        return None;
    }
    Some(format!(
        "seed {seed}: {lost:?} is nowhere\n  {}",
        story.join("\n  ")
    ))
}

#[test]
fn nothing_a_writer_does_stops_the_app_or_loses_words() {
    // Longer: GRIMOIRE_EVENINGS=400 GRIMOIRE_STEPS=2000 cargo test …
    let number = |name: &str, usual: usize| {
        std::env::var(name)
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(usual)
    };
    let (evenings, steps) = (
        number("GRIMOIRE_EVENINGS", 24),
        number("GRIMOIRE_STEPS", 250),
    );
    let first = number("GRIMOIRE_FIRST", 1);
    let next = std::sync::atomic::AtomicUsize::new(first);
    let wrong = std::sync::Mutex::new(Vec::new());
    std::thread::scope(|s| {
        for _ in 0..6 {
            s.spawn(|| {
                loop {
                    let seed = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    if seed >= first + evenings {
                        return;
                    }
                    if let Some(what) = evening(seed as u64, steps) {
                        wrong.lock().unwrap().push(what);
                    }
                }
            });
        }
    });
    let wrong = wrong.into_inner().unwrap();
    if wild() {
        println!("steps in each box: {:?}", SEEN.lock().unwrap());
    }
    assert!(
        wrong.is_empty(),
        "{} evenings:\n{}",
        wrong.len(),
        wrong.join("\n\n")
    );
}
