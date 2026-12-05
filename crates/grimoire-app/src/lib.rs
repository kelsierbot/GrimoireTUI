//! What a front end asks for, in the shapes a front end wants.
//!
//! The terminal app drives `grimoire-core` directly, holding a whole `Project`
//! in memory for as long as the session lasts. A phone can't work that way: it
//! gets backgrounded mid-sentence, and every screen is a separate ask. So this
//! layer turns the book into small, serialisable answers — a shelf of books, an
//! outline, one scene's text — and takes each save on its own, guarded against
//! the copy on another device having moved on ([`grimoire_core::sync`]).
//!
//! Nothing here knows about Tauri, Android, or a window. That keeps it testable
//! on a laptop, which is where these tests run.

use anyhow::{Context, Result};
use grimoire_core::project::{Kind, Project};
use grimoire_core::search;
use grimoire_core::sync::{self, Fingerprint, SaveOutcome};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

/// One book on the shelf.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Book {
    pub title: String,
    pub path: PathBuf,
    /// What the shelf shows beside the title, so a book reads as a body of
    /// work rather than a folder name.
    pub words: usize,
    pub scenes: usize,
    #[serde(default)]
    pub conflict_copies: usize,
}

/// A scene as the outline lists it: enough to show a row and open it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Row {
    pub title: String,
    /// "Act One › Chapter One" — where this scene sits in the book.
    pub place: String,
    pub path: PathBuf,
    pub words: usize,
    /// A version parked by a guarded save. It is a real scene and stays
    /// visible — nothing is hidden from a writer — but the outline says so,
    /// because two rows with the same name and different words is the one
    /// thing guaranteed to get the wrong one edited. (It got me, testing.)
    pub conflict_copy: bool,
    /// Whose copy: "Dropbox copy", "pCloud copy", "parked copy" (Grimoire's
    /// own). The row's chip says it, so the writer knows which app kept it.
    #[serde(default)]
    pub copy_source: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Outline {
    pub title: String,
    pub words: usize,
    pub scenes: Vec<Row>,
}

/// A scene opened for editing. `text` is the prose alone: a writer on a phone
/// should never be able to tap into the frontmatter and type through their own
/// `title:` line, which is exactly what happened the first time this ran on a
/// device. The frontmatter rides along untouched and is put back on save.
///
/// `seen` is what the whole file looked like when it was read; hand it back
/// when saving and nothing written elsewhere can be lost.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Scene {
    pub path: PathBuf,
    pub title: String,
    pub text: String,
    /// The scene's own notes — title, pov, status, synopsis — kept aside.
    pub front: Option<String>,
    pub seen: Stamp,
}

/// A [`Fingerprint`] in a form that survives a trip through JSON.
///
/// The hash travels as hex, not as a number. A front end in JavaScript holds
/// every number as a double, so a 64-bit hash would come back subtly changed —
/// and a stamp that no longer matches itself makes the first save of every
/// scene look like a conflict. (It did, on the first Android build.)
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Stamp {
    pub len: u64,
    pub hash: String,
    /// False when the scene had no file yet, so an existing file is a surprise.
    pub existed: bool,
}

impl Stamp {
    fn of(fp: Option<Fingerprint>) -> Stamp {
        match fp {
            Some(f) => Stamp {
                len: f.len,
                hash: format!("{:016x}", f.hash),
                existed: true,
            },
            None => Stamp {
                len: 0,
                hash: String::new(),
                existed: false,
            },
        }
    }

    fn fingerprint(&self) -> Option<Fingerprint> {
        if !self.existed {
            return None;
        }
        u64::from_str_radix(&self.hash, 16)
            .ok()
            .map(|hash| Fingerprint {
                len: self.len,
                hash,
            })
    }
}

/// The answer to a save, in the terms the writer cares about.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "result", rename_all = "snake_case")]
pub enum Saved {
    /// On disk. `seen` replaces the old stamp for the next save.
    Ok { seen: Stamp, words: usize },
    /// Another device wrote this scene first. Nothing was overwritten; both
    /// versions are here, and `kept` is where this device's words were parked
    /// so they cannot be lost while the writer decides.
    Conflict { theirs: String, kept: PathBuf },
}

/// Every book directly under `base` — a folder is a book when it has the
/// `novel.toml` that `Project::scaffold` writes.
pub fn books(base: &Path) -> Vec<Book> {
    let mut out = Vec::new();
    let Ok(entries) = fs::read_dir(base) else {
        return out;
    };
    for entry in entries.flatten() {
        if !entry.file_type().is_ok_and(|kind| kind.is_dir()) {
            continue;
        }
        let dir = entry.path();
        if !dir.join("novel.toml").is_file() {
            continue;
        }
        let loaded = Project::load(&dir).ok();
        let title = loaded
            .as_ref()
            .map(|p| p.meta.title.clone())
            .filter(|t| !t.is_empty())
            .unwrap_or_else(|| {
                dir.file_name()
                    .map(|n| n.to_string_lossy().to_string())
                    .unwrap_or_default()
            });
        let (words, scenes, conflict_copies) = match loaded {
            Some(p) => {
                let live: Vec<_> = (0..p.nodes.len())
                    .filter(|&i| {
                        p.nodes[i].kind == Kind::Scene && p.nodes[i].in_manuscript && !p.in_trash(i)
                    })
                    .collect();
                {
                    let copies = live.iter().filter(|&&i| p.nodes[i].parked).count();
                    (p.total_words(), live.len() - copies, copies)
                }
            }
            None => (0, 0, 0),
        };
        out.push(Book {
            title,
            path: dir,
            words,
            scenes,
            conflict_copies,
        });
    }
    out.sort_by_key(|a| a.title.to_lowercase());
    out
}

