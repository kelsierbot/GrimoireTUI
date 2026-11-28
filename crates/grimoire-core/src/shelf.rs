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

use anyhow::{Context, Result, bail};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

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

/// What the very first book on a computer is called, until it's renamed.
pub const FIRST_BOOK: &str = "My First Book";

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
    numbered_paths(dir, name).next().unwrap()
}

/// Numbered names that aren't taken, including by a dangling symlink.
fn numbered_paths<'a>(dir: &'a Path, name: &str) -> impl Iterator<Item = PathBuf> + 'a {
    let (stem, ext) = match name.rsplit_once('.') {
        Some((s, e)) if !s.is_empty() && e.eq_ignore_ascii_case("zip") => {
            (s.to_string(), format!(".{e}"))
        }
        _ => (name.to_string(), String::new()),
    };
    std::iter::once(dir.join(name))
        .chain((2..).map(move |n| dir.join(format!("{stem} {n}{ext}"))))
        .filter(|path| path.symlink_metadata().is_err())
}

/// What a book is on disk, in numbers a person can check.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Facts {
    pub files: usize,
    pub bytes: u64,
}

/// Every entry of the book, in a steady order, as (path on disk, path inside
/// the book with `/` between folders, whether it's a directory). Copies leave
/// out temporary files mid-save and the words recovery is holding (they're
/// in the scenes once they're saved).
fn entries_of(root: &Path) -> Result<Vec<(PathBuf, String, bool)>> {
    fn walk(root: &Path, dir: &Path, out: &mut Vec<(PathBuf, String, bool)>) -> Result<()> {
        let mut entries: Vec<_> = fs::read_dir(dir)
            .with_context(|| format!("reading {}", dir.display()))?
            .flatten()
            .collect();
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
            if inside.first().map(String::as_str) == Some(".grimoire")
                && inside.get(1).map(String::as_str) == Some("recovery")
            {
                continue;
            }
            // A link is followed only to a file: a folder linked from
            // somewhere else isn't part of the book.
            let kind = e.file_type()?;
            if kind.is_dir() {
                out.push((path.clone(), inside.join("/"), true));
                walk(root, &path, out)?;
            } else if path.is_file() {
                out.push((path, inside.join("/"), false));
            }
        }
        Ok(())
    }
    let mut out = Vec::new();
    walk(root, root, &mut out)?;
    Ok(out)
}

/// How many files the book is and how much room they take.
pub fn facts(root: &Path) -> Facts {
    let mut f = Facts::default();
    for (path, _, directory) in entries_of(root).unwrap_or_default() {
        if !directory {
            f.files += 1;
            f.bytes += fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
        }
    }
    f
}

/// A name for the book that's safe in a file name anywhere, and still reads
/// as its title.
fn file_name_for(title: &str, root: &Path) -> String {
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
    use zip::CompressionMethod;
    use zip::write::SimpleFileOptions;

    if !is_book(root) {
        bail!("{} isn't a book", root.display());
    }
    fs::create_dir_all(into).with_context(|| format!("creating {}", into.display()))?;
    let name = file_name_for(title, root);
    let dated_name = format!("{name} {}.zip", today.format("%Y-%m-%d"));
    let folder = root
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| name.clone());

    let entries = entries_of(root)?;
    let (tmp, out) = copy_temp(into)?;
    let result = (|| -> Result<PathBuf> {
        let mut z = zip::ZipWriter::new(std::io::BufWriter::new(out));
        let opts = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
        for (path, inside, directory) in &entries {
            let name = format!("{folder}/{inside}");
            if *directory {
                z.add_directory(name, opts)?;
            } else {
                let bytes =
                    fs::read(path).with_context(|| format!("reading {}", path.display()))?;
                z.start_file(name, opts)?;
                z.write_all(&bytes)?;
            }
        }
        z.finish()?.flush()?;

        // Checked before it's given its name: every entry is in it.
        let kept = fs::File::open(&tmp)
            .ok()
            .and_then(|f| zip::ZipArchive::new(f).ok())
            .map(|z| z.len());
        if kept != Some(entries.len()) {
            bail!("the copy came out incomplete, so it wasn't kept");
        }
        publish_copy(
            &tmp,
            into,
            &dated_name,
            unique(into, &dated_name),
            |from, to| fs::hard_link(from, to),
            create_new_file,
        )
    })();
    let _ = fs::remove_file(&tmp);
    result
}

