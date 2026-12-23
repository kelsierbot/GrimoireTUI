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