/// Start a new book under `base`, named for its folder.
pub fn create_book(base: &Path, name: &str) -> Result<Book> {
    let title = name.trim();
    anyhow::ensure!(!title.is_empty(), "enter a book title");
    let folder = grimoire_core::names::stem(title).replace('-', " ");
    let dir = base.join(folder);
    fs::create_dir_all(base)?;
    fs::create_dir(&dir)
        .with_context(|| format!("creating {}: choose an unused book name", dir.display()))?;
    grimoire_core::project::scaffold_with(
        &dir,
        Some(title),
        &grimoire_core::project::Shape::novel(),
    )?;
    books(base)
        .into_iter()
        .find(|b| b.path == dir)
        .context("new book did not appear on the shelf")
}

/// Every manuscript scene in book order, with where it sits and how long it is.
pub fn outline(book: &Path) -> Result<Outline> {
    // A desktop move cut short can leave a scene under a hidden name.
    grimoire_core::project::restore_stranded(book);
    let p = Project::load(book).with_context(|| format!("opening {}", book.display()))?;
    let parents = p.parents();
    let mut scenes = Vec::new();
    let words = p.total_words();
    for (i, n) in p.nodes.iter().enumerate() {
        if n.kind != Kind::Scene || !n.in_manuscript || p.in_trash(i) {
            continue;
        }
        // A conflict copy is shown, never counted: it's a second version of
        // a scene, not more book.
        scenes.push(Row {
            title: n.title.clone(),
            place: place_above(&p, &parents, i),
            path: n.path.clone(),
            words: n.words(),
            conflict_copy: n.parked,
            copy_source: n.copy_of.as_ref().map(|c| c.source.label().to_string()),
        });
    }
    Ok(Outline {
        title: p.meta.title.clone(),
        words,
        scenes,
    })
}

/// "Act One › Chapter One" — `place_of` includes the scene itself, which the
/// row already shows, so the last step is dropped.
fn place_above(p: &Project, parents: &[Option<usize>], idx: usize) -> String {
    let full = search::place_of(p, parents, idx);
    match full.rsplit_once(" › ") {
        Some((above, _scene)) => above.to_string(),
        None => String::new(),
    }
}

/// Open one scene for editing: prose in `text`, frontmatter set aside.
pub fn read_scene(path: &Path) -> Result<Scene> {
    // One read: the text shown and the stamp that guards the next save are
    // the same version. Two reads could take the text from one version and
    // the stamp from the next, and the save would then pass over it.
    let bytes = fs::read(path).with_context(|| format!("reading {}", path.display()))?;
    let seen = Stamp::of(Some(Fingerprint::of_bytes(&bytes)));
    let raw = String::from_utf8(bytes).with_context(|| format!("reading {}", path.display()))?;
    let (front, body) = grimoire_core::project::split_frontmatter(&raw);
    let title = front.as_deref().and_then(front_title).unwrap_or_else(|| {
        path.file_stem()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_default()
    });
    Ok(Scene {
        path: path.to_path_buf(),
        title,
        text: body,
        front,
        seen,
    })
}

/// `title: "Scene One"` out of the frontmatter, so the bar shows the scene's
/// name rather than its file name.
fn front_title(front: &str) -> Option<String> {
    front
        .lines()
        .find_map(|l| {
            let (k, v) = l.split_once(':')?;
            (k.trim() == "title").then(|| v.trim().trim_matches('"').to_string())
        })
        .filter(|t| !t.is_empty())
}

/// Prose plus the frontmatter it came with, in the same shape the terminal app
/// writes (see `Node::file_text`), so a scene edited on either one reads
/// identically on the other.
fn whole_file(front: Option<&str>, body: &str) -> String {
    let mut out = String::new();
    if let Some(f) = front {
        out.push_str("---\n");
        out.push_str(f);
        if !f.ends_with('\n') {
            out.push('\n');
        }
        out.push_str("---\n\n");
    }
    out.push_str(body);
    if !out.ends_with('\n') {
        out.push('\n');
    }
    out
}

/// Save one scene. If the file changed since it was read, nothing is
/// overwritten: this device's text is written beside it as a conflict copy and
/// both versions come back for the writer to settle.
pub fn save_scene(path: &Path, text: &str, front: Option<&str>, seen: &Stamp) -> Result<Saved> {
    let whole = whole_file(front, text);
    match sync::save_guarded(path, &whole, seen.fingerprint())? {
        SaveOutcome::Written => {
            #[cfg(test)]
            tests::after_write(path);
            Ok(Saved::Ok {
                // What this device wrote — never a fresh read, which could be
                // the desktop's words landing a moment later. Stamped with
                // those, the next save here would pass over them.
                seen: Stamp::of(Some(Fingerprint::of(&whole))),
                words: grimoire_core::notes::count_words(text),
            })
        }
        SaveOutcome::Conflict { on_disk } => {
            let kept = sync::write_conflict_copy(path, &whole)?;
            // the writer is comparing two versions of their prose, so show
            // prose: frontmatter in that panel is noise they cannot act on
            let (_front, theirs) = grimoire_core::project::split_frontmatter(&on_disk);
            Ok(Saved::Conflict { theirs, kept })
        }
    }
}

/// Accept the exact version compared on the phone.
pub fn save_compared_scene(
    book: &Path,
    path: &Path,
    text: &str,
    front: Option<&str>,
    seen: &Stamp,
) -> Result<Saved> {
    let current = fs::read_to_string(path)?;
    if Some(Fingerprint::of(&current)) == seen.fingerprint() {
        grimoire_core::history::snapshot(book, path, &current, None)?;
    } else {
        let kept = sync::write_conflict_copy(path, &whole_file(front, text))?;
        return Ok(Saved::Conflict {
            theirs: grimoire_core::project::split_frontmatter(&current).1,
            kept,
        });
    }
    save_scene(path, text, front, seen)
}