fn copy_temp(into: &Path) -> Result<(PathBuf, fs::File)> {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    loop {
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let tmp = into.join(format!(".copy-{}-{n}.tmp", std::process::id()));
        match create_new_file(&tmp) {
            Ok(file) => return Ok((tmp, file)),
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {}
            Err(e) => return Err(e).with_context(|| format!("creating {}", tmp.display())),
        }
    }
}

fn create_new_file(path: &Path) -> io::Result<fs::File> {
    fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
}

fn publish_copy(
    tmp: &Path,
    into: &Path,
    name: &str,
    mut dest: PathBuf,
    link: impl Fn(&Path, &Path) -> io::Result<()>,
    create: impl FnMut(&Path) -> io::Result<fs::File>,
) -> Result<PathBuf> {
    loop {
        // A hard link never replaces an existing file, so a copy saved at the same moment keeps
        // its name and this one takes the next number.
        match link(tmp, &dest) {
            Ok(()) => return Ok(dest),
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => dest = unique(into, name),
            Err(_) => {
                // Some filesystems don't support hard links.
                return publish_copy_by_writing(tmp, into, name, create);
            }
        }
    }
}

fn publish_copy_by_writing(
    tmp: &Path,
    into: &Path,
    name: &str,
    mut create: impl FnMut(&Path) -> io::Result<fs::File>,
) -> Result<PathBuf> {
    let mut input = fs::File::open(tmp).context("reading the temporary copy")?;
    for dest in numbered_paths(into, name) {
        // A hard link or another fallback can still win the name after the check.
        let mut out = match create(&dest) {
            Ok(file) => file,
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(e) => {
                return Err(e).with_context(|| format!("saving a copy to {}", dest.display()));
            }
        };
        if let Err(e) = io::copy(&mut input, &mut out).and_then(|_| out.sync_all()) {
            drop(out);
            let _ = fs::remove_file(&dest);
            return Err(e).with_context(|| format!("saving a copy to {}", dest.display()));
        }
        return Ok(dest);
    }
    bail!("there's no free name for {name}")
}

