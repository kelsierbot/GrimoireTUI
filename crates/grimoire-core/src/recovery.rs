//! Words that couldn't be saved the normal way.
//!
//! Autosave writes a scene a couple of seconds after you stop typing, so most
//! of the time there is nothing here. This is for the rest: a save that failed
//! (a full disk, a file another program has locked), a crash, a terminal closed
//! while a save was refused. The scene's full text goes to
//! `.grimoire/recovery/<same path as the scene>`, and the next launch offers it
//! back beside what's on disk.
//!
//! A book can also be out of reach altogether: its drive was pulled out, a
//! network drive dropped, its folder was moved while it was open. Its scenes
//! are then kept on this computer, in Grimoire's own data folder, and offered
//! when the book is opened again, there or at its new place.

use anyhow::{Context, Result};
use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use crate::names;
use crate::project::{self, Kind, Project};
use crate::sync::Fingerprint;

pub fn dir(root: &Path) -> PathBuf {
    root.join(".grimoire").join("recovery")
}

/// What this computer keeps for books that were out of reach, a folder each.
fn on_this_computer() -> PathBuf {
    crate::paths::data_dir().join("recovery")
}

/// The folder there for this book: its name, to be found by a person, and a
/// number for the place it's in, as two books can have one name.
pub fn away_dir(root: &Path) -> PathBuf {
    let name = root.file_name().unwrap_or_default().to_string_lossy();
    let place = Fingerprint::of_bytes(root.as_os_str().as_encoded_bytes()).hash;
    let name = format!("{}-{place:016x}", names::cut(&names::stem(&name), 60));
    on_this_computer().join(name)
}

/// Where a scene's words were kept.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place {
    /// In the book's own `.grimoire/recovery`.
    Book,
    /// In Grimoire's data folder, for a book that couldn't take them.
    Computer,
}

/// Keeps an open book's unsaved words, and lets go of them once they're
/// saved. It only ever replaces or removes copies it made or took in itself:
/// one from another day that was left for later has words of its own.
#[derive(Debug, Default)]
pub struct Keeper {
    mine: HashMap<PathBuf, Copy>,
}

/// A copy of ours: the scene it's for, and the text in it.
#[derive(Debug)]
struct Copy {
    scene: PathBuf,
    text: Fingerprint,
}

impl Keeper {
    /// Keep scene `i`'s text safe until it can be saved for real: in the
    /// book, or on this computer when the book can't take it.
    pub fn keep(&mut self, p: &Project, i: usize) -> Result<Place> {
        let n = &p.nodes[i];
        self.keep_text(&p.root, &n.path, &n.file_text(), || looks(p))
    }

    fn keep_text(
        &mut self,
        root: &Path,
        scene: &Path,
        text: &str,
        looks: impl FnOnce() -> Looks,
    ) -> Result<Place> {
        let rel = scene
            .strip_prefix(root)
            .with_context(|| format!("{} isn't inside this book", scene.display()))?;
        let in_book = project::own_dir(root, "recovery").and_then(|base| {
            self.put(&base, rel, scene, text, |file| {
                crate::atomic::write_copy(file, text.as_bytes(), scene)
            })
        });
        let Err(refused) = in_book else {
            return Ok(Place::Book);
        };
        let base = away_dir(root);
        self.put(&base, rel, scene, text, |file| {
            crate::atomic::write_private(file, text.as_bytes())
        })
        .and_then(|_| Record::note(&base, root, looks))
        .map_err(|_| refused)?;
        Ok(Place::Computer)
    }

    fn put(
        &mut self,
        base: &Path,
        rel: &Path,
        scene: &Path,
        text: &str,
        write: impl Fn(&Path) -> Result<()>,
    ) -> Result<()> {
        let file = base.join(rel);
        let now = Fingerprint::of(text);
        match self.mine.get(&file) {
            Some(copy) if copy.text == now && file.exists() => return Ok(()),
            Some(_) => {}
            None => set_by(base, rel, now)?,
        }
        if let Some(d) = file.parent() {
            fs::create_dir_all(d).with_context(|| format!("creating {}", d.display()))?;
        }
        write(&file)?;
        let scene = scene.to_path_buf();
        self.mine.insert(file, Copy { scene, text: now });
        Ok(())
    }

