//! Words on the desk reach the disk, whatever else goes wrong around them,
//! and the desk never says they did when they didn't.

use super::*;
use grimoire_core::{history, search};

/// Something in the way of a folder in `.grimoire`: nothing can be put there.
/// One run with `sudo` does the same to a real book.
fn block(root: &Path, name: &str) -> PathBuf {
    let dir = root.join(".grimoire").join(name);
    if dir.is_dir() {
        fs::remove_dir_all(&dir).unwrap();
    }
    fs::write(&dir, "in the way").unwrap();
    dir
}

#[test]
fn words_are_saved_when_earlier_versions_cant_be_kept() {
    let root = book("no-history", true);
    let scene = first_scene(&root);
    let old = fs::read_to_string(&scene).unwrap();
    let mut d = Desk::open(root.clone(), 120, 35);
    let history = block(&root, "history");
    block(&root, "recovery");
    d.key(KeyCode::Tab);
    d.typed("new words ");
    assert!(d.app.commit_saves(), "{}", d.app.msg);
    let on_disk = |scene: &Path| fs::read_to_string(scene).unwrap();
    assert!(on_disk(&scene).contains("new words"));
    assert!(d.app.msg.contains("earlier versions"), "{}", d.app.msg);

    // Said once, not at every pause in the typing. A save asked for says it
    // again.
    d.app.msg.clear();
    d.typed("and more ");
    assert!(d.app.commit_saves());
    assert!(on_disk(&scene).contains("and more"));
    assert_eq!(d.app.msg, "");
    d.typed("and yet more ");
    d.ctrl('s');
    assert!(d.app.msg.contains("earlier versions"), "{}", d.app.msg);

    // Once there's room again, the scene as it was before the first of these
    // words is still kept.
    fs::remove_file(history).unwrap();
    d.typed("at last ");
    d.ctrl('s');
    assert_eq!(d.app.msg, "saved");
    let kept = history::versions(&root, &scene);
    assert!(kept.iter().any(|v| v.text == old), "{}", kept.len());
}

/// Fixing a name goes through the book like a replace does: it stops before
/// the first change when no version from before can be kept, and it says so
/// when a scene couldn't be saved.
#[test]
fn a_name_is_fixed_everywhere_or_the_desk_says_where_not() {
    let root = book("fix-name", true);
    let scene = first_scene(&root);
    fs::write(&scene, "Catelyn met Catelin.\n").unwrap();
    let mut d = Desk::open(root.clone(), 120, 35);
    let history = block(&root, "history");
    d.app.fix_name("Catelin", "Catelyn");
    assert!(d.app.msg.contains("stopped"), "{}", d.app.msg);
    assert_eq!(
        fs::read_to_string(&scene).unwrap(),
        "Catelyn met Catelin.\n"
    );
    fs::remove_file(history).unwrap();

    let gone = scene.with_extension("away");
    fs::rename(&scene, &gone).unwrap();
    d.app.fix_name("Catelin", "Catelyn");
    assert!(d.app.msg.contains("0 saved"), "{}", d.app.msg);
    fs::rename(&gone, &scene).unwrap();
    d.app.commit_saves();
    assert_eq!(
        fs::read_to_string(&scene).unwrap(),
        "Catelyn met Catelyn.\n"
    );
}

#[test]
fn replacing_one_match_says_so_when_it_isnt_saved() {
    let root = book("replace-one", true);
    let scene = first_scene(&root);
    fs::write(&scene, "oldname and oldname\n").unwrap();
    let mut d = Desk::open(root.clone(), 120, 35);
    let p = &d.app.project;
    let hits = search::book(p, &p.parents(), "oldname", Default::default());
    fs::remove_file(&scene).unwrap();
    d.app.replace_hit(&hits[0], "oldname", "newname");
    assert!(d.app.msg.contains("0 saved"), "{}", d.app.msg);
}

/// Look at the disk now, as the desk does every couple of seconds. Twice, for
/// a file that's missing gets a second look.
fn looks(d: &mut Desk) {
    for _ in 0..3 {
        d.app.look_at_the_disk();
    }
}