/// The newest copy of this book in `dir`, if there is one: its file and
/// when it was made.
pub fn newest_copy(
    dir: &Path,
    title: &str,
    root: &Path,
) -> Option<(PathBuf, std::time::SystemTime)> {
    let lead = format!("{} ", file_name_for(title, root));
    fs::read_dir(dir)
        .ok()?
        .flatten()
        .filter(|e| {
            let n = e.file_name().to_string_lossy().to_string();
            n.starts_with(&lead) && n.to_lowercase().ends_with(".zip")
        })
        .filter_map(|e| Some((e.path(), e.metadata().ok()?.modified().ok()?)))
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
    let mut z = zip::ZipArchive::new(&file).with_context(not_ours)?;
    reject_duplicate_names(&file, z.central_directory_start(), z.len())?;

    // Every entry, by a path that can't climb out of where it's put.
    let mut entries = Vec::new();
    let mut total: u64 = 0;
    for i in 0..z.len() {
        let e = z.by_index(i)?;
        let Some(path) = e.enclosed_name() else {
            bail!(
                "{}: it holds a file that would land outside the book",
                not_ours()
            );
        };
        if path.as_os_str().is_empty()
            || path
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
        entries.push((i, path, e.is_dir(), e.name().to_string()));
    }
    // The book is the folder that has `manuscript` in it: the copy's one
    // top folder (as Grimoire makes them), or the copy itself if someone
    // zipped up the inside of a book.
    let mut flat = false;
    let mut flat_settings = false;
    let mut only_manuscript = true;
    let mut wrapped = None;
    let mut wrapped_settings = None;
    for (_, path, directory, _) in &entries {
        let mut parts = path.iter();
        let Some(first) = parts.next() else {
            continue;
        };
        let second = parts.next();
        only_manuscript &= first == "manuscript";
        flat |= first == "manuscript" && (*directory || second.is_some());
        flat_settings |= !directory && second.is_none() && first == "novel.toml";
        if let Some(second) = second {
            let third = parts.next();
            if second == "manuscript" && (*directory || third.is_some()) {
                wrapped.get_or_insert(first);
            }
            if second == "novel.toml" && !directory && third.is_none() {
                wrapped_settings.get_or_insert(first);
            }
        }
    }
    // Older copies of an empty book may have only its settings to identify it.
    let wrapped = wrapped.or(wrapped_settings);
    // Grimoire wraps each copy in the book's folder. With no novel.toml at the
    // ZIP root, a lone manuscript/ that contains manuscript/ is the wrapper
    // for a book named "manuscript".
    let top = if flat_settings || (flat && !(only_manuscript && wrapped.is_some())) {
        PathBuf::new()
    } else {
        wrapped.map(PathBuf::from).with_context(not_ours)?
    };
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
    let staging = home.join(format!(".opening-{}-{}", std::process::id(), name));
    let _ = fs::remove_dir_all(&staging);
    let result = (|| -> Result<()> {
        fs::create_dir(&staging)?;
        let mut directories = HashMap::new();
        for (at, (i, path, directory, name)) in entries.iter().enumerate() {
            let Ok(rel) = path.strip_prefix(&top) else {
                continue;
            };
            create_copy_directories(&staging, rel, name, *directory, &mut directories)?;
            if *directory {
                continue;
            }
            let to = staging.join(rel);
            let mut out = fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&to)
                .with_context(|| {
                    if let Some((_, _, _, first)) =
                        entries[..at].iter().find(|(_, path, dir, _)| {
                            !dir && path
                                .strip_prefix(&top)
                                .is_ok_and(|rel| crate::names::same_file(&staging.join(rel), &to))
                        })
                    {
                        return format!(
                            "copy entries {first:?} and {name:?} would write the same file"
                        );
                    }
                    format!("writing {}", to.display())
                })?;
            io::copy(&mut z.by_index(*i)?, &mut out)?;
        }
        if !is_book(&staging) {
            fs::create_dir_all(staging.join("manuscript"))?;
        }
        fs::rename(&staging, &dest).with_context(|| format!("naming {}", dest.display()))?;
        Ok(())
    })();
    if let Err(e) = result {
        let _ = fs::remove_dir_all(&staging);
        return Err(e);
    }
    Ok(dest)
}

fn create_copy_directories<'a>(
    staging: &Path,
    rel: &Path,
    name: &'a str,
    directory: bool,
    created: &mut HashMap<&'a str, PathBuf>,
) -> Result<()> {
    let dir = if directory { Some(rel) } else { rel.parent() };
    let Some(dir) = dir.filter(|p| !p.as_os_str().is_empty()) else {
        return Ok(());
    };

    // The enclosed path says where to extract. Keep the ZIP spelling as well,
    // since enclosed_name has already folded things like doubled slashes.
    let name = name.strip_suffix(['/', '\\']).unwrap_or(name);
    let mut prefixes = Vec::new();
    let mut start = 0;
    for end in name
        .match_indices(['/', '\\'])
        .map(|(end, _)| end)
        .chain(std::iter::once(name.len()))
    {
        match &name[start..end] {
            "" | "." => {}
            ".." => {
                prefixes.pop();
            }
            _ => prefixes.push(&name[..end]),
        }
        start = end + 1;
    }
    prefixes.pop();
    if directory {
        prefixes.push(name);
    }

    let pending: Vec<_> = dir
        .ancestors()
        .take_while(|p| !p.as_os_str().is_empty())
        .zip(prefixes.into_iter().rev())
        .take_while(|(_, spelling)| !created.contains_key(spelling))
        .collect();
    for (path, spelling) in pending.into_iter().rev() {
        let to = staging.join(path);
        fs::create_dir(&to).with_context(|| {
            if let Some((first, _)) = created
                .iter()
                .find(|(_, path)| crate::names::same_file(path, &to))
            {
                return format!(
                    "copy entries \"{first}/\" and \"{spelling}/\" would make the same folder"
                );
            }
            format!("creating {}", to.display())
        })?;
        created.insert(spelling, to);
    }
    Ok(())
}