/// Throw away a parked version once the writer has settled the conflict —
/// either because they took this device's words into the scene (so the copy is
/// now a duplicate that would sit in the outline pretending to be a lost
/// draft), or because they chose the other device and said to discard these.
///
/// It refuses anything that is not a conflict copy — Grimoire's own or a
/// sync app's — so a bug in a front end can never ask it to remove a scene.
/// Nothing is deleted: the copy goes to the book's trash.
pub fn drop_conflict_copy(path: &Path) -> Result<()> {
    sync::drop_conflict_copy(path).map(|_| ())
}

/// Where the writer stopped, ready for the one button that matters on a
/// shelf: the scene, where it sits in the book, and whose hands were last on
/// it. The phone and the desktop write the same `resume.md`, so picking up a
/// sentence on the sofa needs no thinking about which file that was.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Resuming {
    pub book: PathBuf,
    pub book_title: String,
    pub path: PathBuf,
    pub title: String,
    pub place: String,
    pub paragraph: usize,
    pub line: usize,
    pub column: usize,
    pub machine: String,
    /// Already a phrase, not a timestamp: "Thursday 18 September, 11:47 am".
    pub when: String,
}

/// The most recent stopping point across every book on the shelf. `None` when
/// nothing has been written yet, or when the scene it names has since gone —
/// a button that opens nothing is worse than no button.
/// Resolve one book directly under the selected shelf.
pub fn shelf_book(base: &Path, book: &Path) -> Result<PathBuf> {
    let base = base.canonicalize()?;
    let book = book.canonicalize()?;
    anyhow::ensure!(
        book.parent() == Some(base.as_path()) && book.join("novel.toml").is_file(),
        "book is outside the selected shelf"
    );
    Ok(book)
}

/// Read and write only scenes offered in this book's outline.
pub fn checked_scene(book: &Path, scene: &Path) -> Result<Row> {
    let root = book.canonicalize()?;
    let path = scene.canonicalize()?;
    let relative = path
        .strip_prefix(&root)
        .context("scene is outside the selected book")?;
    let shelf_path = book.join(relative);
    outline(book)?
        .scenes
        .into_iter()
        .find(|r| r.path == shelf_path)
        .context("scene is missing from this book's outline")
}

pub fn resuming(base: &Path) -> Option<Resuming> {
    let mut best: Option<(chrono::DateTime<chrono::Local>, Resuming)> = None;
    for book in books(base) {
        let Some(r) = grimoire_core::resume::read(&book.path) else {
            continue;
        };
        // Found even if a Mac spelled an accent in its folder names the
        // other way (see `names::resolve`).
        let Some(scene) = grimoire_core::names::resolve(&book.path.join(&r.scene)) else {
            continue;
        };
        let Ok(row) = checked_scene(&book.path, &scene) else {
            continue;
        };
        let here = Resuming {
            book: book.path.clone(),
            book_title: book.title.clone(),
            title: row.title,
            place: row.place,
            path: row.path,
            paragraph: r.line.saturating_add(1),
            line: r.line,
            column: r.column,
            machine: r.machine.clone(),
            when: r.when.format("%A %-d %B, %-I:%M %P").to_string(),
        };
        if best.as_ref().is_none_or(|(w, _)| r.when > *w) {
            best = Some((r.when, here));
        }
    }
    best.map(|(_, r)| r)
}

/// Remember this scene as the place to pick up. Called when a scene is saved,
/// so the desktop's shelf offers the paragraph the phone was just in.
pub fn mark_place(book: &Path, scene: &Path, line: usize) -> Result<()> {
    mark_position(book, scene, line, 0)
}

pub fn mark_position(book: &Path, scene: &Path, line: usize, column: usize) -> Result<()> {
    let p = Project::load(book)?;
    let row = checked_scene(book, scene)?;
    let r = grimoire_core::resume::Resume {
        scene: grimoire_core::resume::relative(book, &row.path),
        line,
        column,
        machine: grimoire_core::resume::machine_name(),
        when: chrono::Local::now(),
    };
    grimoire_core::resume::write(book, &r, &p.meta.title, &row.place)
}

/// Where the books live.
///
/// A phone app that owns one private folder is the easy answer, and it was the
/// right first answer: no permissions, nothing to explain. But a manuscript
/// that only exists inside one app is a manuscript with no way home. So the
/// shelf is a setting — point it at a folder in an Obsidian vault, a pCloud
/// folder, anywhere something else already syncs, and Grimoire will work there
/// instead. Everything above this line already assumes files can change
/// underneath it, which is exactly what a synced folder does.
pub mod shelf {
    use super::*;

    /// Remembered in the front end's config directory, not in the books: a
    /// shelf that pointed at itself would be lost the moment it moved.
    #[derive(Debug, Clone, Serialize, Deserialize)]
    struct Saved {
        root: PathBuf,
    }

    fn settings(config: &Path) -> PathBuf {
        config.join("shelf.json")
    }

    /// The chosen shelf, or `fallback` when the writer has never chosen one —
    /// or when what they chose has since gone (an unplugged drive, a vault
    /// folder deleted on the desktop). A missing shelf must not be a dead app.
    pub fn root(config: &Path, fallback: &Path) -> PathBuf {
        let chosen = fs::read_to_string(settings(config))
            .ok()
            .and_then(|t| serde_json::from_str::<Saved>(&t).ok())
            .map(|s| s.root);
        match chosen {
            Some(dir) if dir.is_dir() => dir,
            _ => fallback.to_path_buf(),
        }
    }