/// A USB stick pulled out, a network drive that drops, a folder moved in the
/// file manager: the book isn't there, but none of it was deleted.
#[test]
fn a_book_that_goes_away_waits_on_the_desk_until_its_back() {
    // An empty folder can be left where a drive was.
    for empty in [false, true] {
        let root = book(if empty { "away-empty" } else { "away" }, true);
        let scene = first_scene(&root);
        let gone = root.with_extension("gone");
        let _ = fs::remove_dir_all(&gone);
        let mut d = Desk::open(root.clone(), 120, 35);
        let scenes = d.app.project.nodes.len();
        d.key(KeyCode::Tab);
        d.typed("the last words ");
        fs::rename(&root, &gone).unwrap();
        if empty {
            fs::create_dir(&root).unwrap();
        }
        looks(&mut d);
        assert!(d.app.msg.contains("folder isn't there"), "{}", d.app.msg);
        assert!(d.app.msg.contains("kept on this computer"), "{}", d.app.msg);
        d.typed("and a few more ");
        d.ctrl('s');
        looks(&mut d);
        assert!(d.shows("1 waiting"), "{}", d.screen());
        assert_eq!(d.app.project.nodes.len(), scenes, "nothing was deleted");
        let words = "the last words and a few more";
        assert!(d.app.editor.text().contains(words));

        // Nothing is made where the book was: it would hide under the drive.
        d.app.tick_today();
        d.app.save_resume(true);
        d.app.note_day(true);
        let left = fs::read_dir(&root).map(|r| r.count());
        assert_eq!(left.ok(), empty.then_some(0));

        if empty {
            fs::remove_dir(&root).unwrap();
        }
        fs::rename(&gone, &root).unwrap();
        looks(&mut d);
        assert!(d.app.msg.contains("is back"), "{}", d.app.msg);
        let saved = fs::read_to_string(&scene).unwrap();
        assert!(saved.contains(words), "{saved}");
        // And the copy on this computer is no longer needed.
        let p = Project::load(&root).unwrap();
        assert!(recovery::pending(&p).is_empty());
    }
}

#[test]
fn the_first_words_say_where_you_are_and_since_when() {
    use grimoire_core::resume::{self, Resume};
    let root = book("back-in", true);
    let file = first_scene(&root);
    let empty = fs::read_to_string(&file).unwrap();
    fs::write(&file, format!("{empty}\nIt was a dark night.\n")).unwrap();
    let scene = resume::relative(&root, &file);
    let now = chrono::Local::now();
    for (machine, before, said) in [
        (
            resume::machine_name(),
            0,
            "last written today at ".to_string(),
        ),
        (
            "laptop".into(),
            1,
            "last written on laptop, yesterday at ".into(),
        ),
    ] {
        let when = now - chrono::Duration::days(before);
        let r = Resume {
            scene: scene.clone(),
            line: 0,
            column: 0,
            machine,
            when,
        };
        resume::write(&root, &r, "Scene One", "").unwrap();
        let app = App::with(Project::load(&root).unwrap(), setup(&root)).unwrap();
        let want = format!("{said}{}", when.format("%-I:%M %P"));
        assert!(app.msg.starts_with("back in Scene One · "), "{}", app.msg);
        assert!(app.msg.ends_with(&want), "{} / {want}", app.msg);
    }
    // In one piece in the smallest window.
    let d = Desk::open(root, 80, 24);
    assert!(d.shows(&d.app.msg), "{}", d.screen());
}

#[test]
fn words_kept_while_a_book_was_away_are_offered_when_it_opens_again() {
    // The same place, and another: a stick can get a new letter or name.
    for elsewhere in [false, true] {
        let root = book(if elsewhere { "away-new" } else { "away-shut" }, true);
        let scene = first_scene(&root);
        let page = "She drove all night, and the road drove with her. ".repeat(20);
        fs::write(&scene, &page).unwrap();
        let gone = root.with_extension("gone");
        let _ = fs::remove_dir_all(&gone);
        let mut d = Desk::open(root.clone(), 120, 35);
        d.key(KeyCode::Tab);
        d.typed("typed on the train ");
        fs::rename(&root, &gone).unwrap();
        looks(&mut d);
        assert!(d.app.try_quit(), "{}", d.app.msg);
        let said = d.app.parting_words().unwrap();
        let kept = recovery::away_dir(&root);
        assert!(said.contains(&kept.display().to_string()), "{said}");
        assert!(kept.is_dir());
        d.root = PathBuf::new();
        drop(d);
        assert!(!root.exists());

        let back = if elsewhere { gone } else { root.clone() };
        if !elsewhere {
            fs::rename(root.with_extension("gone"), &root).unwrap();
        }
        let scene = back.join(scene.strip_prefix(&root).unwrap());
        let on_disk = || fs::read_to_string(&scene).unwrap();
        assert!(!on_disk().contains("on the train"), "not saved yet");
        let mut d = Desk::open(back.clone(), 120, 35);
        assert!(d.shows("RECOVERED WORDS"), "{}", d.screen());
        d.key(KeyCode::Enter);
        assert!(on_disk().contains("typed on the train"));
        assert_eq!(d.app.parting_words(), None);
        assert!(!recovery::away_dir(&root).exists(), "nothing left behind");
        let p = Project::load(&back).unwrap();
        assert!(recovery::pending(&p).is_empty());
    }
}