    /// The words of this copy are back in their scene: once that's saved,
    /// the copy can go.
    pub fn took(&mut self, item: &Pending) {
        let copy = Copy {
            scene: item.scene.clone(),
            text: Fingerprint::of(&item.text),
        };
        self.mine.insert(item.file.clone(), copy);
    }

    /// The scene saved properly, so any copy kept for it is out of date.
    pub fn clear(&mut self, scene: &Path) {
        self.mine.retain(|file, copy| {
            let done = copy.scene == scene;
            if done {
                let _ = fs::remove_file(file);
                tidy(file);
            }
            !done
        });
    }

    /// This scene isn't in the book any more. Its words stay where they are
    /// until the writer has decided: whatever is saved under that name later
    /// is something else.
    pub fn leave(&mut self, scene: &Path) {
        self.mine.retain(|_, copy| copy.scene != scene);
    }

    /// Scenes moved: their copies are still theirs.
    pub fn follow(&mut self, moved: impl Fn(&Path) -> Option<PathBuf>) {
        for copy in self.mine.values_mut() {
            if let Some(to) = moved(&copy.scene) {
                copy.scene = to;
            }
        }
    }
}

/// Words kept on another day are where these want to go: set them by, in a
/// folder of their own. They're offered with the rest.
fn set_by(base: &Path, rel: &Path, now: Fingerprint) -> Result<()> {
    let file = base.join(rel);
    match Fingerprint::read(&file) {
        None if file.symlink_metadata().is_err() => return Ok(()),
        Some(kept) if kept == now => return Ok(()),
        _ => {}
    }
    let stamp = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let mut n = 1;
    let left = loop {
        let left = base.join(format!("{LEFT}{stamp}-{n}"));
        match fs::create_dir(&left) {
            Ok(()) => break left,
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => n += 1,
            Err(e) => return Err(e).with_context(|| format!("creating {}", left.display())),
        }
    };
    let to = left.join(rel);
    if let Some(d) = to.parent() {
        fs::create_dir_all(d).with_context(|| format!("creating {}", d.display()))?;
    }
    fs::rename(&file, &to).with_context(|| format!("setting {} aside", file.display()))
}

/// Folders of copies set by, inside a recovery folder. No folder of a book
/// starts with a dot.
const LEFT: &str = ".left-";

/// Take away what a copy leaves behind: empty folders, and the record of a
/// book that has nothing here any more.
fn tidy(file: &Path) {
    let away = on_this_computer();
    for d in file.ancestors().skip(1) {
        if d == away || d.ends_with(".grimoire/recovery") {
            break;
        }
        if d.parent() == Some(&away) {
            let record = d.join(Record::FILE);
            let only = fs::read_dir(d).is_ok_and(|r| {
                let mut names = r.flatten().map(|e| e.file_name());
                names.all(|n| n == Record::FILE)
            });
            if only {
                let _ = fs::remove_file(record);
            }
        }
        if fs::remove_dir(d).is_err() {
            break;
        }
    }
}

/// What a few scenes of a book look like, by their place in it.
type Looks = BTreeMap<String, String>;

/// The longest scenes of the manuscript, as they are on disk. Not short ones:
/// every new book starts out with the same page.
fn looks(p: &Project) -> Looks {
    const TOO_SHORT: u64 = 400;
    let mut scenes: Vec<(u64, String, String)> = p
        .nodes
        .iter()
        .filter_map(|n| {
            let seen = n.seen.filter(|f| f.len >= TOO_SHORT)?;
            let rel = n.path.strip_prefix(&p.root).ok()?;
            rel.starts_with("manuscript").then(|| {
                let parts = rel.components().map(|c| c.as_os_str().to_string_lossy());
                let place = parts.collect::<Vec<_>>().join("/");
                (seen.len, place, format!("{}-{:016x}", seen.len, seen.hash))
            })
        })
        .collect();
    scenes.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
    scenes.truncate(5);
    scenes.into_iter().map(|(_, at, look)| (at, look)).collect()
}

/// Which book a folder on this computer is for: where it was, and what a few
/// of its scenes looked like, to know it again in another place.
#[derive(Debug, Default, serde::Serialize, serde::Deserialize)]
struct Record {
    book: String,
    #[serde(default)]
    scenes: Looks,
}

impl Record {
    const FILE: &'static str = "book.toml";

    fn read(folder: &Path) -> Option<Record> {
        toml::from_str(&fs::read_to_string(folder.join(Record::FILE)).ok()?).ok()
    }