    /// Choose a shelf. The folder is made if it does not exist and checked by
    /// actually writing to it: on Android a path can look perfectly ordinary
    /// and still be refused, and finding that out at the first save would mean
    /// finding it out with a paragraph in hand.
    pub fn choose(config: &Path, dir: &Path) -> Result<PathBuf> {
        fs::create_dir_all(dir).with_context(|| format!("making {}", dir.display()))?;
        let probe = dir.join(".grimoire-write-test");
        fs::write(&probe, b"grimoire")
            .with_context(|| format!("{} cannot be written to", dir.display()))?;
        let _ = fs::remove_file(&probe);

        fs::create_dir_all(config)?;
        let text = serde_json::to_string_pretty(&Saved {
            root: dir.to_path_buf(),
        })?;
        grimoire_core::project::write_atomic(&settings(config), &text)?;
        Ok(dir.to_path_buf())
    }

    /// One row in the folder picker.
    #[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
    pub struct Folder {
        pub name: String,
        pub path: PathBuf,
        /// Books already sitting in it, so a folder that holds work says so
        /// before it is chosen.
        pub books: usize,
        /// An Obsidian vault. Worth naming out loud: it is the folder most
        /// likely to be the right answer, and the one whose contents another
        /// app is also writing.
        pub vault: bool,
    }

    /// The folders inside `dir`, for browsing. Hidden folders are left out —
    /// they are never where a writer keeps a novel — but they are read for
    /// what they say about their parent.
    pub fn folders(dir: &Path) -> Result<Vec<Folder>> {
        let mut out = Vec::new();
        let entries = fs::read_dir(dir).with_context(|| format!("reading {}", dir.display()))?;
        for entry in entries.flatten() {
            let path = entry.path();
            if !path.is_dir() {
                continue;
            }
            let name = entry.file_name().to_string_lossy().to_string();
            if name.starts_with('.') {
                continue;
            }
            out.push(describe(&path, name));
        }
        out.sort_by_key(|a| a.name.to_lowercase());
        Ok(out)
    }

    fn describe(path: &Path, name: String) -> Folder {
        Folder {
            books: books(path).len(),
            vault: path.join(".obsidian").is_dir(),
            name,
            path: path.to_path_buf(),
        }
    }

    /// Somewhere to start browsing: the places a writer's folders actually
    /// live on this device, each under the name they would use for it, and
    /// skipping any that are not there.
    pub fn places(roots: &[(PathBuf, String)]) -> Vec<Folder> {
        roots
            .iter()
            .filter(|(p, _)| p.is_dir())
            .map(|(p, name)| describe(p, name.clone()))
            .collect()
    }

    /// Take the books with you when the shelf moves. Anything that is not a
    /// book is left alone: the new folder may be someone else's vault, full of
    /// notes that are none of Grimoire's business.
    pub fn move_books(from: &Path, to: &Path) -> Result<usize> {
        fs::create_dir_all(to)?;
        let to = fs::canonicalize(to)?;
        let from = fs::canonicalize(from)?;
        if from == to {
            return Ok(0);
        }
        let books = books(&from);
        let mut pending = Vec::new();
        // Check the whole batch before moving the first book.
        for book in &books {
            if to.starts_with(fs::canonicalize(&book.path)?) {
                anyhow::bail!("choose a shelf outside {}", book.path.display());
            }
            let target = to.join(book.path.file_name().context("missing book name")?);
            if target.symlink_metadata().is_ok() {
                if fs::read(receipt(&target)?).ok() == Some(serde_json::to_vec(&book.path)?)
                    && same_tree(&book.path, &target)?
                {
                    continue;
                }
                anyhow::bail!(
                    "{} already exists. Choose another shelf or move that folder aside.",
                    target.display()
                );
            }
            pending.push((&book.path, target));
        }
        for (source, target) in pending {
            match grimoire_core::atomic::publish_new(source, &target) {
                Ok(()) => {}
                Err(e) if e.kind() == std::io::ErrorKind::CrossesDevices => {
                    move_by_copy(source, &target)?;
                }
                Err(e) => return Err(e).with_context(|| format!("moving {}", source.display())),
            }
        }
        Ok(books.len())
    }

    fn receipt(target: &Path) -> Result<PathBuf> {
        Ok(target
            .parent()
            .context("missing shelf")?
            .join(".grimoire-transfers")
            .join(target.file_name().context("missing book name")?))
    }

    // Compare each file in bounded chunks. A folder with extra files, or a
    // linked entry, cannot stand in for an earlier completed transfer.
    fn same_tree(a: &Path, b: &Path) -> Result<bool> {
        use std::io::{BufRead, BufReader};
        let left = fs::symlink_metadata(a)?;
        let right = fs::symlink_metadata(b)?;
        if left.file_type() != right.file_type() {
            return Ok(false);
        }
        if left.is_dir() {
            let names = |p: &Path| {
                fs::read_dir(p)?
                    .map(|e| e.map(|e| e.file_name()))
                    .collect::<std::io::Result<std::collections::BTreeSet<_>>>()
            };
            let children = names(a)?;
            if children != names(b)? {
                return Ok(false);
            }
            for child in children {
                if !same_tree(&a.join(&child), &b.join(&child))? {
                    return Ok(false);
                }
            }
            return Ok(true);
        }
        if !left.is_file() || left.len() != right.len() {
            return Ok(false);
        }
        let (mut a, mut b) = (
            BufReader::new(fs::File::open(a)?),
            BufReader::new(fs::File::open(b)?),
        );
        loop {
            let (x, y) = (a.fill_buf()?, b.fill_buf()?);
            let n = x.len().min(y.len());
            if n == 0 {
                return Ok(x.is_empty() && y.is_empty());
            }
            if x[..n] != y[..n] {
                return Ok(false);
            }
            a.consume(n);
            b.consume(n);
        }
    }