/// "Decide later" means later: writing on in that scene first must not take
/// the words that are waiting.
#[test]
fn words_left_for_later_are_offered_again_after_a_day_of_writing() {
    let root = book("later-still", true);
    let scene = first_scene(&root);
    left_behind(&root, &scene, "The words from before the crash.\n");
    let mut d = Desk::open(root.clone(), 120, 35);
    d.key(KeyCode::Esc);
    d.key(KeyCode::Tab);
    d.typed("Another day. ");
    d.ctrl('s');
    assert!(fs::read_to_string(&scene).unwrap().contains("Another day."));
    let waiting = || recovery::pending(&Project::load(&root).unwrap());
    assert_eq!(waiting().len(), 1, "a save took them");
    // Nor may a save that fails put its own copy over them.
    let mut p = Project::load(&root).unwrap();
    let i = p.nodes.iter().position(|n| n.path == scene).unwrap();
    p.nodes[i].body = "Words of the new day.\n".into();
    recovery::Keeper::default().keep(&p, i).unwrap();
    assert_eq!(waiting().len(), 2);

    // The newest goes back into the scene, the older copy to the Trash.
    let mut d = Desk::open(root.clone(), 120, 35);
    assert!(matches!(d.app.overlay, Overlay::Recover { .. }));
    d.key(KeyCode::Enter);
    assert!(d.app.msg.contains("restored 1 scene"), "{}", d.app.msg);
    assert!(d.app.msg.contains("1 older copy is"), "{}", d.app.msg);
    let now = fs::read_to_string(&scene).unwrap();
    assert!(now.contains("Words of the new day."), "{now}");
    let trash = fs::read_dir(project::trash_dir(&root)).unwrap();
    let kept: Vec<String> = trash
        .filter_map(|e| fs::read_to_string(e.unwrap().path()).ok())
        .collect();
    assert!(
        kept.iter()
            .any(|t| t.contains("The words from before the crash.")),
        "{kept:?}"
    );
    assert!(waiting().is_empty());
}

/// Another program cuts a scene to nothing: a full disk, a crash, a service
/// that has the file only online. The words are on the desk and nowhere else.
/// They stay there, and if the file never fills again, the next start offers
/// them back.
#[test]
fn words_of_a_scene_that_was_emptied_come_back() {
    for back in [false, true] {
        let root = book(if back { "emptied-back" } else { "emptied" }, true);
        let scene = first_scene(&root);
        let was = "---\ntitle: \"Scene One\"\n---\n\nThe lamp went out.\n";
        fs::write(&scene, was).unwrap();
        let mut d = Desk::open(root.clone(), 120, 35);
        fs::write(&scene, "").unwrap();
        looks(&mut d);
        // A new file from elsewhere: the whole book is read again.
        fs::write(scene.with_file_name("09-New.md"), "New.\n").unwrap();
        looks(&mut d);
        let nodes = &d.app.project.nodes;
        assert!(nodes.iter().any(|n| n.path.ends_with("09-New.md")));
        let n = nodes.iter().find(|n| n.path == scene).unwrap();
        assert_eq!(n.file_text(), was, "still on the desk");
        assert_eq!(fs::read_to_string(&scene).unwrap(), "", "not written over");
        if back {
            fs::write(&scene, was).unwrap();
            looks(&mut d);
        }
        // No goodbye.
        d.root = PathBuf::new();
        drop(d);

        let mut d = Desk::open(root.clone(), 120, 35);
        assert_eq!(matches!(d.app.overlay, Overlay::Recover { .. }), !back);
        if !back {
            d.key(KeyCode::Enter);
            assert!(d.app.msg.contains("restored 1 scene"), "{}", d.app.msg);
        }
        assert_eq!(fs::read_to_string(&scene).unwrap(), was);
        let p = Project::load(&root).unwrap();
        assert!(recovery::pending(&p).is_empty());
    }
}