/// ZipArchive's name index hides repeats. Check the central directory before
/// extracting, so even two entries with exactly the same name are refused.
fn reject_duplicate_names(mut file: &fs::File, start: u64, indexed: usize) -> Result<()> {
    file.seek(SeekFrom::Start(start))?;
    let mut names = HashSet::new();
    let mut header = [0; 46]; // Fixed part of a ZIP central directory file header.
    loop {
        file.read_exact(&mut header[..4])?;
        if &header[..4] != b"PK\x01\x02" {
            // Unicode name fields can also make distinct raw names share an index entry.
            anyhow::ensure!(
                names.len() == indexed,
                "the copy contains conflicting ZIP names"
            );
            return Ok(());
        }
        file.read_exact(&mut header[4..])?;
        let length = |i| u16::from_le_bytes([header[i], header[i + 1]]);
        let mut name = vec![0; usize::from(length(28))];
        file.read_exact(&mut name)?;
        if names.contains(&name) {
            let name = String::from_utf8_lossy(&name);
            bail!("copy entries {name:?} and {name:?} would write the same file");
        }
        names.insert(name);
        file.seek(SeekFrom::Current(
            i64::from(length(30)) + i64::from(length(32)),
        ))?;
    }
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
    fn open_copy_refuses_two_entries_for_one_file() {
        let d = tmp("copy-clash");
        let home = d.join("Grimoire Books");
        let copy = d.join("Ash.zip");
        let first = "manuscript/01-Dawn.md";
        // Distinct ZIP names that land on the same file even on a
        // case-sensitive disk.
        let second = "manuscript//01-Dawn.md";
        let mut zip = zip::ZipWriter::new(fs::File::create(&copy).unwrap());
        for (name, body) in [(first, b"Dawn"), (second, b"dawn")] {
            zip.start_file(name, zip::write::SimpleFileOptions::default())
                .unwrap();
            zip.write_all(body).unwrap();
        }
        drop(zip.finish().unwrap());

        let error = open_copy(&copy, &home).unwrap_err().to_string();
        assert!(error.contains(first) && error.contains(second), "{error}");
        assert_eq!(fs::read_dir(&home).unwrap().count(), 0);

        // ZipWriter rejects repeated names. Give the second entry the
        // exact same name in both headers after writing the archive.
        let second = "manuscript/01-dawn.md";
        let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        for name in [first, second] {
            zip.start_file(name, zip::write::SimpleFileOptions::default())
                .unwrap();
            zip.write_all(b"draft").unwrap();
        }
        let mut bytes = zip.finish().unwrap().into_inner();
        let offsets: Vec<_> = bytes
            .windows(second.len())
            .enumerate()
            .filter_map(|(i, name)| (name == second.as_bytes()).then_some(i))
            .collect();
        assert_eq!(offsets.len(), 2);
        for i in offsets {
            bytes[i..i + first.len()].copy_from_slice(first.as_bytes());
        }
        fs::write(&copy, bytes).unwrap();
        let error = open_copy(&copy, &home).unwrap_err().to_string();
        assert_eq!(error.matches(first).count(), 2, "{error}");
        assert_eq!(fs::read_dir(home).unwrap().count(), 0);
    }

    #[test]
    fn open_copy_refuses_two_paths_for_one_directory() {
        let d = tmp("copy-dir-clash");
        let home = d.join("Grimoire Books");
        let copy = d.join("Ash.zip");
        let first = "manuscript/Dawn/";
        let second = "manuscript//Dawn/";
        let opts = zip::write::SimpleFileOptions::default();
        let mut zip = zip::ZipWriter::new(fs::File::create(&copy).unwrap());
        zip.start_file("manuscript/Dawn/01-Scene.md", opts).unwrap();
        zip.write_all(b"Dawn").unwrap();
        // The first entry names the same folder as the scene's implicit parent.
        zip.add_directory(first, opts).unwrap();
        // This spelling lands on the same directory even on a case-sensitive disk.
        zip.add_directory(second, opts).unwrap();
        drop(zip.finish().unwrap());

        let error = open_copy(&copy, &home).unwrap_err().to_string();
        assert!(error.contains(first) && error.contains(second), "{error}");
        assert_eq!(fs::read_dir(&home).unwrap().count(), 0);
    }

    #[test]
    fn copy_publish_never_replaces_an_existing_copy() {
        let d = tmp("copy-publish");
        for hard_links in [true, false] {
            let copies = copies_dir(&d.join(format!("Grimoire Books {hard_links}")));
            fs::create_dir_all(&copies).unwrap();
            let name = "Ash 2026-11-16.zip";
            let dest = unique(&copies, name);
            let tmp = copies.join(".copy.tmp");
            fs::write(&tmp, "new copy").unwrap();
            // A second writer claims the name once the first has chosen it.
            fs::write(&dest, "existing copy").unwrap();
            let published = publish_copy(
                &tmp,
                &copies,
                name,
                dest.clone(),
                |from, to| {
                    if hard_links {
                        fs::hard_link(from, to)
                    } else {
                        Err(io::ErrorKind::Unsupported.into())
                    }
                },
                create_new_file,
            )
            .unwrap();
            assert_eq!(fs::read_to_string(dest).unwrap(), "existing copy");
            assert_eq!(published, copies.join("Ash 2026-11-16 2.zip"));
            assert_eq!(fs::read_to_string(published).unwrap(), "new copy");
        }
    }

    #[cfg(unix)]
    #[test]
    fn a_dangling_symlink_takes_its_copy_name() {
        let d = tmp("dangling-copy-name");
        let root = book(&d, "Ash");
        let copies = d.join("Copies");
        fs::create_dir(&copies).unwrap();
        let name = "Ash 2026-11-16.zip";
        let link = copies.join(name);
        let missing = copies.join("missing.zip");
        std::os::unix::fs::symlink(&missing, &link).unwrap();

        let next = copies.join("Ash 2026-11-16 2.zip");
        // Check the choice first so a regression fails instead of hanging in save_copy.
        assert_eq!(unique(&copies, name), next);
        assert_eq!(save_copy(&root, "Ash", &copies, day()).unwrap(), next);
        assert_eq!(fs::read_link(link).unwrap(), missing);
    }

    #[test]
    fn the_fallback_never_replaces_a_copy_a_hard_link_made() {
        let copies = tmp("mixed-copy-publish");
        let name = "Ash 2026-11-16.zip";
        let chosen = copies.join(name);
        let fallback = copies.join(".fallback.tmp");
        let hard_link = copies.join(".hard-link.tmp");
        fs::write(&fallback, "fallback copy").unwrap();
        fs::write(&hard_link, "hard-linked copy").unwrap();

        let published = publish_copy(
            &fallback,
            &copies,
            name,
            chosen.clone(),
            |_, _| Err(io::ErrorKind::Unsupported.into()),
            |to| {
                // The hard link wins after the fallback has picked this name.
                if to == chosen {
                    let other = publish_copy(
                        &hard_link,
                        &copies,
                        name,
                        chosen.clone(),
                        |from, to| fs::hard_link(from, to),
                        |_| panic!("the hard link should succeed"),
                    )
                    .unwrap();
                    assert_eq!(other, chosen);
                }
                create_new_file(to)
            },
        )
        .unwrap();
        assert_eq!(fs::read(chosen).unwrap(), b"hard-linked copy");
        assert_eq!(published, copies.join("Ash 2026-11-16 2.zip"));
        assert_eq!(fs::read(published).unwrap(), b"fallback copy");
    }

    #[test]
    fn two_copies_survive_overlapping_fallback_writes() {
        let copies = tmp("fallback-publish");
        let name = "Ash 2026-11-16.zip";
        let first = copies.join(".first.tmp");
        let second = copies.join(".second.tmp");
        fs::write(&first, "first copy").unwrap();
        fs::write(&second, "second copy").unwrap();
        let no_links = |_: &Path, _: &Path| Err(io::ErrorKind::Unsupported.into());

        let mut other = None;
        let published = publish_copy(
            &first,
            &copies,
            name,
            unique(&copies, name),
            no_links,
            |to| {
                // The second writer starts after the first creates its file, before it writes.
                let out = create_new_file(to)?;
                let chosen = unique(&copies, name);
                other = Some(
                    publish_copy(&second, &copies, name, chosen, no_links, create_new_file)
                        .unwrap(),
                );
                Ok(out)
            },
        )
        .unwrap();
        let other = other.unwrap();
        assert_eq!(published, copies.join(name));
        assert_eq!(other, copies.join("Ash 2026-11-16 2.zip"));
        assert_eq!(fs::read_to_string(published).unwrap(), "first copy");
        assert_eq!(fs::read_to_string(other).unwrap(), "second copy");
        // save_copy removes each publisher's temporary file.
        fs::remove_file(first).unwrap();
        fs::remove_file(second).unwrap();
        assert_eq!(fs::read_dir(copies).unwrap().count(), 2);
    }

    #[test]
    fn a_nested_manuscript_uses_the_book_folder_unless_flat_settings_identify_it() {
        let d = tmp("nested-manuscript");
        let home = d.join("Grimoire Books");
        let root = d.join("manuscript");
        let scene = "manuscript/01-Dawn.md";
        fs::create_dir_all(root.join("manuscript")).unwrap();
        fs::write(root.join(scene), "Saved draft.").unwrap();
        let copy = save_copy(&root, "manuscript", &copies_dir(&home), day()).unwrap();
        let opened = open_copy(&copy, &home).unwrap();
        assert_eq!(opened, home.join("manuscript"));
        assert_eq!(
            fs::read_to_string(opened.join(scene)).unwrap(),
            "Saved draft."
        );

        let hand = d.join("Hand-packed.zip");
        let nested_scene = format!("manuscript/{scene}");
        for flat_settings in [false, true] {
            let mut zip = zip::ZipWriter::new(fs::File::create(&hand).unwrap());
            let opts = zip::write::SimpleFileOptions::default();
            zip.start_file(&nested_scene, opts).unwrap();
            zip.write_all(b"Hand-packed draft.").unwrap();
            if flat_settings {
                zip.start_file("novel.toml", opts).unwrap();
                zip.write_all(b"title = \"Hand-packed\"\n").unwrap();
            }
            drop(zip.finish().unwrap());
            let opened = open_copy(&hand, &home).unwrap();
            let (folder, scene) = if flat_settings {
                ("Hand-packed", nested_scene.as_str())
            } else {
                ("manuscript 2", scene)
            };
            assert_eq!(opened, home.join(folder));
            assert_eq!(
                fs::read_to_string(opened.join(scene)).unwrap(),
                "Hand-packed draft."
            );
        }
    }

    #[test]
    fn copy_round_trip_with_empty_manuscript_and_a_folder_named_manuscript() {
        let d = tmp("copy-empty-manuscript");
        let home = d.join("Grimoire Books");
        for name in ["Ash", "manuscript"] {
            let root = d.join(name);
            fs::create_dir_all(root.join("manuscript")).unwrap();
            fs::create_dir_all(root.join("characters")).unwrap();
            fs::write(root.join("novel.toml"), "title = \"Ash\"\n").unwrap();
            let copy = save_copy(&root, "Ash", &copies_dir(&home), day()).unwrap();
            let opened = open_copy(&copy, &home).unwrap();
            assert_eq!(opened, home.join(name));
            assert_eq!(fs::read_dir(opened.join("manuscript")).unwrap().count(), 0);
            assert!(opened.join("characters").is_dir());
            assert!(opened.join("novel.toml").is_file());
        }

        let old = d.join("settings-only.zip");
        let mut zip = zip::ZipWriter::new(fs::File::create(&old).unwrap());
        zip.start_file("novel.toml", zip::write::SimpleFileOptions::default())
            .unwrap();
        zip.write_all(b"title = \"Blank\"\n").unwrap();
        drop(zip.finish().unwrap());
        let opened = open_copy(&old, &home).unwrap();
        assert_eq!(opened, home.join("settings-only"));
        assert!(is_book(&opened));
        assert!(opened.join("novel.toml").is_file());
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
            !opened.join(".grimoire/recovery").exists(),
            "words held for recovery aren't part of a copy"
        );
        // The copy is still there, and the original is untouched.
        assert!(copy.is_file() && root.join(scene).is_file());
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
        assert_eq!(before.files, 4, "recovery's held words aren't counted");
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
