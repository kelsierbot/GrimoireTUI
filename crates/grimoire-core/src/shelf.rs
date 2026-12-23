//! Where books are kept, and a book as one file.
//!
//! A book is a folder of plain Markdown files, which is what lets it sync,
//! keep its history and be read without Grimoire. A folder is harder to
//! find, send and put somewhere safe than a file is, so:
//!
//! - new books go in one **books folder** (`~/Documents/Grimoire Books`)
//!   unless the writer says where;
//! - **a copy** is the whole book as one `.zip`, named for the book and the
//!   day, in `Copies` inside the books folder (or wherever it's asked for);
//! - Grimoire **opens a copy**: it's unpacked into the books folder as a
//!   book of its own, never over anything, and the copy is left as it was;
//! - a book kept somewhere else can be **moved** into the books folder.

use crate::walk::Trail;
use anyhow::{Context, Result, bail};
use std::fs;
use std::io::{Read, Write};
use std::path::{Component, Path, PathBuf};

/// The folder new books go in when nobody says otherwise.
pub fn home() -> PathBuf {
    crate::paths::home()
        .join("Documents")
        .join("Grimoire Books")
}

/// Where copies of books are saved, inside the books folder.
pub fn copies_dir(home: &Path) -> PathBuf {
    home.join("Copies")
}

/// The books in the books folder, the one worked on most recently first.
/// (Brought over from another computer, they're found without being told.)
pub fn books_in(home: &Path) -> Vec<PathBuf> {
    let touched = |root: &Path| {
        [
            root.join(".grimoire/resume.md"),
            root.join("novel.toml"),
            root.join("manuscript"),
        ]
        .iter()
        .filter_map(|p| fs::metadata(p).ok()?.modified().ok())
        .max()
    };
    let mut found: Vec<(Option<std::time::SystemTime>, PathBuf)> = fs::read_dir(home)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| is_book(p))
        .map(|p| (touched(&p), p))
        .collect();
    found.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
    found.into_iter().map(|(_, p)| p).collect()
}

/// Read the display title without loading every scene for a shelf row.
pub fn book_title(root: &Path) -> Option<String> {
    let text = fs::read_to_string(root.join("novel.toml")).ok()?;
    let settings: toml::Table = toml::from_str(&text).ok()?;
    settings
        .get("title")?
        .as_str()
        .filter(|t| !t.is_empty())
        .map(str::to_owned)
}

/// Is this folder a book?
pub fn is_book(p: &Path) -> bool {
    p.join("manuscript").is_dir()
}

/// Does this look like a copy of a book: a `.zip` file?
pub fn is_copy(p: &Path) -> bool {
    p.is_file()
        && p.extension()
            .is_some_and(|e| e.to_string_lossy().eq_ignore_ascii_case("zip"))
}

/// `dir/name`, or `dir/name 2`, `name 3`… when that's taken: something new
/// never lands on something that's there.
pub fn unique(dir: &Path, name: &str) -> PathBuf {
    let (stem, ext) = match name.rsplit_once('.') {
        Some((s, e)) if !s.is_empty() && e.eq_ignore_ascii_case("zip") => {
            (s.to_string(), format!(".{e}"))
        }
        _ => (name.to_string(), String::new()),
    };
    let mut path = dir.join(name);
    let mut n = 2;
    while path.symlink_metadata().is_ok() {
        path = dir.join(format!("{stem} {n}{ext}"));
        n += 1;
    }
    path
}

/// What a book is on disk, in numbers a person can check.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Facts {
    pub files: usize,
    pub bytes: u64,
}