/// A scene that can't be changed takes no words back. They aren't "restored",
/// and they aren't thrown away either.
#[test]
fn recovered_words_wait_for_a_scene_that_cant_take_them() {
    let root = book("recover-locked", true);
    let scene = first_scene(&root);
    left_behind(&root, &scene, "Words that must not go.\n");
    // Saved by an old program in an old encoding: Grimoire shows it, read-only.
    fs::write(&scene, b"caf\xe9\n").unwrap();
    let mut d = Desk::open(root.clone(), 120, 35);
    assert!(matches!(d.app.overlay, Overlay::Recover { .. }));
    d.key(KeyCode::Enter);
    assert!(d.app.msg.contains("offered again"), "{}", d.app.msg);
    assert!(!d.app.msg.contains("restored"), "{}", d.app.msg);
    assert_eq!(fs::read(&scene).unwrap(), b"caf\xe9\n", "untouched");
    let p = Project::load(&root).unwrap();
    assert_eq!(recovery::pending(&p).len(), 1);
}

/// Obsidian renames the open scene, and the next thing done here reads the
/// book again before the regular look at the disk does.
#[test]
fn an_open_scene_that_moved_away_is_followed_or_closed_whoever_looks_first() {
    for gone in [false, true] {
        let root = book("moved-away", true);
        let scene = first_scene(&root);
        let mut d = Desk::open(root.clone(), 120, 35);
        d.key(KeyCode::Tab);
        d.typed("mine ");
        assert!(d.app.commit_saves(), "{}", d.app.msg);
        let words = fs::read_to_string(&scene).unwrap();
        let elsewhere = scene.with_file_name("01-Somewhere Else.md");
        if gone {
            fs::remove_file(&scene).unwrap();
        } else {
            fs::rename(&scene, &elsewhere).unwrap();
        }
        // A new chapter: the book is read again, and no scene opens.
        d.app.focus = Focus::Tree;
        d.key(KeyCode::Char('c'));
        d.typed("Another");
        d.key(KeyCode::Enter);
        assert!(d.app.msg.contains("Another"), "{}", d.app.msg);
        d.app.focus = Focus::Editor;
        d.typed("later ");
        d.app.commit_saves();
        if gone {
            assert!(!d.app.editor.text().contains("later"), "typed into nothing");
            assert_eq!(d.app.editor.text(), "");
            assert!(d.app.msg.contains("no scene is open"), "{}", d.app.msg);
        } else {
            let now = fs::read_to_string(&elsewhere).unwrap();
            assert!(now.contains("later "), "{}", d.app.msg);
            assert_eq!(now.replace("later ", ""), words);
        }
    }
}

/// Every file of a book with its words, but for the app's own folder.
fn everything(root: &Path) -> Vec<(PathBuf, String)> {
    let mut out = Vec::new();
    let mut dirs = vec![root.to_path_buf()];
    while let Some(dir) = dirs.pop() {
        for e in fs::read_dir(&dir).unwrap().flatten() {
            if e.file_name() == ".grimoire" {
            } else if e.path().is_dir() {
                dirs.push(e.path());
            } else {
                let words = fs::read(e.path()).unwrap();
                out.push((e.path(), String::from_utf8_lossy(&words).into_owned()));
            }
        }
    }
    out.sort();
    out
}

/// The same files with the same words, or what's different.
fn same_files(root: &Path, want: &[(PathBuf, String)], when: &str) {
    let now = everything(root);
    let only = |a: &[(PathBuf, String)], b: &[(PathBuf, String)]| {
        let odd = a.iter().filter(|f| !b.contains(f)).cloned();
        odd.collect::<Vec<_>>()
    };
    let (more, less) = (only(&now, want), only(want, &now));
    assert!(
        more.is_empty() && less.is_empty(),
        "{when}\n now: {more:#?}\nwant: {less:#?}"
    );
}