    fn note(folder: &Path, root: &Path, looks: impl FnOnce() -> Looks) -> Result<()> {
        if Record::read(folder).is_some() {
            return Ok(());
        }
        let record = Record {
            book: root.to_string_lossy().to_string(),
            scenes: looks(),
        };
        let text = toml::to_string(&record).context("writing down which book this is")?;
        crate::atomic::write_private(&folder.join(Record::FILE), text.as_bytes())
    }

    /// Is `p` this book, opened from another place? Then nothing is left at
    /// the old one, and a scene of it is the same to the letter.
    fn is_of(&self, p: &Project) -> bool {
        let same = |(at, look)| self.scenes.get(at) == Some(look);
        !project::is_here(Path::new(&self.book)) && looks(p).iter().any(same)
    }
}

/// A recovered copy that differs from what's saved.
#[derive(Debug, Clone, PartialEq)]
pub struct Pending {
    pub scene: PathBuf,
    pub title: String,
    pub file: PathBuf,
    pub text: String,
    pub saved_words: usize,
    pub recovered_words: usize,
    pub when: Option<SystemTime>,
}

/// The folders that hold copies for this book, each laid out like the book:
/// its own recovery folder, this computer's for it, and in each the copies
/// that were set by.
fn folders(p: &Project) -> Vec<PathBuf> {
    let inside = |d: &Path| -> Vec<PathBuf> {
        fs::read_dir(d)
            .into_iter()
            .flatten()
            .flatten()
            .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
            .map(|e| e.path())
            .collect()
    };
    let here = away_dir(&p.root);
    let mut all = vec![dir(&p.root)];
    all.extend(
        inside(&on_this_computer())
            .into_iter()
            .filter(|d| *d == here || Record::read(d).is_some_and(|r| r.is_of(p))),
    );
    let set_by: Vec<PathBuf> = all
        .iter()
        .flat_map(|d| inside(d))
        .filter(|d| {
            d.file_name()
                .is_some_and(|n| n.to_string_lossy().starts_with(LEFT))
        })
        .collect();
    all.extend(set_by);
    all
}

/// Recovered copies worth offering, the oldest first. A copy identical to the
/// saved scene is just deleted. One whose scene no longer exists (moved or
/// deleted since) is offered too, with nothing saved to set beside it:
/// [`to_trash`] puts it somewhere safe.
pub fn pending(p: &Project) -> Vec<Pending> {
    let mut out = Vec::new();
    for base in folders(p) {
        let mut files = Vec::new();
        collect(&base, &mut files);
        files.sort();
        for file in files {
            let Ok(rel) = file.strip_prefix(&base) else {
                continue;
            };
            let scene = p.root.join(rel);
            // A power cut can leave half a letter at the end of a copy. The
            // rest of it is still worth having.
            let Ok(text) = fs::read(&file).map(|b| String::from_utf8_lossy(&b).into_owned()) else {
                continue;
            };
            let scenes = || p.nodes.iter().filter(|n| n.kind == Kind::Scene);
            let node = scenes()
                .find(|n| n.path == scene)
                .or_else(|| scenes().find(|n| names::same_file(&n.path, &scene)));
            let when = fs::metadata(&file).and_then(|m| m.modified()).ok();
            let Some(node) = node else {
                out.push(orphan(scene, file, text, when));
                continue;
            };
            if text == node.file_text() {
                let _ = fs::remove_file(&file);
                tidy(&file);
                continue;
            }
            let (_, body) = project::split_frontmatter(&text);
            out.push(Pending {
                scene: node.path.clone(),
                title: node.title.clone(),
                when,
                file,
                saved_words: node.words(),
                recovered_words: crate::notes::count_words(&body),
                text,
            });
        }
    }
    out.sort_by_key(|it| it.when);
    out
}

/// A copy whose scene is gone: titled from its own front matter, or its name.
fn orphan(scene: PathBuf, file: PathBuf, text: String, when: Option<SystemTime>) -> Pending {
    let (front, body) = project::split_frontmatter(&text);
    let title = front
        .as_deref()
        .and_then(|f| project::front_scalar(f, "title"))
        .filter(|t| !t.trim().is_empty())
        .unwrap_or_else(|| {
            let stem = scene
                .file_stem()
                .map(|s| s.to_string_lossy().to_string())
                .unwrap_or_default();
            stem.trim_start_matches(|c: char| c.is_ascii_digit() || c == '-')
                .replace('-', " ")
        });
    Pending {
        scene,
        title,
        when,
        file,
        saved_words: 0,
        recovered_words: crate::notes::count_words(&body),
        text,
    }
}