/// Every file of the book, in a steady order, as (path on disk, path inside
/// the book with `/` between folders). Grimoire's own leftovers that a copy
/// has no use for are left out. Recovery drafts and empty folders travel with the book.
fn files_of(root: &Path) -> Result<Vec<(PathBuf, String)>> {
    fn walk(
        root: &Path,
        dir: &Path,
        out: &mut Vec<(PathBuf, String)>,
        trail: &mut Trail,
    ) -> Result<()> {
        let mut entries: Vec<_> = fs::read_dir(dir)
            .with_context(|| format!("reading {}", dir.display()))?
            .collect::<std::io::Result<Vec<_>>>()?;
        entries.sort_by_key(|e| e.file_name());
        for e in entries {
            let path = e.path();
            let rel = path.strip_prefix(root).unwrap_or(&path);
            let inside: Vec<String> = rel
                .components()
                .map(|c| c.as_os_str().to_string_lossy().to_string())
                .collect();
            let name = inside.last().cloned().unwrap_or_default();
            if name.ends_with(".tmp") || name == ".DS_Store" {
                continue;
            }
            let folder = path.is_dir();
            // A folder that's linked into the book is in its outline, so what
            // the outline shows of it is in the copy. The rest of that folder
            // is somebody else's: a photo library, another app's files.
            let linked = trail.behind_a_link();
            if linked && !folder && !name.ends_with(".md") && name != crate::titles::FILE
                || linked && folder && name.starts_with('.')
            {
                continue;
            }
            if folder {
                if trail.enter(&path) {
                    out.push((path.clone(), format!("{}/", inside.join("/"))));
                    walk(root, &path, out, trail)?;
                    trail.leave();
                }
            } else if path.is_file() {
                out.push((path, inside.join("/")));
            }
        }
        Ok(())
    }
    let mut out = Vec::new();
    walk(root, root, &mut out, &mut Trail::from(root))?;
    Ok(out)
}

/// How many files the book is and how much room they take.
pub fn facts(root: &Path) -> Facts {
    let mut f = Facts::default();
    for (path, name) in files_of(root).unwrap_or_default() {
        if name.ends_with('/') {
            continue;
        }
        f.files += 1;
        f.bytes += fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
    }
    f
}

/// The room for the book's name in the name of a copy. A date, a number and
/// `.zip` come after it, and some disks take 143 bytes in all.
const NAME_MAX: usize = 110;

/// A name for the book that's safe in a file name anywhere, and still reads
/// as its title.
fn file_name_for(title: &str, root: &Path) -> String {
    let name = safe_name(title, root);
    let mut short = crate::names::cut(&name, NAME_MAX);
    if short.len() < name.len()
        && let Some(i) = short.rfind(' ').filter(|i| *i >= NAME_MAX / 2)
    {
        short.truncate(i);
    }
    short.trim_end_matches([' ', '.']).to_string()
}

fn safe_name(title: &str, root: &Path) -> String {
    let cleaned: String = title
        .chars()
        .map(|c| match c {
            '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' => ' ',
            c if c.is_control() => ' ',
            c => c,
        })
        .collect();
    let cleaned = cleaned.split_whitespace().collect::<Vec<_>>().join(" ");
    let cleaned = cleaned.trim_matches(['.', ' ']).to_string();
    if cleaned.is_empty() {
        root.file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| "Book".into())
    } else {
        cleaned
    }
}

/// Save the whole book at `root` as one file in `into`: `<Title> <date>.zip`
/// (a number after it if there's one from today already). Inside is the
/// book's own folder, so unpacking it by hand gives the book back too. The
/// file appears only once it's complete. Returns where it is.
pub fn save_copy(
    root: &Path,
    title: &str,
    into: &Path,
    today: chrono::NaiveDate,
) -> Result<PathBuf> {
    save_copy_with_limit(root, title, into, today, MOST)
}