/// A file whose name says something else than its title, as a book from
/// another app or an older Grimoire has them.
#[test]
fn a_rename_taken_back_leaves_every_file_as_it_was() {
    for (file, front) in [
        ("01-Scene-One.md", "---\ntitle: Gravel\n---\n\n"),
        ("1-low tide.md", ""),
        (
            "Loose.md",
            "---\r\n# mine\r\ntitle: 'It''s low' # for now\r\npov: Wren\r\n---\r\n",
        ),
        ("07 Low.md", "\u{feff}---\ntitle: |-\n  Low\n  tide\n---\nx"),
    ] {
        let root = book("rename-back", true);
        let first = first_scene(&root);
        let dir = first.parent().unwrap().to_path_buf();
        fs::remove_file(&first).unwrap();
        let scene = dir.join(file);
        fs::write(&scene, format!("{front}The lot was empty.\n")).unwrap();
        fs::create_dir_all(root.join("characters")).unwrap();
        let link = format!("[[{}]]", file.trim_end_matches(".md"));
        fs::write(root.join("characters/Wren.md"), format!("In {link}.\n")).unwrap();
        let before = everything(&root);

        let mut d = Desk::open(root.clone(), 120, 35);
        d.app.focus = Focus::Tree;
        for path in [scene.clone(), dir.clone()] {
            let i = d.app.project.nodes.iter().position(|n| n.path == path);
            d.app.sel = d.app.visible.iter().position(|&v| Some(v) == i).unwrap();
            d.key(KeyCode::Char('r'));
            d.typed(" of Glass");
            d.key(KeyCode::Enter);
            assert!(d.app.msg.contains("renamed to"), "{file}: {}", d.app.msg);
        }
        let after = everything(&root);
        assert_ne!(after, before);
        for _ in 0..2 {
            d.ctrl('z');
            d.ctrl('z');
            same_files(&root, &before, &format!("undo, {file}: {}", d.app.msg));
            d.ctrl('y');
            d.ctrl('y');
            same_files(&root, &after, &format!("redo, {file}: {}", d.app.msg));
        }
    }
}

/// "Letter 2" is not a copy of "Letter" when it says something else: a delete
/// of the one leaves the other where it is, and the box says so before.
#[test]
fn a_second_letter_stays_when_the_first_is_deleted() {
    let root = book("second-letter", false);
    let dir = first_scene(&root).parent().unwrap().to_path_buf();
    fs::write(dir.join("Letter.md"), "The harbor froze last night.\n").unwrap();
    fs::write(
        dir.join("Letter 2.md"),
        "I sold the piano, not the stool.\n",
    )
    .unwrap();
    let mut d = Desk::open(root, 120, 35);
    let path = dir.join("Letter.md");
    let row = |a: &App| {
        let is = |&v: &usize| a.project.nodes[v].path == path;
        a.visible.iter().position(is)
    };
    assert!(row(&d.app).is_some(), "{}", d.screen());
    d.app.sel = row(&d.app).unwrap();
    d.app.focus = Focus::Tree;
    d.key(KeyCode::Char('d'));
    assert!(d.shows("5 words go with it."), "{}", d.screen());
    d.key(KeyCode::Char('y'));
    assert!(!path.exists());
    assert!(dir.join("Letter 2.md").exists(), "{}", d.status());
}

/// A sync service or another desk can put something in the Trash while the
/// question about emptying it is open. The question didn't name it, so it
/// stays.
#[test]
fn emptying_the_trash_leaves_what_came_in_after_the_question() {
    let root = book("empty-late", true);
    let named = project::trash(&root, &first_scene(&root)).unwrap();
    let mut d = Desk::open(root.clone(), 120, 35);
    d.app.start_empty_trash();
    let late = project::trash_dir(&root).join("1727380000-03-Late.md");
    fs::write(&late, "from the other computer").unwrap();
    d.key(KeyCode::Char('y'));
    assert!(!named.exists(), "what the question named is gone");
    assert_eq!(
        fs::read_to_string(&late).ok().as_deref(),
        Some("from the other computer"),
        "{}",
        d.app.msg
    );
    let said = "emptied the Trash · 1 thing came in meanwhile, and it's still there";
    assert_eq!(d.app.msg, said);
    // Asked again, the question is about that one too.
    d.app.start_empty_trash();
    d.key(KeyCode::Char('y'));
    assert!(!late.exists());
    assert_eq!(d.app.msg, "the Trash is empty");
}