/// Keep the words of a copy in the Trash: one whose scene is gone, or one the
/// saved version was chosen over. A new file, named for the scene with
/// "recovered" on it, never over anything already there. Restoring it from
/// the Trash puts it where the scene was. The recovery copy goes once the
/// words are safely written. Returns the new file.
pub fn to_trash(root: &Path, item: &Pending) -> Result<PathBuf> {
    use std::io::Write;
    let trash = project::own_dir(root, "trash")?;
    let stem = item
        .scene
        .file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| "scene".into());
    let stamp = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let mut n = 1;
    let (target, mut f) = loop {
        let before = match n {
            1 => format!("{stamp}-"),
            n => format!("{stamp}-{n}-"),
        };
        let made = names::squeezed(&before, &format!("{stem}-recovered.md"), |name| {
            let target = trash.join(name);
            fs::File::create_new(&target).map(|f| (target, f))
        });
        match made {
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => n += 1,
            made => break made.with_context(|| format!("writing in {}", trash.display()))?,
        }
    };
    if let Err(e) = f
        .write_all(item.text.as_bytes())
        .and_then(|_| crate::atomic::flush(&f))
    {
        drop(f);
        let _ = fs::remove_file(&target);
        return Err(e).with_context(|| format!("writing {}", target.display()));
    }
    project::note_trash_origin(root, &target, &item.scene);
    let _ = fs::remove_file(&item.file);
    tidy(&item.file);
    Ok(target)
}