fn save_copy_with_limit(
    root: &Path,
    title: &str,
    into: &Path,
    today: chrono::NaiveDate,
    limit: u64,
) -> Result<PathBuf> {
    use zip::CompressionMethod;
    use zip::write::SimpleFileOptions;

    if !is_book(root) {
        bail!("{} isn't a book", root.display());
    }
    fs::create_dir_all(into).with_context(|| format!("creating {}", into.display()))?;
    let name = file_name_for(title, root);
    if fs::canonicalize(into)?.starts_with(fs::canonicalize(root)?) {
        bail!("choose a backup folder outside the book");
    }
    let basename = format!("{name} {}.zip", today.format("%Y-%m-%d"));
    let folder = root
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| name.clone());

    let files = files_of(root)?;
    let tmp = crate::atomic::stage_like(&into.join(&basename), &[], &root.join("novel.toml"))?;
    let result = (|| -> Result<()> {
        let out = fs::OpenOptions::new().write(true).open(&tmp)?;
        let mut z = zip::ZipWriter::new(std::io::BufWriter::new(out));
        let opts = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
        z.set_comment(archive_origin(root)?)?;
        let mut total = 0;
        for (path, inside) in &files {
            if inside.ends_with('/') {
                z.add_directory(format!("{folder}/{inside}"), opts)?;
                continue;
            }
            if let Some(real) = crate::project::icloud_stub_for(path)
                && !real.exists()
            {
                bail!("download {} before saving a copy", real.display());
            }
            let file =
                fs::File::open(path).with_context(|| format!("reading {}", path.display()))?;
            let remaining = limit - total;
            if file.metadata()?.len() > remaining {
                bail!("the book exceeds the backup size limit");
            }
            z.start_file(format!("{folder}/{inside}"), opts)?;
            let copied = std::io::copy(&mut file.take(remaining + 1), &mut z)?;
            if copied > remaining {
                bail!("the book exceeds the backup size limit");
            }
            total += copied;
        }
        let mut w = z.finish()?;
        w.flush()?;
        crate::atomic::flush(w.get_ref())?;
        Ok(())
    })();
    if let Err(e) = result {
        let _ = fs::remove_file(&tmp);
        return Err(e);
    }
    // Checked before it's given its name: every file is in it.
    let kept = fs::File::open(&tmp)
        .ok()
        .and_then(|f| zip::ZipArchive::new(f).ok())
        .map(|z| z.len());
    if kept != Some(files.len()) {
        let _ = fs::remove_file(&tmp);
        bail!("the copy came out incomplete, so it wasn't kept");
    }
    loop {
        let dest = unique(into, &basename);
        match crate::atomic::publish_new(&tmp, &dest) {
            Ok(()) => {
                crate::atomic::sync_parent(&dest);
                return Ok(dest);
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => {
                let _ = fs::remove_file(&tmp);
                return Err(e).context("publishing the backup");
            }
        }
    }
}

// Identify the local source without putting the writer's home path in a shared ZIP.
fn archive_origin(root: &Path) -> Result<String> {
    let root = fs::canonicalize(root)?;
    let fp = crate::sync::Fingerprint::of_bytes(root.as_os_str().as_encoded_bytes());
    Ok(format!("Grimoire source 1 {:016x}", fp.hash))
}

/// The newest copy of this book in `dir`, if there is one: its file and
/// when it was made.
pub fn newest_copy(
    dir: &Path,
    title: &str,
    root: &Path,
) -> Option<(PathBuf, std::time::SystemTime)> {
    let origin = archive_origin(root).ok()?;
    // Copies from before the name was kept short have all of it.
    let leads = [file_name_for(title, root), safe_name(title, root)];
    fs::read_dir(dir)
        .ok()?
        .flatten()
        .filter(|e| {
            let n = e.file_name().to_string_lossy().to_string();
            let Some(dated) = leads
                .iter()
                .find_map(|lead| n.strip_prefix(lead.as_str())?.strip_prefix(' '))
                .and_then(|n| n.strip_suffix(".zip"))
            else {
                return false;
            };
            let (date, number) = dated.split_once(' ').unwrap_or((dated, "1"));
            chrono::NaiveDate::parse_from_str(date, "%Y-%m-%d").is_ok()
                && number.parse::<u64>().is_ok()
        })
        .filter_map(|e| {
            let zip = zip::ZipArchive::new(fs::File::open(e.path()).ok()?).ok()?;
            (zip.comment() == origin.as_bytes())
                .then_some((e.path(), e.metadata().ok()?.modified().ok()?))
        })
        .max_by_key(|(_, when)| *when)
}

/// The most a copy may unpack to. A book of a million words is a few
/// megabytes; this is only here so a file that isn't a book can't fill a disk.
const MOST: u64 = 4 * 1024 * 1024 * 1024;