/// Nothing can be deleted from a drive that isn't there, and the desk doesn't
/// say that it was.
#[test]
fn emptying_the_trash_of_a_book_thats_away_deletes_nothing() {
    let root = book("empty-away", true);
    let named = project::trash(&root, &first_scene(&root)).unwrap();
    let mut d = Desk::open(root.clone(), 120, 35);
    d.app.start_empty_trash();
    let away = root.with_file_name("away");
    let _ = fs::remove_dir_all(&away);
    fs::rename(&root, &away).unwrap();
    d.key(KeyCode::Char('y'));
    assert!(d.app.msg.starts_with("couldn't delete it"), "{}", d.app.msg);
    fs::rename(&away, &root).unwrap();
    assert!(named.exists());
}

/// A new book's first scenes are all alike, and none is another one moved: when
/// the open one is deleted elsewhere, its words don't land in the next chapter.
#[test]
fn a_scene_deleted_elsewhere_is_not_taken_for_another_empty_one() {
    let root = book("alike", true);
    let scene = first_scene(&root);
    let old = scene.with_file_name("09-Old.md");
    fs::write(&old, "old").unwrap();
    project::trash(&root, &old).unwrap();
    let mut d = Desk::open(root.clone(), 120, 35);
    d.key(KeyCode::Tab);
    d.typed("words nobody else has ");
    let before = everything(&root);
    fs::remove_file(&scene).unwrap();
    // Anything that reads the outline again: here, emptying the Trash.
    d.app.start_empty_trash();
    d.key(KeyCode::Char('y'));
    assert_eq!(d.app.editor.text(), "", "it closed");
    let said = "isn't in the book any more · its unsaved words are kept";
    assert!(d.app.msg.contains(said), "{}", d.app.msg);
    d.app.commit_saves();
    let after = everything(&root);
    let left = before.into_iter().filter(|(p, _)| *p != scene);
    assert_eq!(after, left.collect::<Vec<_>>(), "no other scene changed");
    let e = Desk::open(root.clone(), 120, 35);
    let Overlay::Recover { items, .. } = &e.app.overlay else {
        panic!("nothing is offered: {}", e.screen());
    };
    assert!(items[0].text.contains("words nobody else has"));
}

/// An act renamed elsewhere takes all its chapters along, and in a new book
/// their first scenes are all alike: the open one is the one in its place.
#[test]
fn a_scene_that_moved_with_others_like_it_is_followed_by_its_place() {
    let root = book("moved-alike", true);
    let act = root.join("manuscript/01-Act-One");
    let scene = act.join("02-Chapter-Two/01-Scene-One.md");
    let mut d = Desk::open(root.clone(), 120, 35);
    let i = d.app.project.nodes.iter().position(|n| n.path == scene);
    d.app.reveal(i.unwrap());
    d.app.focus = Focus::Tree;
    d.key(KeyCode::Enter);
    d.typed("thunder ");
    let renamed = act.with_file_name("01-The-Coast");
    fs::rename(&act, &renamed).unwrap();
    d.app.look_at_the_disk();
    assert!(d.app.msg.contains("followed it"), "{}", d.app.msg);
    d.app.commit_saves();
    let holds: Vec<PathBuf> = everything(&root)
        .into_iter()
        .filter(|(_, text)| text.contains("thunder"))
        .map(|(path, _)| path)
        .collect();
    assert_eq!(holds, [renamed.join("02-Chapter-Two/01-Scene-One.md")]);
}

/// A copy made while a scene waits to be saved has its words too, and the
/// book that's opened from it offers them.
#[test]
fn a_copy_made_while_a_scene_waits_has_its_words() {
    let root = book("copy-waiting", true);
    let scene = first_scene(&root);
    let mut d = Desk::open(root.clone(), 120, 35);
    d.key(KeyCode::Tab);
    d.typed("words nobody else has ");
    fs::remove_file(&scene).unwrap();
    d.app.save_copy();
    let copies = grimoire_core::shelf::copies_dir(&d.app.books_home);
    let zip = fs::read_dir(&copies)
        .unwrap()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.to_string_lossy().contains("copy-waiting"))
        .max()
        .unwrap_or_else(|| panic!("no copy in {}: {}", copies.display(), d.app.msg));
    let there = root.with_file_name("opened");
    let _ = fs::remove_dir_all(&there);
    let opened = grimoire_core::shelf::open_copy(&zip, &there).unwrap();
    let e = Desk::open(opened, 120, 35);
    let Overlay::Recover { items, .. } = &e.app.overlay else {
        panic!("nothing is offered: {}", e.screen());
    };
    assert!(items[0].text.contains("words nobody else has"));
}