/// Every copy under `dir`, but not the ones set by: they have a place of
/// their own in [`folders`].
fn collect(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(rd) = fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let path = e.path();
        if e.file_type().is_ok_and(|t| t.is_dir()) {
            if !e.file_name().to_string_lossy().starts_with(LEFT) {
                collect(&path, out);
            }
        } else if path.extension().and_then(|s| s.to_str()) == Some("md") {
            out.push(path);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Where a scene's copy is in the book.
    fn copy_of(root: &Path, scene: &Path) -> PathBuf {
        dir(root).join(scene.strip_prefix(root).unwrap())
    }

    /// Kept by a desk of its own, as after a restart.
    fn keep(root: &Path, scene: &Path, text: &str) -> Result<Keeper> {
        let mut k = Keeper::default();
        k.keep_text(root, scene, text, Looks::new)?;
        Ok(k)
    }

    /// Another program can give a scene any name the disk takes.
    #[test]
    fn words_kept_for_a_scene_with_the_longest_name_reach_the_trash() {
        let root = book("longest");
        let scene = root.join(format!("manuscript/01-{}.md", "é".repeat(124) + "e"));
        keep(&root, &scene, "typed, not saved yet").unwrap();
        let item = pending(&Project::load(&root).unwrap()).remove(0);
        let went = to_trash(&root, &item).unwrap();
        assert_eq!(fs::read_to_string(&went).unwrap(), "typed, not saved yet");
        assert_eq!(project::trashed_from(&root, &went), Some(scene));
    }

    /// A scene that only its writer may read stays that way in every copy.
    #[cfg(unix)]
    #[test]
    fn a_recovery_copy_of_a_private_scene_is_private() {
        use std::os::unix::fs::PermissionsExt;
        let root = book("private");
        let scene = root.join("manuscript/01-Act-One/01-Gravel.md");
        for want in [0o600, 0o640, 0o644] {
            fs::set_permissions(&scene, fs::Permissions::from_mode(want)).unwrap();
            let mut k = keep(&root, &scene, "typed, not saved yet").unwrap();
            let kept = copy_of(&root, &scene);
            let mode = fs::metadata(&kept).unwrap().permissions().mode() & 0o777;
            assert_eq!(mode, want, "as open as the scene");
            k.clear(&scene);
        }
    }

    fn book(tag: &str) -> PathBuf {
        let d =
            std::env::temp_dir().join(format!("grimoire-recovery-{tag}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(d.join("manuscript/01-Act-One")).unwrap();
        fs::write(
            d.join("manuscript/01-Act-One/01-Gravel.md"),
            "---\ntitle: Gravel\n---\n\nThe lot was empty.\n",
        )
        .unwrap();
        d
    }

    #[test]
    fn a_kept_copy_that_differs_is_offered_and_an_identical_one_is_dropped() {
        let d = book("offer");
        let p = Project::load(&d).unwrap();
        let scene = d.join("manuscript/01-Act-One/01-Gravel.md");

        let mut desk = keep(
            &d,
            &scene,
            "---\ntitle: Gravel\n---\n\nThe lot was empty except for the truck.\n",
        )
        .unwrap();
        let found = pending(&p);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].title, "Gravel");
        assert_eq!((found[0].saved_words, found[0].recovered_words), (4, 8));

        // Saved for real: the kept copy now matches and quietly goes away.
        let i = p.nodes.iter().position(|n| n.path == scene).unwrap();
        assert_eq!(desk.keep(&p, i).unwrap(), Place::Book);
        assert!(pending(&p).is_empty());
        assert!(!copy_of(&d, &scene).exists());
        fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn words_whose_scene_is_gone_are_offered_and_kept_in_the_trash() {
        let d = book("rv-orphan");
        let gone = d.join("manuscript/01-Act-One/02-Rain.md");
        let text = "---\ntitle: \"Rain, at Last\"\n---\n\nAda Quill ran for the bus.\n";
        keep(&d, &gone, text).unwrap();
        let p = Project::load(&d).unwrap();
        let found = pending(&p);
        assert_eq!(found.len(), 1, "an orphan is still offered");
        let o = &found[0];
        assert_eq!(o.scene, gone);
        assert_eq!(o.title, "Rain, at Last");
        assert_eq!((o.saved_words, o.recovered_words), (0, 6));

        // Something already wears the name it would take: never written over.
        let trash = project::trash_dir(&d);
        let first = to_trash(&d, o).unwrap();
        assert!(first.starts_with(&trash), "{}", first.display());
        let name = first.file_name().unwrap().to_string_lossy().to_string();
        assert!(
            name.contains("02-Rain") && name.contains("recovered"),
            "{name}"
        );
        assert_eq!(fs::read_to_string(&first).unwrap(), text);
        assert!(!o.file.exists(), "the recovery copy is done with");
        assert!(pending(&p).is_empty());

        keep(&d, &gone, "---\ntitle: Rain\n---\n\nA second try.\n").unwrap();
        let again = pending(&p);
        let second = to_trash(&d, &again[0]).unwrap();
        assert_ne!(first, second);
        assert_eq!(fs::read_to_string(&first).unwrap(), text, "untouched");
        assert!(
            fs::read_to_string(&second)
                .unwrap()
                .contains("A second try.")
        );
        // And restoring it from the Trash puts it where the scene was.
        let back = project::restore(&d, &first).unwrap();
        assert_eq!(back, gone);
        fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn a_scene_outside_the_book_never_touches_anything() {
        let d = book("rv-outside");
        let elsewhere = std::env::temp_dir().join(format!(
            "grimoire-recovery-rv-elsewhere-{}.md",
            std::process::id()
        ));
        fs::write(&elsewhere, "Ada's own file.").unwrap();
        assert!(keep(&d, &elsewhere, "other words").is_err());
        Keeper::default().clear(&elsewhere);
        assert_eq!(fs::read_to_string(&elsewhere).unwrap(), "Ada's own file.");
        fs::remove_file(&elsewhere).unwrap();
        fs::remove_dir_all(&d).unwrap();
    }

    /// Put off until later, a copy has words of its own: neither a save of
    /// its scene nor another copy may take them.
    #[test]
    fn a_copy_left_for_later_outlives_what_the_next_desk_keeps() {
        let d = book("left");
        let scene = d.join("manuscript/01-Act-One/01-Gravel.md");
        keep(&d, &scene, "left for later").unwrap();

        let mut desk = Keeper::default();
        desk.clear(&scene);
        let texts = |p: &Project| pending(p).into_iter().map(|c| c.text).collect::<Vec<_>>();
        let p = Project::load(&d).unwrap();
        assert_eq!(texts(&p), ["left for later"], "a save took it");

        for words in ["typed today", "typed today, and more"] {
            desk.keep_text(&d, &scene, words, Looks::new).unwrap();
            let mut all = texts(&p);
            all.sort();
            assert_eq!(all, ["left for later", words], "each once");
        }
        desk.clear(&scene);
        assert_eq!(texts(&p), ["left for later"], "only its own copy goes");

        // Restored and saved: now it may go, and nothing stays behind.
        let item = pending(&p).remove(0);
        let mut desk = Keeper::default();
        desk.took(&item);
        desk.clear(&scene);
        assert!(texts(&p).is_empty());
        let left = fs::read_dir(dir(&d)).unwrap().count();
        assert_eq!(left, 0, "no empty folders are left");
        fs::remove_dir_all(&d).unwrap();
    }

    /// A power cut can leave half a letter at the end of a copy.
    #[test]
    fn a_copy_that_ends_in_half_a_letter_is_still_offered() {
        let d = book("half");
        let scene = d.join("manuscript/01-Act-One/01-Gravel.md");
        let copy = copy_of(&d, &scene);
        fs::create_dir_all(copy.parent().unwrap()).unwrap();
        fs::write(&copy, b"The last thing she wrote was caf\xc3").unwrap();
        let found = pending(&Project::load(&d).unwrap());
        assert_eq!(found.len(), 1);
        assert!(
            found[0]
                .text
                .starts_with("The last thing she wrote was caf")
        );
        fs::remove_dir_all(&d).unwrap();
    }

    /// Its drive was pulled out: the words wait on this computer, and are
    /// offered when the book is opened again, there or in another place.
    #[test]
    fn a_book_out_of_reach_keeps_its_words_on_this_computer() {
        let long = "She drove all night, and the road drove with her. ".repeat(20);
        for elsewhere in [false, true] {
            let d = book(if elsewhere { "moved" } else { "unplugged" });
            let scene = d.join("manuscript/01-Act-One/01-Gravel.md");
            fs::write(&scene, &long).unwrap();
            let mut p = Project::load(&d).unwrap();
            let i = p.nodes.iter().position(|n| n.path == scene).unwrap();
            p.nodes[i].body = format!("{long}And then it was morning.\n");

            let away = d.with_extension("away");
            let _ = fs::remove_dir_all(&away);
            fs::rename(&d, &away).unwrap();
            let mut desk = Keeper::default();
            assert_eq!(desk.keep(&p, i).unwrap(), Place::Computer);
            assert!(!d.exists(), "nothing is made where the book was");

            let now = if elsewhere { away.clone() } else { d.clone() };
            if !elsewhere {
                fs::rename(&away, &d).unwrap();
            }
            let back = Project::load(&now).unwrap();
            let found = pending(&back);
            assert_eq!(found.len(), 1, "elsewhere: {elsewhere}");
            assert_eq!(found[0].title, "Gravel");
            assert!(found[0].scene.starts_with(&now), "{:?}", found[0].scene);
            assert!(found[0].text.contains("And then it was morning."));

            // Another book that merely has a scene of that name isn't it.
            let other = book("another");
            assert!(pending(&Project::load(&other).unwrap()).is_empty());
            fs::remove_dir_all(&other).unwrap();

            let went = to_trash(&now, &found[0]).unwrap();
            assert!(went.starts_with(project::trash_dir(&now)));
            assert!(pending(&back).is_empty());
            // (Windows keeps a folder for as long as another test looks into it.)
            #[cfg(unix)]
            assert!(!away_dir(&d).exists(), "nothing stays on this computer");
            fs::remove_dir_all(&now).unwrap();
        }
    }

    /// A scene that moved takes its copy along: saved at its new place, the
    /// copy made under the old name is out of date.
    #[test]
    fn a_copy_goes_with_a_scene_that_moved() {
        let d = book("moved-scene");
        let scene = d.join("manuscript/01-Act-One/01-Gravel.md");
        let to = d.join("manuscript/01-Act-One/02-Gravel.md");
        let mut desk = keep(&d, &scene, "not saved yet").unwrap();
        desk.follow(|p| (p == scene).then(|| to.clone()));
        desk.clear(&scene);
        assert!(copy_of(&d, &scene).exists(), "that's another scene now");
        desk.clear(&to);
        assert!(!copy_of(&d, &scene).exists());
        fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn clearing_removes_the_copy() {
        let d = book("clear");
        let scene = d.join("manuscript/01-Act-One/01-Gravel.md");
        let mut k = keep(&d, &scene, "anything").unwrap();
        assert!(copy_of(&d, &scene).exists());
        k.clear(&scene);
        assert!(!copy_of(&d, &scene).exists());
        fs::remove_dir_all(&d).unwrap();
    }
}