/// Open a copy: unpack the book in `copy` into `home` as a book of its own,
/// under its own folder name (numbered if that's taken). Nothing already
/// there is touched, and the copy stays as it was. Returns the new book.
pub fn open_copy(copy: &Path, home: &Path) -> Result<PathBuf> {
    let not_ours = || {
        format!(
            "{} isn't a copy of a Grimoire book",
            copy.file_name().unwrap_or_default().to_string_lossy()
        )
    };
    let file = fs::File::open(copy).with_context(|| format!("opening {}", copy.display()))?;
    let mut z = zip::ZipArchive::new(file).with_context(not_ours)?;

    // Every entry, by a path that can't climb out of where it's put.
    let mut entries: Vec<(usize, PathBuf)> = Vec::new();
    let mut total: u64 = 0;
    for i in 0..z.len() {
        let e = z.by_index(i)?;
        let Some(path) = e.enclosed_name() else {
            bail!(
                "{}: it holds a file that would land outside the book",
                not_ours()
            );
        };
        if path
            .components()
            .any(|c| !matches!(c, Component::Normal(_)))
        {
            bail!(
                "{}: it holds a file that would land outside the book",
                not_ours()
            );
        }
        total = total.saturating_add(e.size());
        if total > MOST {
            bail!("{}: it's far too big to be a book", not_ours());
        }
        entries.push((i, path));
    }
    // The book is the folder that has `manuscript` in it: the copy's one
    // top folder (as Grimoire makes them), or the copy itself if someone
    // zipped up the inside of a book. The book's own folder can be called
    // `manuscript` too: then its settings are in that one.
    let has = |inside: &str| entries.iter().any(|(_, p)| p.starts_with(inside));
    let named_so = has("manuscript/manuscript")
        && ["novel.toml", ".grimoire"]
            .iter()
            .any(|own| has(&format!("manuscript/{own}")) && !has(own));
    let top = if named_so {
        Some(PathBuf::from("manuscript"))
    } else {
        entries.iter().find_map(|(_, p)| {
            let parts: Vec<_> = p.components().collect();
            parts
                .iter()
                .position(|c| c.as_os_str() == "manuscript")
                .filter(|&at| at <= 1 && (parts.len() > at + 1 || p.ends_with("manuscript")))
                .map(|at| parts[..at].iter().collect::<PathBuf>())
        })
    }
    .with_context(not_ours)?;
    let name = match top.file_name() {
        Some(n) => n.to_string_lossy().to_string(),
        None => copy
            .file_stem()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| "Book".into()),
    };
    fs::create_dir_all(home).with_context(|| format!("creating {}", home.display()))?;
    let dest = unique(home, &name);
    // Unpacked beside where it's going, then named: a copy that fails
    // half-way leaves no half a book.
    let staging = loop {
        let dir = crate::atomic::temp_path(&home.join("opening-book"));
        match fs::create_dir(&dir) {
            Ok(()) => break dir,
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e.into()),
        }
    };
    let result = (|| -> Result<()> {
        for (i, path) in &entries {
            let Ok(rel) = path.strip_prefix(&top) else {
                continue;
            };
            let to = staging.join(rel);
            if let Some(dir) = to.parent() {
                fs::create_dir_all(dir)?;
            }
            let mut e = z.by_index(*i)?;
            if e.is_dir() {
                fs::create_dir_all(&to)?;
                continue;
            }
            let mut dest =
                fs::File::create_new(&to).with_context(|| format!("writing {}", to.display()))?;
            let size = e.size();
            if std::io::copy(&mut (&mut e).take(size + 1), &mut dest)? != size {
                bail!("incomplete archive entry");
            }
            crate::atomic::flush(&dest)?;
        }
        if !is_book(&staging) {
            bail!(not_ours());
        }
        crate::atomic::publish_new(&staging, &dest)
            .with_context(|| format!("naming {}", dest.display()))?;
        Ok(())
    })();
    if let Err(e) = result {
        let _ = fs::remove_dir_all(&staging);
        return Err(e);
    }
    Ok(dest)
}