    /// On another volume there is no atomic copy-and-remove. Keep the original.
    pub(crate) fn move_by_copy(from: &Path, to: &Path) -> Result<()> {
        let parent = to.parent().context("missing destination folder")?;
        fs::create_dir_all(parent)?;
        if fs::canonicalize(parent)?.starts_with(fs::canonicalize(from)?) {
            anyhow::bail!("choose a destination outside the book");
        }
        let staging = grimoire_core::atomic::temp_path(to);
        // Never remove another transfer's staging area.
        fs::create_dir(&staging).context("starting the book copy")?;
        let result = (|| {
            copy_dir(from, &staging)?;
            // Refresh the snapshot if sync delivered new words during the first pass.
            copy_dir(from, &staging)?;
            if to.symlink_metadata().is_ok() {
                anyhow::bail!("{} is already in use", to.display());
            }
            anyhow::ensure!(
                same_tree(from, &staging)?,
                "{} changed during the copy. Retry when syncing finishes.",
                from.display()
            );
            let record = receipt(to)?;
            fs::create_dir_all(record.parent().context("missing transfer folder")?)?;
            grimoire_core::atomic::write(&record, &serde_json::to_vec(&from.canonicalize()?)?)?;
            grimoire_core::atomic::publish_new(&staging, to).context("finishing the book copy")
        })();
        if result.is_err() {
            let _ = fs::remove_dir_all(&staging);
        }
        result
    }

