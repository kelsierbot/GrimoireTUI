//! The files Grimoire makes for others: the manuscript for an agent, the
//! ebook, the paperback. Each export makes them new. But one that somebody
//! worked in since (an editor's comments in the Word file) is theirs, so it
//! steps aside under a name of its own and never goes away.
//!
//! `.grimoire/made.txt` holds what each file looked like when Grimoire left
//! it: `<size> <hash> <path in the book>`, one to a line.

use crate::sync::Fingerprint;
use anyhow::{Context, Result};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};
use std::time::{SystemTime, UNIX_EPOCH};

/// Write a file that Grimoire makes for the book in `root`. What was there
/// steps aside first if it isn't as Grimoire left it: the answer is its new
/// place.
pub fn put(root: &Path, path: &Path, bytes: &[u8]) -> Result<Option<PathBuf>> {
    let kept = if fs::read(path).is_ok_and(|old| old == bytes) {
        None
    } else {
        step_aside(root, path)?
    };
    crate::atomic::write(path, bytes)?;
    remember(root, path, Fingerprint::of_bytes(bytes));
    Ok(kept)
}

/// Make room at `path` for a file that another program is about to write.
pub fn step_aside(root: &Path, path: &Path) -> Result<Option<PathBuf>> {
    let before = as_left(root, path);
    let path = &crate::atomic::real(path);
    let Ok(meta) = fs::symlink_metadata(path) else {
        return Ok(None);
    };
    let now = Fingerprint::read(path);
    if now.is_some_and(|now| now.len == 0 || before == Some(now)) {
        return Ok(None);
    }
    let day = day_of(meta.modified().unwrap_or_else(|_| SystemTime::now()));
    let part = |s: Option<&std::ffi::OsStr>| s.unwrap_or_default().to_string_lossy().to_string();
    let (stem, ext) = (part(path.file_stem()), part(path.extension()));
    let mut tries = 1;
    loop {
        let more = match tries {
            1 => String::new(),
            n => format!(", {n}"),
        };
        let aside = path.with_file_name(format!("{stem} (changed {day}{more}).{ext}"));
        match crate::atomic::publish_new(path, &aside) {
            Ok(()) => return Ok(Some(aside)),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists && tries < 1000 => tries += 1,
            Err(e) => {
                return Err(e).with_context(|| {
                    format!(
                        "{stem}.{ext} was changed since it was made, and it can't be moved \
                         out of the way (is it open in another program?)"
                    )
                });
            }
        }
    }
}

/// Another program made the file at `path` for Grimoire just now.
pub fn left(root: &Path, path: &Path) {
    if let Some(now) = Fingerprint::read(path) {
        remember(root, path, now);
    }
}

/// The book that an export belongs to: it's in the book's `exports` folder.
pub fn book_of(export: &Path) -> &Path {
    let dir = export.parent().unwrap_or(Path::new(""));
    dir.parent().unwrap_or(dir)
}

/// What to say of a file that stepped aside.
pub fn kept_line(aside: &Path) -> String {
    format!(
        "The last one may have notes or changes in it, so it's kept: {}",
        aside.file_name().unwrap_or_default().to_string_lossy()
    )
}

/// `2026-12-23`, by the clock here.
fn day_of(time: SystemTime) -> String {
    let secs = time.duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
    // No calendar goes on for ever; a file's time can say anything.
    chrono::DateTime::from_timestamp(secs.min(250_000_000_000) as i64, 0)
        .unwrap_or_default()
        .with_timezone(&chrono::Local)
        .format("%Y-%m-%d")
        .to_string()
}

fn list(root: &Path) -> PathBuf {
    root.join(".grimoire").join("made.txt")
}

/// What a file is called in the list, on every system.
fn name_in(root: &Path, path: &Path) -> Option<String> {
    let name = path.strip_prefix(root).ok()?;
    Some(name.to_string_lossy().replace('\\', "/"))
}

/// The file as Grimoire left it, if it made this one.
fn as_left(root: &Path, path: &Path) -> Option<Fingerprint> {
    let name = name_in(root, path)?;
    let text = fs::read_to_string(list(root)).ok()?;
    text.lines()
        .filter_map(entry)
        .find(|(_, of)| *of == name)
        .map(|(print, _)| print)
}

fn entry(line: &str) -> Option<(Fingerprint, &str)> {
    let mut parts = line.splitn(3, ' ');
    let len = parts.next()?.parse().ok()?;
    let hash = u64::from_str_radix(parts.next()?, 16).ok()?;
    Some((Fingerprint { len, hash }, parts.next()?))
}

/// A list that can't be written costs nothing: the next export takes the
/// file for somebody's work and keeps it.
fn remember(root: &Path, path: &Path, print: Fingerprint) {
    // The PDFs are made on a thread of their own.
    static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(PoisonError::into_inner);
    let (list, Some(name)) = (list(root), name_in(root, path)) else {
        return;
    };
    let mut text = String::new();
    for line in fs::read_to_string(&list).unwrap_or_default().lines() {
        if entry(line).is_some_and(|(_, of)| of != name) {
            text.push_str(line);
            text.push('\n');
        }
    }
    text.push_str(&format!("{} {:016x} {name}\n", print.len, print.hash));
    let _ = fs::create_dir_all(list.parent().unwrap_or(Path::new("")));
    let _ = crate::atomic::write_text(&list, &text);
}