/// Move the book at `root` into `home`, under the same folder name
/// (numbered if that's taken). One rename: the book is in one place or the
/// other, never half in both. A book on another disk can't be moved that
/// way and is left where it is; a copy opened in the books folder does it
/// instead. Returns where the book is now.
pub fn move_to(root: &Path, home: &Path) -> Result<PathBuf> {
    if !is_book(root) {
        bail!("{} isn't a book", root.display());
    }
    let here = fs::canonicalize(root).unwrap_or_else(|_| root.to_path_buf());
    fs::create_dir_all(home).with_context(|| format!("creating {}", home.display()))?;
    let home_real = fs::canonicalize(home).unwrap_or_else(|_| home.to_path_buf());
    if here.parent() == Some(home_real.as_path()) {
        bail!("it's already in your books folder");
    }
    if home_real.starts_with(&here) {
        bail!("the books folder is inside this book, so it can't move there");
    }
    let name = here
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .context("this book's folder has no name")?;
    let dest = unique(&home_real, &name);
    fs::rename(&here, &dest).map_err(|e| {
        anyhow::anyhow!(
            "it couldn't be moved in one step ({e}), so it's left where it is. \
             Save a copy and open the copy instead: that puts it in your books folder"
        )
    })?;
    Ok(dest)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("grimoire-shelf-{tag}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    /// A book that only its writer may read stays that way as a copy.
    #[cfg(unix)]
    #[test]
    fn a_copy_of_a_private_book_is_private() {
        use std::os::unix::fs::PermissionsExt;
        let d = tmp("private");
        let root = book(&d, "Ash");
        let day = day();
        for want in [0o600, 0o644] {
            fs::set_permissions(root.join("novel.toml"), fs::Permissions::from_mode(want)).unwrap();
            let copy = save_copy(&root, "Ash", &d.join("copies"), day).unwrap();
            let mode = fs::metadata(copy).unwrap().permissions().mode() & 0o777;
            assert_eq!(mode, want, "as open as the book");
        }
    }

    fn book(dir: &Path, name: &str) -> PathBuf {
        let root = dir.join(name);
        let ch = root.join("manuscript/01-Act-One/01-Chapter-One");
        fs::create_dir_all(&ch).unwrap();
        fs::write(root.join("novel.toml"), "title = \"Ash & Ember: A Tale\"\n").unwrap();
        fs::write(
            ch.join("01-Gravel.md"),
            "---\ntitle: Gravel\n---\n\nThe rain came sideways.\n",
        )
        .unwrap();
        fs::create_dir_all(root.join("characters")).unwrap();
        fs::write(
            root.join("characters/01-Wren.md"),
            "Wren keeps the ledgers.\n",
        )
        .unwrap();
        fs::create_dir_all(root.join(".grimoire/recovery")).unwrap();
        fs::write(root.join(".grimoire/recovery/held.md"), "unsaved").unwrap();
        fs::write(root.join(".grimoire/book-id"), "abc123\n").unwrap();
        root
    }

    fn day() -> chrono::NaiveDate {
        chrono::NaiveDate::from_ymd_opt(2026, 11, 16).unwrap()
    }

    #[test]
    fn review_backup_contains_recovery_and_refuses_online_stubs() {
        let d = tmp("pending-backup");
        let root = book(&d, "book");
        let out = d.join("backups");
        let copy = save_copy(&root, "Book", &out, day()).unwrap();
        let restored = open_copy(&copy, &d.join("open")).unwrap();
        assert_eq!(
            fs::read_to_string(restored.join(".grimoire/recovery/held.md")).unwrap(),
            "unsaved"
        );
        fs::write(root.join("manuscript/.Scene.md.icloud"), "stub").unwrap();
        assert!(save_copy(&root, "Book", &out, day()).is_err());
    }

    #[test]
    fn review_backup_size_policy_is_symmetric() {
        let d = tmp("size-policy");
        let root = book(&d, "Novel");
        let dest = d.join("Copies");
        assert!(save_copy_with_limit(&root, "Novel", &dest, day(), 8).is_err());
        assert_eq!(fs::read_dir(dest).unwrap().count(), 0);
    }

    #[test]
    fn review_empty_book_archive_round_trips() {
        let d = tmp("empty-book");
        let root = d.join("Novel");
        fs::create_dir_all(root.join("manuscript/01-Act-One/01-Chapter-One")).unwrap();
        let copy = save_copy(&root, "Novel", &d.join("backups"), day()).unwrap();
        let restored = open_copy(&copy, &d.join("open")).unwrap();
        assert!(
            restored
                .join("manuscript/01-Act-One/01-Chapter-One")
                .is_dir()
        );
    }

    #[test]
    fn review_parallel_copies_never_replace_an_archive() {
        let d = tmp("parallel-archives");
        let root = book(&d, "Novel");
        let out = d.join("Copies");
        let barrier = std::sync::Barrier::new(6);
        std::thread::scope(|scope| {
            let jobs: Vec<_> = (0..6)
                .map(|_| {
                    scope.spawn(|| {
                        barrier.wait();
                        save_copy(&root, "Novel", &out, day()).unwrap()
                    })
                })
                .collect();
            let names: std::collections::HashSet<_> =
                jobs.into_iter().map(|j| j.join().unwrap()).collect();
            assert_eq!(names.len(), 6);
        });
    }

    #[test]
    fn review_latest_copy_belongs_to_this_book() {
        let d = tmp("archive-identity");
        let root = book(&d, "Novel");
        let other = book(&d, "Other");
        let out = d.join("Copies");
        save_copy(&other, "Novel Part Two", &out, day()).unwrap();
        assert!(newest_copy(&out, "Novel", &root).is_none());
        save_copy(&other, "Novel", &out, day()).unwrap();
        assert!(newest_copy(&out, "Novel", &root).is_none());
    }

    #[test]
    fn review_backup_rejects_descendants() {
        let d = tmp("nested-backup");
        let root = book(&d, "Novel");
        assert!(save_copy(&root, "Novel", &root.join("Copies"), day()).is_err());
    }

    #[test]
    fn a_copy_is_one_file_and_opens_as_the_same_book() {
        let d = tmp("round");
        let root = book(&d, "Ash and Ember");
        let home = d.join("Grimoire Books");
        let copy = save_copy(&root, "Ash & Ember: A Tale", &copies_dir(&home), day()).unwrap();
        // Named for the book and the day, with nothing a file name can't hold.
        assert_eq!(
            copy.file_name().unwrap().to_string_lossy(),
            "Ash & Ember A Tale 2026-11-16.zip"
        );
        assert!(is_copy(&copy));
        // No temporary file is left beside it.
        assert_eq!(fs::read_dir(copies_dir(&home)).unwrap().count(), 1);

        let opened = open_copy(&copy, &home).unwrap();
        assert_eq!(opened, home.join("Ash and Ember"));
        assert!(is_book(&opened));
        let scene = "manuscript/01-Act-One/01-Chapter-One/01-Gravel.md";
        assert_eq!(
            fs::read_to_string(opened.join(scene)).unwrap(),
            fs::read_to_string(root.join(scene)).unwrap()
        );
        assert!(opened.join("characters/01-Wren.md").is_file());
        assert!(
            opened.join(".grimoire/book-id").is_file(),
            "its history id comes too"
        );
        assert!(
            opened.join(".grimoire/recovery/held.md").is_file(),
            "the latest recovery draft travels with the book"
        );
        // The copy is still there, and the original is untouched.
        assert!(copy.is_file() && root.join(scene).is_file());
    }

    /// What the outline shows is in the copy, also what a link brings in.
    #[cfg(unix)]
    #[test]
    fn a_copy_has_the_chapters_behind_a_link_too() {
        use std::os::unix::fs::symlink;
        let d = tmp("linked");
        let root = book(&d, "Linked");
        let away = d.join("elsewhere");
        fs::create_dir_all(away.join("deeper")).unwrap();
        fs::write(away.join("01-Far.md"), "Words on another drive.\n").unwrap();
        fs::write(away.join("deeper/01-Farther.md"), "And more of them.\n").unwrap();
        fs::write(away.join("film.mov"), vec![7u8; 4096]).unwrap();
        symlink(&away, root.join("manuscript/09-Linked")).unwrap();
        // Links that lead back in, and one that leads nowhere.
        symlink(&root, root.join("manuscript/10-Again")).unwrap();
        symlink(root.join("manuscript"), away.join("back")).unwrap();
        symlink(d.join("gone"), root.join("manuscript/11-Gone")).unwrap();

        let copy = save_copy(&root, "Linked", &d.join("copies"), day()).unwrap();
        let mut z = zip::ZipArchive::new(fs::File::open(&copy).unwrap()).unwrap();
        let names: Vec<String> = (0..z.len())
            .map(|i| z.by_index(i).unwrap().name().to_string())
            .collect();
        for wanted in [
            "Linked/manuscript/09-Linked/01-Far.md",
            "Linked/manuscript/09-Linked/deeper/01-Farther.md",
        ] {
            assert!(names.iter().any(|n| n == wanted), "{wanted} in {names:?}");
        }
        assert!(
            !names
                .iter()
                .any(|n| n.contains("film") || n.contains("10-Again/") || n.contains("back/")),
            "{names:?}"
        );
        let opened = open_copy(&copy, &d.join("opened")).unwrap();
        assert_eq!(
            fs::read_to_string(opened.join("manuscript/09-Linked/01-Far.md")).unwrap(),
            "Words on another drive.\n"
        );
        assert_eq!(facts(&root), facts(&opened), "the count says the same");
        fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn a_book_with_a_very_long_title_can_be_copied() {
        let d = tmp("long-title");
        let root = book(&d, "Long");
        for title in ["The Long Way Home ".repeat(30), "長い道".repeat(120)] {
            let copy = save_copy(&root, &title, &d.join("copies"), day()).unwrap();
            let newest = newest_copy(&d.join("copies"), &title, &root).map(|(p, _)| p);
            assert_eq!(newest, Some(copy));
        }
        fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn nothing_is_ever_written_over() {
        let d = tmp("unique");
        let root = book(&d, "Ash and Ember");
        let home = d.join("Grimoire Books");
        let first = save_copy(&root, "Ash", &copies_dir(&home), day()).unwrap();
        let second = save_copy(&root, "Ash", &copies_dir(&home), day()).unwrap();
        assert_ne!(first, second);
        assert_eq!(
            second.file_name().unwrap().to_string_lossy(),
            "Ash 2026-11-16 2.zip"
        );
        // Opened twice: two books, the second numbered.
        let a = open_copy(&first, &home).unwrap();
        fs::write(a.join("novel.toml"), "title = \"changed\"\n").unwrap();
        let b = open_copy(&first, &home).unwrap();
        assert_eq!(b, home.join("Ash and Ember 2"));
        assert_eq!(
            fs::read_to_string(a.join("novel.toml")).unwrap(),
            "title = \"changed\"\n"
        );
        // The newest copy is found by the book's name.
        assert_eq!(
            newest_copy(&copies_dir(&home), "Ash", &root).map(|c| c.0.is_file()),
            Some(true)
        );
        assert!(newest_copy(&copies_dir(&home), "Another Book", &root).is_none());
    }

    #[test]
    fn a_zip_that_is_not_a_book_is_refused_and_leaves_nothing() {
        let d = tmp("refuse");
        let home = d.join("Grimoire Books");
        // Not a zip at all.
        let junk = d.join("notes.zip");
        fs::write(&junk, "not a zip").unwrap();
        assert!(open_copy(&junk, &home).is_err());
        // A zip with no manuscript in it.
        let other = d.join("photos.zip");
        {
            let mut z = zip::ZipWriter::new(fs::File::create(&other).unwrap());
            z.start_file(
                "holiday/readme.txt",
                zip::write::SimpleFileOptions::default(),
            )
            .unwrap();
            z.write_all(b"hello").unwrap();
            z.finish().unwrap();
        }
        let err = open_copy(&other, &home).unwrap_err().to_string();
        assert!(err.contains("isn't a copy of a Grimoire book"), "{err}");
        let left: Vec<_> = fs::read_dir(&home)
            .map(|r| r.flatten().collect())
            .unwrap_or_default();
        assert!(left.is_empty(), "nothing half-made is left: {left:?}");
    }

    #[test]
    fn the_inside_of_a_book_zipped_by_hand_opens_too() {
        let d = tmp("inside");
        let home = d.join("Grimoire Books");
        let hand = d.join("My Novel.zip");
        {
            let mut z = zip::ZipWriter::new(fs::File::create(&hand).unwrap());
            let o = zip::write::SimpleFileOptions::default();
            z.start_file("manuscript/01-One/01-Scene.md", o).unwrap();
            z.write_all(b"Once.").unwrap();
            z.start_file("novel.toml", o).unwrap();
            z.write_all(b"title = \"My Novel\"\n").unwrap();
            z.finish().unwrap();
        }
        let opened = open_copy(&hand, &home).unwrap();
        assert_eq!(opened, home.join("My Novel"));
        assert!(opened.join("manuscript/01-One/01-Scene.md").is_file());
    }

    /// A book's folder can have the same name as the folder in it that holds
    /// the scenes. The copy still opens as the book it was.
    #[test]
    fn a_book_in_a_folder_called_manuscript_opens_as_it_was() {
        let d = tmp("called-manuscript");
        let root = book(&d, "manuscript");
        let copy = save_copy(&root, "Ash", &d.join("copies"), day()).unwrap();
        let home = d.join("Grimoire Books");
        let opened = open_copy(&copy, &home).unwrap();
        assert_eq!(
            files_of(&opened).unwrap().len(),
            files_of(&root).unwrap().len()
        );
        assert_eq!(opened, home.join("manuscript"));
        for (was, inside) in files_of(&root).unwrap() {
            let now = opened.join(&inside);
            assert_eq!(now.is_dir(), was.is_dir(), "{inside}");
            assert_eq!(fs::read(&now).ok(), fs::read(&was).ok(), "{inside}");
        }
    }

    /// The inside of a book zipped by hand can have an act called
    /// `manuscript`. That one isn't the book.
    #[test]
    fn an_act_called_manuscript_is_not_taken_for_the_book() {
        let d = tmp("act-manuscript");
        let hand = d.join("My Novel.zip");
        let mut z = zip::ZipWriter::new(fs::File::create(&hand).unwrap());
        for (name, text) in [
            ("manuscript/manuscript/01-Scene.md", "Once."),
            ("novel.toml", "title = \"My Novel\"\n"),
        ] {
            z.start_file(name, zip::write::SimpleFileOptions::default())
                .unwrap();
            z.write_all(text.as_bytes()).unwrap();
        }
        z.finish().unwrap();
        let opened = open_copy(&hand, &d.join("home")).unwrap();
        assert!(opened.join("manuscript/manuscript/01-Scene.md").is_file());
        assert!(opened.join("novel.toml").is_file());
    }

    #[test]
    fn the_books_folder_lists_its_books_and_nothing_else() {
        let d = tmp("list");
        let home = d.join("Grimoire Books");
        assert!(books_in(&home).is_empty(), "no folder yet is no books");
        book(&home, "Ash and Ember");
        book(&home, "The Long Night");
        fs::create_dir_all(copies_dir(&home)).unwrap();
        fs::write(home.join("notes.txt"), "not a book").unwrap();
        let mut names: Vec<String> = books_in(&home)
            .iter()
            .map(|p| p.file_name().unwrap().to_string_lossy().to_string())
            .collect();
        names.sort();
        assert_eq!(names, ["Ash and Ember", "The Long Night"]);
    }

    #[test]
    fn a_book_moves_into_the_books_folder_whole() {
        let d = tmp("move");
        let root = book(&d.join("code/project"), "Ash and Ember");
        let home = d.join("Grimoire Books");
        let before = facts(&root);
        assert_eq!(
            before.files, 5,
            "the file count includes the recovery draft"
        );
        let now = move_to(&root, &home).unwrap();
        assert_eq!(now.file_name().unwrap(), "Ash and Ember");
        assert!(now.starts_with(fs::canonicalize(&home).unwrap()));
        assert!(!root.exists(), "it's in one place, not two");
        assert_eq!(facts(&now), before);
        // Already there: said, and nothing moves.
        let err = move_to(&now, &home).unwrap_err().to_string();
        assert!(err.contains("already in your books folder"), "{err}");
        // A second book of the same name lands beside it, numbered.
        let twin = book(&d.join("elsewhere"), "Ash and Ember");
        let moved = move_to(&twin, &home).unwrap();
        assert_eq!(moved.file_name().unwrap(), "Ash and Ember 2");
    }
}