    fn copy_dir(from: &Path, to: &Path) -> Result<()> {
        for entry in fs::read_dir(from)? {
            let entry = entry?;
            let path = entry.path();
            let target = to.join(entry.file_name());
            let kind = entry.file_type()?;
            if kind.is_dir() {
                fs::create_dir_all(&target)?;
                copy_dir(&path, &target)?;
            } else if kind.is_file() {
                // A second pass can encounter a read-only file from the first pass.
                if target.is_file() && same_tree(&path, &target)? {
                    continue;
                }
                let mut options = fs::OpenOptions::new();
                options.write(true).create(true).truncate(false);
                #[cfg(unix)]
                {
                    use std::os::unix::fs::OpenOptionsExt;
                    options.mode(0o600);
                }
                // Windows needs a writable handle to flush the copy. Keep it open
                // before fs::copy applies the source file's permissions.
                let destination = options.open(&target)?;
                fs::copy(&path, &target)?;
                destination.sync_all()?;
                #[cfg(test)]
                super::tests::copied(&path);
            } else {
                anyhow::bail!(
                    "{} is a link or special file. The original book is safe.",
                    path.display()
                );
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    type Hook = Box<dyn Fn(&Path)>;

    thread_local! {
        /// Runs right after a save lands, before its stamp is taken: where a
        /// desktop (or a sync client) writing a moment later would fall.
        static AFTER_WRITE: RefCell<Option<Hook>> = RefCell::new(None);
        /// Runs after each file a shelf move copies.
        static COPIED: RefCell<Option<Hook>> = RefCell::new(None);
    }

    pub(super) fn after_write(path: &Path) {
        AFTER_WRITE.with(|h| {
            if let Some(f) = h.borrow().as_ref() {
                f(path)
            }
        });
    }

    pub(super) fn copied(path: &Path) {
        COPIED.with(|h| {
            if let Some(f) = h.borrow().as_ref() {
                f(path)
            }
        });
    }

    #[test]
    fn a_desktop_save_just_after_the_phones_is_never_written_over() {
        let base = shelf("gap");
        let book = create_book(&base, "The Gap").unwrap();
        let scene = outline(&book.path).unwrap().scenes[0].path.clone();
        let s = read_scene(&scene).unwrap();
        let desk = scene.clone();
        AFTER_WRITE.with(|h| {
            *h.borrow_mut() = Some(Box::new(move |_| {
                fs::write(&desk, "---\ntitle: \"Scene One\"\n---\n\ndesktop words\n").unwrap();
            }))
        });
        let first = save_scene(&scene, "phone words\n", s.front.as_deref(), &s.seen).unwrap();
        AFTER_WRITE.with(|h| *h.borrow_mut() = None);
        let Saved::Ok { seen, .. } = first else {
            panic!("the first save goes through: {first:?}")
        };
        let second = save_scene(&scene, "phone words, again\n", s.front.as_deref(), &seen).unwrap();
        assert!(matches!(second, Saved::Conflict { .. }), "{second:?}");
        assert!(
            fs::read_to_string(&scene)
                .unwrap()
                .contains("desktop words"),
            "the desktop's words are still the scene"
        );
        fs::remove_dir_all(&base).unwrap();
    }

    #[test]
    fn a_file_that_changes_or_arrives_while_the_shelf_moves_is_kept() {
        let base = shelf("mid-copy");
        let from = base.join("private");
        let to = base.join("vault");
        let book = create_book(&from, "Moving Day").unwrap();
        let scene = outline(&book.path).unwrap().scenes[0].path.clone();
        let late = book.path.join("manuscript").join("arrived-while-moving.md");
        let (s2, l2) = (scene.clone(), late.clone());
        COPIED.with(|h| {
            *h.borrow_mut() = Some(Box::new(move |p| {
                // The moment the scene is copied, sync brings newer words for
                // it, and a new file lands beside it.
                if p == s2 {
                    fs::write(&s2, "---\ntitle: \"Scene One\"\n---\n\nnewest words\n").unwrap();
                    fs::write(&l2, "arrived mid-copy\n").unwrap();
                }
            }))
        });
        let target = to.join(book.path.file_name().unwrap());
        shelf::move_by_copy(&book.path, &target).unwrap();
        COPIED.with(|h| *h.borrow_mut() = None);
        let rel = scene.strip_prefix(&book.path).unwrap();
        assert!(
            fs::read_to_string(target.join(rel))
                .unwrap()
                .contains("newest words"),
            "the newest words made it across"
        );
        assert_eq!(
            fs::read_to_string(target.join("manuscript/arrived-while-moving.md")).unwrap(),
            "arrived mid-copy\n"
        );

        assert!(
            book.path.exists(),
            "the source stays safe if sync keeps writing"
        );
        fs::remove_dir_all(&base).unwrap();
    }

    #[test]
    fn review_phone_preserves_the_displaced_desktop_text() {
        let base = shelf("conflict-history");
        let book = create_book(&base, "Novel").unwrap();
        let path = outline(&book.path).unwrap().scenes[0].path.clone();
        fs::write(&path, "desktop revision\n").unwrap();
        let shown = read_scene(&path).unwrap();
        save_compared_scene(&book.path, &path, "phone revision", None, &shown.seen).unwrap();
        assert!(
            grimoire_core::history::versions(&book.path, &path)
                .iter()
                .any(|v| v.text == "desktop revision\n")
        );
        fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn review_completed_cross_volume_book_can_resume() {
        let base = shelf("resume-transfer");
        let old = base.join("old");
        let new = base.join("new");
        let from = create_book(&old, "Novel").unwrap().path;
        let to = new.join("Novel");
        shelf::move_by_copy(&from, &to).unwrap();
        assert_eq!(shelf::move_books(&old, &new).unwrap(), 1);
        fs::write(to.join("novel.toml"), "different text").unwrap();
        assert!(shelf::move_books(&old, &new).is_err());
        assert_eq!(
            fs::read_to_string(to.join("novel.toml")).unwrap(),
            "different text"
        );
        fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn review_cross_volume_retains_source() {
        let base = shelf("retain-source");
        let source = create_book(&base.join("old"), "Novel").unwrap().path;
        let dest = base.join("new/Novel");
        shelf::move_by_copy(&source, &dest).unwrap();
        assert!(source.join("novel.toml").is_file());
        assert!(dest.join("novel.toml").is_file());
    }

    #[cfg(unix)]
    #[test]
    fn review_cross_volume_refuses_links_without_touching_targets() {
        let base = shelf("linked-research");
        let source = create_book(&base.join("old"), "Novel").unwrap().path;
        let research = base.join("shared");
        fs::create_dir(&research).unwrap();
        fs::write(research.join("draft.md"), "original").unwrap();
        std::os::unix::fs::symlink(&research, source.join("linked")).unwrap();
        let dest = base.join("new/Novel");
        let result = shelf::move_by_copy(&source, &dest);
        assert!(research.join("draft.md").exists());
        assert!(result.is_err());
        assert!(!dest.exists());
    }

    #[test]
    fn review_shelf_collision_keeps_current_shelf() {
        let base = shelf("partial-destination");
        let from = base.join("old");
        let to = base.join("new");
        create_book(&from, "Novel").unwrap();
        fs::create_dir_all(to.join("Novel")).unwrap();
        fs::write(to.join("Novel/incomplete"), "partial").unwrap();
        assert!(shelf::move_books(&from, &to).is_err());
        assert!(from.join("Novel/novel.toml").is_file());
    }

    #[test]
    fn review_shelf_rejects_nested_destination_before_copy() {
        let base = shelf("nested-destination");
        let from = base.join("old");
        let source = create_book(&from, "Novel").unwrap().path;
        let to = source.join("new");
        assert!(shelf::move_books(&from, &to).is_err());
        assert!(!to.join("Novel").exists());
    }

    fn shelf(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("grimoire-app-{}-{}", tag, std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn review_phone_titles_and_parked_copies_on_shelf() {
        let base = shelf("phone-title-slash");
        let b = create_book(&base, "Series/Book").unwrap();
        assert_eq!(b.path.parent(), Some(base.as_path()));
        assert_eq!(b.title, "Series/Book");
        let scene = outline(&b.path).unwrap().scenes[0].path.clone();
        fs::write(&scene, "two words").unwrap();
        let copy = scene.with_file_name(format!(
            "{} (from Laptop, 2026-12-04).md",
            scene.file_stem().unwrap().to_string_lossy()
        ));
        fs::copy(&scene, copy).unwrap();
        let row = books(&base).remove(0);
        assert_eq!(row.conflict_copies, 1);
        assert_eq!(row.words, 2);
        assert_eq!(row.words, outline(&b.path).unwrap().words);
        fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn a_new_book_appears_on_the_shelf_with_an_outline() {
        let base = shelf("shelf");
        assert!(books(&base).is_empty(), "an empty folder holds no books");

        let book = create_book(&base, "The Crossing").unwrap();
        let shelved = books(&base);
        assert_eq!(shelved.len(), 1);
        assert_eq!(shelved[0].path, book.path);
        assert_eq!(shelved[0].words, 0, "a new book has no words yet");
        assert!(shelved[0].scenes > 0, "but it does have scenes waiting");

        let outline = outline(&book.path).unwrap();
        assert!(
            !outline.scenes.is_empty(),
            "a scaffolded book has scenes to open"
        );
        assert!(outline.scenes.iter().all(|r| r.path.exists()));
        // a fresh book is empty, so every row starts at zero words
        assert_eq!(outline.words, 0);
        fs::remove_dir_all(&base).unwrap();
    }

    #[test]
    fn a_scene_round_trips_and_the_outline_counts_it() {
        let base = shelf("roundtrip");
        let book = create_book(&base, "The Crossing").unwrap();
        let first = outline(&book.path).unwrap().scenes[0].clone();

        let opened = read_scene(&first.path).unwrap();
        assert!(
            !opened.text.contains("title:"),
            "the editor is handed prose, never frontmatter"
        );
        let written = format!(
            "{}They crossed at dawn, and the river said nothing.\n",
            opened.text
        );
        let saved =
            save_scene(&first.path, &written, opened.front.as_deref(), &opened.seen).unwrap();
        let Saved::Ok { seen, words } = saved else {
            panic!("expected a clean save")
        };
        assert_eq!(words, 9);

        assert_eq!(read_scene(&first.path).unwrap().text, written);
        assert_eq!(
            outline(&book.path).unwrap().words,
            9,
            "the outline counts what was written"
        );

        // saving again with the stamp the save handed back still works
        assert!(matches!(
            save_scene(
                &first.path,
                "Second pass.\n",
                opened.front.as_deref(),
                &seen
            )
            .unwrap(),
            Saved::Ok { .. }
        ));
        fs::remove_dir_all(&base).unwrap();
    }

    #[test]
    fn the_phones_words_survive_a_save_from_a_stale_desktop() {
        let base = shelf("conflict");
        let book = create_book(&base, "The Crossing").unwrap();
        let scene = outline(&book.path).unwrap().scenes[0].path.clone();

        // the desktop opened the scene…
        let desktop = read_scene(&scene).unwrap();
        // …the phone saved to the same file…
        fs::write(&scene, "the paragraph written on the sofa\n").unwrap();
        // …and now the desktop saves its own version
        let saved = save_scene(
            &scene,
            "the desktop's version",
            desktop.front.as_deref(),
            &desktop.seen,
        )
        .unwrap();

        let Saved::Conflict { theirs, kept } = saved else {
            panic!("expected a conflict")
        };
        assert_eq!(theirs, "the paragraph written on the sofa\n");
        assert!(
            !theirs.contains("title:"),
            "the other version is shown as prose, not as a file"
        );
        assert_eq!(
            fs::read_to_string(&scene).unwrap(),
            "the paragraph written on the sofa\n",
            "the phone's words stay put"
        );

        // and the outline says which row is the parked version
        let rows = outline(&book.path).unwrap().scenes;
        let parked: Vec<_> = rows.iter().filter(|r| r.conflict_copy).collect();
        assert_eq!(parked.len(), 1, "the copy shows up, marked");
        assert_eq!(parked[0].path, kept);
        // the copy is a whole scene file, not a loose fragment, so it opens in
        // Grimoire like any other scene
        let copy = fs::read_to_string(&kept).unwrap();
        assert!(
            copy.contains("the desktop's version"),
            "the desktop's words are kept, not dropped"
        );
        assert!(
            copy.starts_with("---\n"),
            "and it keeps the scene's frontmatter: {copy}"
        );
        fs::remove_dir_all(&base).unwrap();
    }

    #[test]
    fn a_stamp_survives_the_trip_through_json_a_front_end_makes() {
        let base = shelf("json");
        let book = create_book(&base, "The Crossing").unwrap();
        let scene = outline(&book.path).unwrap().scenes[0].path.clone();
        let opened = read_scene(&scene).unwrap();

        // exactly what Tauri does between Rust and the web view
        let wire = serde_json::to_string(&opened.seen).unwrap();
        let back: Stamp = serde_json::from_str(&wire).unwrap();
        assert_eq!(back, opened.seen, "the stamp must come back identical");

        // and a save with the round-tripped stamp is a save, not a conflict
        assert!(
            matches!(
                save_scene(
                    &scene,
                    "First words on the phone.\n",
                    opened.front.as_deref(),
                    &back
                )
                .unwrap(),
                Saved::Ok { .. }
            ),
            "a scene opened and saved on one device must never look like a conflict"
        );
        fs::remove_dir_all(&base).unwrap();
    }

    #[test]
    fn a_book_without_novel_toml_is_not_a_book() {
        let base = shelf("notabook");
        fs::create_dir_all(base.join("holiday photos")).unwrap();
        fs::write(base.join("holiday photos/beach.md"), "not a manuscript").unwrap();
        assert!(books(&base).is_empty());
        fs::remove_dir_all(&base).unwrap();
    }

    #[test]
    fn a_parked_copy_can_be_dropped_but_a_scene_cannot() {
        let base = shelf("drop");
        let dir = base.join("book");
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("novel.toml"), "title = \"Book\"\n").unwrap();
        let scene = dir.join("01-Scene-One.md");
        let copy = dir.join("01-Scene-One (from sofa, 2026-09-18 11-38).md");
        fs::write(&scene, "the real scene\n").unwrap();
        fs::write(&copy, "what the phone had\n").unwrap();

        drop_conflict_copy(&copy).unwrap();
        assert!(!copy.exists(), "the parked copy is out of the book");
        let trashed: Vec<String> = fs::read_dir(dir.join(".grimoire/trash"))
            .unwrap()
            .flatten()
            // The Trash's own hidden record of where things came from.
            .filter(|e| !e.file_name().to_string_lossy().starts_with('.'))
            .map(|e| fs::read_to_string(e.path()).unwrap())
            .collect();
        assert_eq!(
            trashed,
            ["what the phone had\n"],
            "put away in the trash, never deleted"
        );

        assert!(
            drop_conflict_copy(&scene).is_err(),
            "a scene must never be deletable this way"
        );
        assert!(scene.exists(), "and it is still there");
        fs::remove_dir_all(&base).unwrap();
    }

    #[test]
    fn review_resume_requires_a_scene_in_this_book() {
        let base = shelf("resume-boundary");
        let book = create_book(&base, "First").unwrap();
        let other = create_book(&base, "Second").unwrap();
        let foreign = outline(&other.path).unwrap().scenes[0].path.clone();
        let record = grimoire_core::resume::Resume {
            scene: foreign.to_string_lossy().into_owned(),
            line: 0,
            column: 0,
            machine: "phone".into(),
            when: chrono::Local::now(),
        };
        grimoire_core::resume::write(&book.path, &record, "First", "").unwrap();
        assert!(resuming(&base).is_none());
        assert!(mark_place(&book.path, &foreign, 0).is_err());
        fs::remove_dir_all(base).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn resume_uses_the_shelf_path_and_keeps_the_bookmark_portable() {
        let base = shelf("resume-alias");
        let real = base.join("books");
        let alias = base.join("alias");
        let book = create_book(&real, "Novel").unwrap();
        std::os::unix::fs::symlink(&real, &alias).unwrap();
        let opened = alias.join("Novel");
        let scene = outline(&book.path).unwrap().scenes[0].path.clone();
        mark_position(&opened, &scene, 7, 4).unwrap();
        assert_eq!(resuming(&alias).unwrap().column, 4);
        let rel = scene.strip_prefix(&book.path).unwrap();
        assert_eq!(
            grimoire_core::resume::read(&opened).unwrap().scene,
            rel.to_string_lossy()
        );
        assert_eq!(resuming(&alias).unwrap().path, opened.join(rel));
        fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn the_shelf_offers_the_newest_stopping_point() {
        let base = shelf("resume");
        let book = create_book(&base, "The Crossing").unwrap();
        let o = outline(&book.path).unwrap();
        let scene = o.scenes[1].path.clone();

        assert!(
            resuming(&base).is_none(),
            "nothing written yet, so no button"
        );

        mark_place(&book.path, &scene, 41).unwrap();
        let r = resuming(&base).expect("a place to pick up");
        assert_eq!(r.path, scene);
        assert_eq!(r.book_title, "The Crossing");
        assert_eq!(r.paragraph, 42);
        assert!(
            !r.place.is_empty(),
            "the card says where in the book: {:?}",
            r.place
        );
        assert!(
            r.when.contains(','),
            "a phrase, not a timestamp: {}",
            r.when
        );

        // a scene that has since been deleted must not leave a dead button
        fs::remove_file(&scene).unwrap();
        assert!(resuming(&base).is_none());
        fs::remove_dir_all(&base).unwrap();
    }

    #[test]
    fn a_shelf_is_remembered_and_falls_back_when_it_is_gone() {
        let base = shelf("settings");
        let config = base.join("config");
        let fallback = base.join("private");
        fs::create_dir_all(&fallback).unwrap();
        let vault = base.join("vault").join("Novels");

        assert_eq!(
            shelf::root(&config, &fallback),
            fallback,
            "never chosen: the private folder"
        );

        shelf::choose(&config, &vault).unwrap();
        assert_eq!(
            shelf::root(&config, &fallback),
            vault,
            "chosen: the vault folder"
        );

        fs::remove_dir_all(base.join("vault")).unwrap();
        assert_eq!(
            shelf::root(&config, &fallback),
            fallback,
            "vault gone: back to the private folder, not a dead app"
        );
        fs::remove_dir_all(&base).unwrap();
    }

    #[test]
    fn the_picker_shows_folders_and_says_which_hold_work() {
        let base = shelf("picker");
        fs::create_dir_all(base.join("Vault").join(".obsidian")).unwrap();
        fs::create_dir_all(base.join("Empty")).unwrap();
        fs::write(base.join("not-a-folder.md"), "x").unwrap();
        fs::create_dir_all(base.join(".hidden")).unwrap();
        create_book(&base.join("Vault"), "The Crossing").unwrap();

        let seen = shelf::folders(&base).unwrap();
        let names: Vec<_> = seen.iter().map(|f| f.name.as_str()).collect();
        assert_eq!(
            names,
            vec!["Empty", "Vault"],
            "files and hidden folders are not places to put a book"
        );

        let vault = seen.iter().find(|f| f.name == "Vault").unwrap();
        assert!(vault.vault, "an Obsidian vault is worth naming");
        assert_eq!(vault.books, 1);
        assert_eq!(seen.iter().find(|f| f.name == "Empty").unwrap().books, 0);
        fs::remove_dir_all(&base).unwrap();
    }

    #[test]
    fn books_follow_the_shelf_and_nothing_else_does() {
        let base = shelf("move");
        let from = base.join("private");
        let to = base.join("vault");
        fs::create_dir_all(&from).unwrap();
        create_book(&from, "The Crossing").unwrap();
        fs::create_dir_all(to.join("Someone Elses Notes")).unwrap();
        fs::write(to.join("Someone Elses Notes").join("note.md"), "not mine").unwrap();

        assert_eq!(shelf::move_books(&from, &to).unwrap(), 1);
        assert!(
            to.join("The Crossing").join("novel.toml").is_file(),
            "the book arrived whole"
        );
        assert!(
            !from.join("The Crossing").exists(),
            "and did not stay behind"
        );
        assert_eq!(
            fs::read_to_string(to.join("Someone Elses Notes").join("note.md")).unwrap(),
            "not mine"
        );
        assert_eq!(books(&to).len(), 1);
        fs::remove_dir_all(&base).unwrap();
    }

    #[test]
    fn places_are_named_the_way_a_person_names_them() {
        let base = shelf("places");
        let docs = base.join("Documents");
        fs::create_dir_all(&docs).unwrap();
        let missing = base.join("Nowhere");

        let named = vec![
            (docs.clone(), "Documents".to_string()),
            (base.clone(), "Phone storage".to_string()),
            (missing, "Gone".to_string()),
        ];
        let seen = shelf::places(&named);
        let names: Vec<_> = seen.iter().map(|f| f.name.as_str()).collect();
        assert_eq!(
            names,
            vec!["Documents", "Phone storage"],
            "a folder that is not there is not a place to offer"
        );
        fs::remove_dir_all(&base).unwrap();
    }
}
