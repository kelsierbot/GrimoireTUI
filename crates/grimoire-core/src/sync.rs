//! Not overwriting a scene that changed somewhere else.
//!
//! Grimoire has always assumed it is the only thing touching the book. The
//! moment the same folder lives on a desktop and a phone that stops being
//! true: you write a paragraph on the sofa, the file lands on the laptop that
//! still has the morning's version open, and a save there would quietly throw
//! the paragraph away.
//!
//! So a scene remembers what the file looked like when it was read. Saving
//! checks that the file on disk still looks that way. If it doesn't, nothing
//! is written and the caller is handed both versions to sort out — which is
//! the one thing a writing app must never get wrong.

use crate::atomic::{self, Replaced};
use crate::names;
use anyhow::{Context, Result};
use chrono::{DateTime, Local};
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

/// What a file looked like when it was read: its size and a hash of its bytes.
/// Size alone would miss an edit that happens to be the same length; the hash
/// alone would mean reading the whole file twice.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Fingerprint {
    pub len: u64,
    pub hash: u64,
}

impl Fingerprint {
    pub fn of(text: &str) -> Fingerprint {
        Fingerprint::of_bytes(text.as_bytes())
    }

    pub fn of_bytes(bytes: &[u8]) -> Fingerprint {
        Fingerprint {
            len: bytes.len() as u64,
            hash: fnv1a(bytes),
        }
    }

    /// The file as it is on disk right now, or `None` if it isn't there —
    /// which is itself meaningful: a scene that has never been written. Bytes,
    /// not text, so a file that isn't UTF-8 still has a fingerprint.
    pub fn read(path: &Path) -> Option<Fingerprint> {
        fs::read(path).ok().map(|b| Fingerprint::of_bytes(&b))
    }
}

/// The cheap half of noticing a change: size and modification time, from a
/// `stat` rather than a read. When these match what was last seen, the file
/// is taken as unchanged; when they don't, the [`Fingerprint`] decides (a
/// sync client touches the time without changing a word more often than not).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Stat {
    pub len: u64,
    pub modified: Option<SystemTime>,
}

impl Stat {
    pub fn of(path: &Path) -> Option<Stat> {
        let m = fs::metadata(path).ok()?;
        m.is_file().then(|| Stat {
            len: m.len(),
            modified: m.modified().ok(),
        })
    }
}

/// A modification time this close to the moment it was read can't be
/// trusted to show the next change: pCloud and others keep whole seconds, so
/// a same-size edit landing in the same second leaves size and time exactly
/// as they were. Git calls such an entry "racily clean". Within this window
/// the stat isn't recorded, and the next look hashes the bytes instead.
const RACY: std::time::Duration = std::time::Duration::from_secs(2);

/// `stat`, if it's old enough to be trusted as "unchanged" next time; see
/// [`RACY`].
pub fn settled(stat: Option<Stat>) -> Option<Stat> {
    let s = stat?;
    let modified = s.modified?;
    let age = SystemTime::now()
        .duration_since(modified)
        .unwrap_or_default();
    (age >= RACY).then_some(s)
}

/// What reading a file found: it isn't there, it's there but can't be read
/// right now (an online-only file offline, a permission problem, a download
/// in progress), or its bytes.
pub enum Probe {
    Missing,
    Unreadable(std::io::Error),
    Bytes(Vec<u8>),
}

pub fn probe(path: &Path) -> Probe {
    match fs::read(path) {
        Ok(b) => Probe::Bytes(b),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Probe::Missing,
        Err(e) => Probe::Unreadable(e),
    }
}

/// FNV-1a. Not cryptographic, and it doesn't need to be: this only has to
/// notice that a file changed, never resist someone trying to fool it.
fn fnv1a(bytes: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for b in bytes {
        hash ^= *b as u64;
        hash = hash.wrapping_mul(0x100_0000_01b3);
    }
    hash
}

#[derive(Debug, PartialEq)]
pub enum SaveOutcome {
    /// The file matched what we last read, so the new text is on disk.
    Written,
    /// Something else wrote to the file first. Nothing was saved; here is what
    /// is on disk now, so the caller can show both and let the writer choose.
    Conflict { on_disk: String },
}

/// Save `text` to `path`, but only if the file still matches `seen` — the
/// fingerprint taken when the scene was read. Pass `None` for a scene that did
/// not exist on disk yet; then anything already there counts as a conflict.
pub fn save_guarded(path: &Path, text: &str, seen: Option<Fingerprint>) -> Result<SaveOutcome> {
    // A file that's there but can't be read can't be checked, so it isn't
    // written: it may be an online-only placeholder whose real words are
    // somewhere else. The caller keeps the text and tries again later.
    let now = match probe(path) {
        Probe::Bytes(b) => Some(Fingerprint::of_bytes(&b)),
        Probe::Missing => None,
        Probe::Unreadable(e) => {
            return Err(e).with_context(|| format!("reading {} to check it", path.display()));
        }
    };
    if now != seen {
        let on_disk = fs::read_to_string(path).unwrap_or_default();
        return Ok(SaveOutcome::Conflict { on_disk });
    }
    #[cfg(test)]
    BEFORE_PUBLISH.with(|cb| {
        if let Some(change) = cb.take() {
            change(path);
        }
    });
    let file = atomic::real(path);
    let at = || format!("publishing {}", path.display());
    let Some(expected) = seen else {
        let staged = atomic::stage(&file, text.as_bytes())?;
        if let Err(e) = atomic::publish_new(&staged, &file) {
            let _ = fs::remove_file(&staged);
            return Err(e).with_context(at);
        }
        atomic::sync_parent(&file);
        return Ok(SaveOutcome::Written);
    };
    let same = |bytes: &[u8]| Fingerprint::of_bytes(bytes) == expected;
    let hidden = match atomic::replace_keep(&file, text.as_bytes(), &same).with_context(at)? {
        Replaced::Kept(hidden) => Some(hidden),
        Replaced::Done => None,
        Replaced::Changed => {
            let on_disk = fs::read_to_string(path).unwrap_or_default();
            return Ok(SaveOutcome::Conflict { on_disk });
        }
    };
    #[cfg(test)]
    JUST_SWAPPED.with(|cb| {
        if let Some(look) = cb.take() {
            look(path);
        }
    });
    atomic::sync_parent(&file);
    if let Some(hidden) = hidden {
        // A racing writer's version is put on show. Only the known baseline
        // can go, and nobody ever sees it as a second file.
        if Fingerprint::read(&hidden) == Some(expected) {
            let _ = fs::remove_file(hidden);
        } else {
            let _ = show(&hidden, path, Local::now());
        }
    }
    Ok(SaveOutcome::Written)
}

#[cfg(test)]
thread_local! {
    pub(crate) static BEFORE_PUBLISH: std::cell::Cell<Option<fn(&Path)>> = const { std::cell::Cell::new(None) };
    static JUST_SWAPPED: std::cell::Cell<Option<fn(&Path)>> = const { std::cell::Cell::new(None) };
}

/// Keep the losing version rather than discarding it: write it beside the
/// scene as "The Crossing (from bazzite, 2026-09-17 15-04).md". A writer can
/// open both in Grimoire and merge by hand — nothing is ever thrown away for
/// them.
pub fn write_conflict_copy(path: &Path, text: &str) -> Result<PathBuf> {
    let dir = path.parent().unwrap_or(Path::new("."));
    park(dir, path, text.as_bytes(), Local::now())
}

/// Put a version that's only in a hidden file on show beside its scene, under
/// the conflict-copy name.
pub(crate) fn show(hidden: &Path, scene: &Path, when: DateTime<Local>) -> Result<PathBuf> {
    let dir = scene.parent().unwrap_or(Path::new("."));
    if let Ok(copy) = publish_parked(dir, scene, when, |copy| atomic::publish_new(hidden, copy)) {
        return Ok(copy);
    }
    // The scene is a link to another drive, and a file can't be renamed across.
    let copy = park(dir, scene, &fs::read(hidden)?, when)?;
    let _ = fs::remove_file(hidden);
    Ok(copy)
}

/// What a crash or a power cut left of a save: hidden files beside their
/// scenes. One with words that are nowhere else goes on show as a copy beside
/// its scene, and the others are cleared away. Returns the copies.
pub(crate) fn unhide(root: &Path, hidden: &[PathBuf], now: SystemTime) -> Vec<PathBuf> {
    // A save takes a moment, on a slow drive a few seconds.
    let old = Duration::from_secs(120);
    let mut shown = Vec::new();
    for tmp in hidden {
        let Some((dir, scene)) = tmp.parent().zip(scene_of(tmp)) else {
            continue;
        };
        let left = atomic::here_since(tmp)
            .and_then(|since| now.duration_since(since).ok())
            .is_some_and(|age| age > old);
        let Some(bytes) = left.then(|| fs::read(tmp).ok()).flatten() else {
            continue;
        };
        // The end of a file can come out of a power cut as zeros, or with
        // half a letter in it.
        let end = bytes.iter().rposition(|b| *b != 0).map_or(0, |at| at + 1);
        let text = String::from_utf8_lossy(&bytes[..end]);
        let text = text.trim_end_matches('\u{fffd}');
        let known = says(&fs::read_to_string(&scene).unwrap_or_default(), text)
            || crate::history::versions(root, &scene)
                .iter()
                .any(|v| says(&v.text, text));
        if !known {
            let when = fs::metadata(tmp).and_then(|m| m.modified()).unwrap_or(now);
            match park(dir, &scene, text.as_bytes(), when.into()) {
                Ok(copy) => shown.push(copy),
                Err(_) => continue,
            }
        }
        let _ = fs::remove_file(tmp);
    }
    shown
}

/// The scene a hidden file was to become. A long name is cut short in the
/// hidden one, so then it's the one scene here that starts that way.
fn scene_of(tmp: &Path) -> Option<PathBuf> {
    let name = atomic::temp_for(tmp)?;
    if name.ends_with(".md") {
        return Some(tmp.with_file_name(name));
    }
    let mut like = fs::read_dir(tmp.parent()?).ok()?.flatten().filter(|e| {
        let other = e.file_name().to_string_lossy().to_string();
        other.starts_with(&name) && other.ends_with(".md")
    });
    match (like.next(), like.next()) {
        (Some(only), None) => Some(only.path()),
        _ => None,
    }
}

/// Is every word of `part` in `whole`, in the same order? The last one may be
/// cut short.
fn says(whole: &str, part: &str) -> bool {
    let mut whole = whole.split_whitespace();
    let mut part = part.split_whitespace().peekable();
    while let Some(word) = part.next() {
        let last = part.peek().is_none();
        if !whole.any(|w| w == word || (last && w.starts_with(word))) {
            return false;
        }
    }
    true
}

/// Write these bytes into `dir` under the conflict-copy name for `scene`. Two
/// clashes in the same minute get "… 2", "… 3": a parked version must never
/// land on top of another one.
fn park(dir: &Path, scene: &Path, bytes: &[u8], when: DateTime<Local>) -> Result<PathBuf> {
    fs::create_dir_all(dir)?;
    let name = scene.file_name().context("missing scene name")?;
    let staged = atomic::stage_like(&dir.join(name), bytes, scene)?;
    let result = publish_parked(dir, scene, when, |copy| atomic::publish_new(&staged, copy));
    if let Ok(copy) = &result {
        atomic::sync_parent(copy);
    } else {
        let _ = fs::remove_file(staged);
    }
    result
}

fn publish_parked(
    dir: &Path,
    scene: &Path,
    when: DateTime<Local>,
    publish: impl Fn(&Path) -> std::io::Result<()>,
) -> Result<PathBuf> {
    let part = |s: Option<&std::ffi::OsStr>, or: &str| {
        s.map(|s| s.to_string_lossy().to_string())
            .unwrap_or_else(|| or.into())
    };
    let stem = part(scene.file_stem(), "scene");
    let ext = part(scene.extension(), "md");
    let machine = names::cut(&crate::resume::machine_name(), 40);
    let from = format!(" (from {machine}, {})", when.format("%Y-%m-%d %H-%M"));
    fs::create_dir_all(dir).with_context(|| format!("creating {}", dir.display()))?;
    // The longest name a disk takes, in bytes: 255 nearly everywhere, 143 in
    // an encrypted home on Linux. The scene's own name may use all of it.
    let mut room = 255;
    let mut n = 1;
    loop {
        let tail = match n {
            1 => format!("{from}.{ext}"),
            n => format!("{from} {n}.{ext}"),
        };
        let stem = names::cut(&stem, room.max(tail.len()) - tail.len());
        let copy = dir.join(format!("{stem}{tail}"));
        match publish(&copy) {
            Ok(()) => return Ok(copy),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => n += 1,
            Err(e) if e.kind() == std::io::ErrorKind::InvalidFilename && room > 143 => room = 143,
            Err(e) => return Err(e.into()),
        }
    }
}

/// A scene that vanished from disk (deleted or moved by something else) while
/// this session still had unsaved words in it. Writing them back to the old
/// path would resurrect a file someone meant to remove, so they go to the
/// book's trash instead, under the conflict-copy name: on screen, and nothing
/// lost.
pub fn park_in_trash(root: &Path, scene: &Path, text: &str) -> Result<PathBuf> {
    park(
        &crate::project::own_dir(root, "trash")?,
        scene,
        text.as_bytes(),
        Local::now(),
    )
}

// ── other programs' conflict copies ─────────────────────────────────

/// Who left a conflict copy beside a scene. Grimoire parks its own; every
/// sync app has its own way of keeping the version that lost, and each one
/// is that app telling you two devices wrote the same scene.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    Grimoire,
    Dropbox,
    PCloud,
    Box,
    OneDrive,
    ICloud,
    Syncthing,
    GoogleDrive,
    /// A numbered copy ("Scene (1)") from a sync app that couldn't be told
    /// apart from its neighbours by the name alone.
    SyncApp,
}

impl Source {
    /// The program, as a person would name it.
    pub fn name(self) -> &'static str {
        match self {
            Source::Grimoire => "Grimoire",
            Source::Dropbox => "Dropbox",
            Source::PCloud => "pCloud",
            Source::Box => "Box",
            Source::OneDrive => "OneDrive",
            Source::ICloud => "iCloud",
            Source::Syncthing => "Syncthing",
            Source::GoogleDrive => "Google Drive",
            Source::SyncApp => "your sync app",
        }
    }

    /// The tag the tree shows where a word count would be.
    pub fn label(self) -> &'static str {
        match self {
            Source::Grimoire => "parked copy",
            Source::Dropbox => "Dropbox copy",
            Source::PCloud => "pCloud copy",
            Source::Box => "Box copy",
            Source::OneDrive => "OneDrive copy",
            Source::ICloud => "iCloud copy",
            Source::Syncthing => "Syncthing copy",
            Source::GoogleDrive => "Google Drive copy",
            Source::SyncApp => "sync copy",
        }
    }
}

/// A conflict copy of another file in the same folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CopyOf {
    pub source: Source,
    /// The original's file stem: "01-Scene-One".
    pub original: String,
    /// What the copy's name adds after the original's stem, kept as it is
    /// when the original is renamed or moved, so the copy follows it:
    /// " (Ada's conflicted copy 2026-09-25)".
    pub suffix: String,
}

/// Which sync app a book lives in, from the folders around it, for the
/// copies whose names several apps share ("Scene (1)", "… conflicted copy").
pub fn provider_of(path: &Path) -> Option<Source> {
    path.ancestors().find_map(|a| {
        let name = a.file_name()?.to_string_lossy().to_string();
        let lower = name.to_lowercase();
        if lower == "dropbox" || lower.starts_with("dropbox (") || lower.starts_with("dropbox-") {
            Some(Source::Dropbox)
        } else if lower == "box" || lower == "box drive" || lower.starts_with("box-box") {
            Some(Source::Box)
        } else if lower == "google drive"
            || lower == "my drive"
            || lower.starts_with("googledrive-")
        {
            Some(Source::GoogleDrive)
        } else if lower == "pclouddrive" || lower == "pcloud drive" || lower == "pcloud sync" {
            Some(Source::PCloud)
        } else if lower.starts_with("onedrive") {
            Some(Source::OneDrive)
        } else if lower == "mobile documents" || lower == "icloud drive" || lower == "iclouddrive" {
            Some(Source::ICloud)
        } else {
            None
        }
    })
}

/// Is `stem.md` in `dir` a conflict copy, and of what? `stems` are the `.md`
/// files there ([`md_stems`]), and `hint` is [`provider_of`] the book. A copy
/// of a copy resolves to the first original.
///
/// The unmistakable names ("… conflicted copy …", ".sync-conflict-…") always
/// count. The ones that could be a title of their own ("Part (1)", "Letter 2",
/// "Draft-V2") only do beside the file they'd be a copy of, and when it has a
/// number (two scenes never share one) or most of the same words: a second
/// letter is a scene, and has to be counted, exported and left alone.
pub fn copy_of(
    dir: &Path,
    stem: &str,
    stems: &HashSet<String>,
    hint: Option<Source>,
) -> Option<CopyOf> {
    let version_of = |base: &str| {
        let text = |stem: &str| match probe(&dir.join(format!("{stem}.md"))) {
            Probe::Bytes(b) => String::from_utf8_lossy(&b).into_owned(),
            _ => String::new(),
        };
        stems.contains(base)
            && (crate::titles::order_number(base).is_some()
                || crate::alike::same_scene(&text(stem), &text(base)))
    };
    let mut base = stem;
    let mut outer = None;
    while let Some((source, shorter)) = strip_once(base, &version_of, hint) {
        outer.get_or_insert(source);
        base = shorter;
    }
    let source = outer?;
    Some(CopyOf {
        source,
        original: base.to_string(),
        suffix: stem[base.len()..].to_string(),
    })
}

/// The conflict copy at `path`, judged against the files beside it.
pub fn copy_of_path(path: &Path) -> Option<CopyOf> {
    if path.extension().and_then(|e| e.to_str()) != Some("md") {
        return None;
    }
    let (dir, stem) = (path.parent()?, path.file_stem()?.to_string_lossy());
    copy_of(dir, &stem, &md_stems(dir), provider_of(path))
}

/// The stems of the `.md` files in `dir`, hidden ones left out.
pub fn md_stems(dir: &Path) -> HashSet<String> {
    fs::read_dir(dir)
        .map(|rd| {
            rd.flatten()
                .map(|e| e.path())
                .filter(|p| p.extension().and_then(|e| e.to_str()) == Some("md"))
                .filter_map(|p| p.file_stem().map(|s| s.to_string_lossy().to_string()))
                .filter(|s| !s.starts_with('.'))
                .collect()
        })
        .unwrap_or_default()
}

/// Every conflict copy of the scene at `path`, beside it on disk, with what
/// makes each one a copy.
pub fn copies_of(path: &Path) -> Vec<(PathBuf, CopyOf)> {
    let (Some(dir), Some(stem)) = (path.parent(), path.file_stem()) else {
        return Vec::new();
    };
    let stem = stem.to_string_lossy().to_string();
    let stems = md_stems(dir);
    let hint = provider_of(path);
    let mut out: Vec<(PathBuf, CopyOf)> = stems
        .iter()
        .filter(|s| **s != stem)
        .filter_map(|s| {
            copy_of(dir, s, &stems, hint)
                .filter(|c| c.original == stem)
                .map(|c| (dir.join(format!("{s}.md")), c))
        })
        .collect();
    out.sort_by(|a, b| a.0.cmp(&b.0));
    out
}

/// One layer of copy-naming taken off the end of `stem`, if there is one.
/// `beside` settles the names that could be a title: is this shorter one the
/// original?
fn strip_once<'a>(
    stem: &'a str,
    beside: &dyn Fn(&str) -> bool,
    hint: Option<Source>,
) -> Option<(Source, &'a str)> {
    // Grimoire's own: "<scene> (from <machine>, <when>)", maybe " 2" after.
    if let Some(i) = stem.rfind(" (from ") {
        let tail = stem[i + 7..].trim_end_matches(|c: char| c.is_ascii_digit());
        let tail = tail.trim_end();
        if tail.ends_with(')') && tail.contains(", ") && i > 0 {
            return Some((Source::Grimoire, &stem[..i]));
        }
    }
    // Syncthing: "<name>.sync-conflict-20260925-140233-ABCDEFG".
    if let Some(i) = stem.rfind(".sync-conflict-") {
        let rest = &stem[i + ".sync-conflict-".len()..];
        let parts: Vec<&str> = rest.split('-').collect();
        if parts.len() >= 3
            && parts[0].len() == 8
            && parts[0].chars().all(|c| c.is_ascii_digit())
            && parts[1].len() == 6
            && parts[1].chars().all(|c| c.is_ascii_digit())
            && i > 0
        {
            return Some((Source::Syncthing, &stem[..i]));
        }
    }
    // pCloud and Google Drive's bracketed tags.
    for (tag, source) in [
        (" [conflicted]", Source::PCloud),
        ("[conflicted]", Source::PCloud),
        (" [Conflict]", Source::GoogleDrive),
        ("[Conflict]", Source::GoogleDrive),
        (".conflicted", Source::PCloud),
    ] {
        if let Some(base) = stem.strip_suffix(tag).filter(|b| !b.is_empty()) {
            return Some((source, base));
        }
    }
    // Google Drive: "<name>_conf(1)".
    if let Some(i) = stem.rfind("_conf(")
        && stem.ends_with(')')
        && stem[i + 6..stem.len() - 1]
            .chars()
            .all(|c| c.is_ascii_digit())
        && stem.len() > i + 7
        && i > 0
    {
        return Some((Source::GoogleDrive, &stem[..i]));
    }
    // "<name> (…)": the tag inside the last parentheses says who.
    if stem.ends_with(')')
        && let Some(i) = stem.rfind(" (")
        && i > 0
    {
        let base = &stem[..i];
        let inner = &stem[i + 2..stem.len() - 1];
        let lower = inner.to_lowercase();
        if lower.contains("conflicted copy") {
            // Dropbox's shape; Box names the same way in some versions.
            let source = if hint == Some(Source::Box) {
                Source::Box
            } else {
                Source::Dropbox
            };
            return Some((source, base));
        }
        if lower.contains("copie en conflit") {
            return Some((Source::Dropbox, base));
        }
        let plain = lower
            .trim_end_matches(|c: char| c.is_ascii_digit())
            .trim_end();
        if matches!(
            plain,
            "case conflict" | "unicode encoding conflict" | "whitespace conflict"
        ) {
            return Some((Source::Dropbox, base));
        }
        if plain == "conflicted" {
            return Some((Source::PCloud, base));
        }
        // Ambiguous: only beside the original.
        if !inner.is_empty() && inner.chars().all(|c| c.is_ascii_digit()) && beside(base) {
            let source = match hint {
                Some(s @ (Source::Box | Source::GoogleDrive)) => s,
                _ => Source::SyncApp,
            };
            return Some((source, base));
        }
        if inner.contains('@') && !inner.contains(' ') && beside(base) {
            return Some((Source::Box, base));
        }
    }
    // iCloud: "<name> 2", beside the original.
    if let Some(i) = stem.rfind(' ') {
        let n = &stem[i + 1..];
        if !n.is_empty()
            && n.len() <= 3
            && n.chars().all(|c| c.is_ascii_digit())
            && n != "0"
            && n != "1"
            && i > 0
            && beside(&stem[..i])
        {
            return Some((Source::ICloud, &stem[..i]));
        }
    }
    // OneDrive: "<name>-DEVICENAME", beside the original. A device name is
    // how Windows spells a computer: capitals and digits, up to fifteen, so
    // an ordinary title word ("-One") never reads as one.
    for (i, _) in stem.match_indices('-').rev() {
        let device = &stem[i + 1..];
        let looks = (2..=15).contains(&device.len())
            && device
                .chars()
                .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '-')
            && device.chars().any(|c| c.is_ascii_uppercase())
            && !device.starts_with('-')
            && (device.len() >= 5 || device.chars().any(|c| c.is_ascii_digit()));
        if looks && i > 0 && beside(&stem[..i]) {
            return Some((Source::OneDrive, &stem[..i]));
        }
    }
    None
}

/// The shape a parked version has: Grimoire's own "<scene> (from <machine>,
/// <when>).md", or any sync app's conflict copy of a file beside it.
pub fn is_conflict_copy(path: &Path) -> bool {
    copy_of_path(path).is_some()
}

/// Put a parked version away once the writer has settled the conflict: into
/// the book's trash, never deleted. It refuses anything that is not a
/// conflict copy, so a bug in a front end can never ask this to remove a
/// scene. Returns where it went.
pub fn drop_conflict_copy(path: &Path) -> Result<Option<PathBuf>> {
    if !is_conflict_copy(path) {
        anyhow::bail!("{} is not a conflict copy", path.display());
    }
    if !path.exists() {
        return Ok(None);
    }
    let root = path
        .ancestors()
        .skip(1)
        .find(|a| a.join("novel.toml").is_file())
        .with_context(|| format!("{} isn't inside a book", path.display()))?;
    crate::project::trash(root, path).map(Some)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("grimoire-sync-{}-{}", tag, std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn review_a_save_between_check_and_publish_survives() {
        let root = scratch("race");
        let path = root.join("scene.md");
        fs::write(&path, "start").unwrap();
        let seen = Fingerprint::read(&path);
        BEFORE_PUBLISH.with(|cb| cb.set(Some(|p| fs::write(p, "other writing").unwrap())));
        save_guarded(&path, "my writing", seen).unwrap();
        let words: Vec<_> = fs::read_dir(&root)
            .unwrap()
            .flatten()
            .filter_map(|e| fs::read_to_string(e.path()).ok())
            .collect();
        assert!(words.contains(&"other writing".to_owned()));
        assert!(words.contains(&"my writing".to_owned()));
    }

    use crate::atomic::drive::{self, Cant};

    /// What anyone looking at the folder sees, sorted: a sync app, Obsidian,
    /// a second Grimoire.
    fn on_show(dir: &Path) -> Vec<String> {
        let mut out: Vec<String> = fs::read_dir(dir)
            .unwrap()
            .flatten()
            .map(|e| e.file_name().to_string_lossy().to_string())
            .filter(|n| !n.starts_with('.'))
            .collect();
        out.sort();
        out
    }

    fn all(dir: &Path) -> usize {
        fs::read_dir(dir).unwrap().count()
    }

    /// Drives that can't trade two files in one step, from the ones that only
    /// miss that (exFAT, SMB) to the ones with no hard links either.
    fn plain_drives() -> [(&'static str, Cant); 3] {
        let cant = Cant::default();
        [
            ("no swap", Cant { swap: true, ..cant }),
            (
                "no claim",
                Cant {
                    swap: true,
                    claim: true,
                    ..cant
                },
            ),
            (
                "no links",
                Cant {
                    swap: true,
                    claim: true,
                    link: true,
                    ..cant
                },
            ),
        ]
    }

    /// Every save used to put the version before it on show as "scene (from
    /// this-computer, …).md" for a moment: long enough for a sync app to
    /// upload it, and it stayed when the power went.
    #[test]
    fn a_save_never_shows_a_second_file() {
        let d = scratch("noshow");
        let f = d.join("scene.md");
        fs::write(&f, "morning").unwrap();
        JUST_SWAPPED.with(|cb| {
            cb.set(Some(|p| {
                assert_eq!(on_show(p.parent().unwrap()), ["scene.md"]);
                assert_eq!(fs::read_to_string(p).unwrap(), "evening");
            }))
        });
        let seen = Fingerprint::read(&f);
        assert_eq!(
            save_guarded(&f, "evening", seen).unwrap(),
            SaveOutcome::Written
        );
        assert!(JUST_SWAPPED.with(|cb| cb.take()).is_none(), "it looked");
        assert_eq!(all(&d), 1);
    }

    #[test]
    fn a_save_works_on_a_drive_that_cant_swap_files() {
        for (what, cant) in plain_drives() {
            let d = scratch("plain-drive");
            let f = d.join("scene.md");
            let _back = drive::that_cant(cant);
            let mut seen = None;
            for text in ["first", "second", "third"] {
                let out = save_guarded(&f, text, seen).unwrap_or_else(|e| panic!("{what}: {e:#}"));
                assert_eq!(out, SaveOutcome::Written, "{what}");
                assert_eq!(fs::read_to_string(&f).unwrap(), text, "{what}");
                assert_eq!(all(&d), 1, "{what}: {:?}", on_show(&d));
                seen = Some(Fingerprint::of(text));
            }
        }
    }

    /// Someone else's save lands between the check and ours, on a drive that
    /// can't swap: their words and ours both survive.
    #[test]
    fn a_race_on_a_plain_drive_keeps_both_versions() {
        for (what, cant) in plain_drives() {
            let d = scratch("plain-race");
            let f = d.join("scene.md");
            fs::write(&f, "start").unwrap();
            let seen = Fingerprint::read(&f);
            let _back = drive::that_cant(cant);
            BEFORE_PUBLISH.with(|cb| cb.set(Some(|p| fs::write(p, "other writing").unwrap())));
            let out =
                save_guarded(&f, "my writing", seen).unwrap_or_else(|e| panic!("{what}: {e:#}"));
            let words: Vec<_> = fs::read_dir(&d)
                .unwrap()
                .flatten()
                .filter_map(|e| fs::read_to_string(e.path()).ok())
                .collect();
            assert!(words.contains(&"other writing".to_owned()), "{what}");
            assert!(
                words.contains(&"my writing".to_owned())
                    || matches!(out, SaveOutcome::Conflict { .. }),
                "{what}"
            );
        }
    }

    #[test]
    fn a_scene_with_the_longest_name_saves_and_parks() {
        let d = scratch("longest");
        let f = d.join(format!(
            "{}.md",
            "a very long title ".repeat(20).get(..252).unwrap()
        ));
        fs::write(&f, "theirs").unwrap();
        let seen = Fingerprint::read(&f);
        assert_eq!(
            save_guarded(&f, "mine", seen).unwrap(),
            SaveOutcome::Written
        );
        let a = write_conflict_copy(&f, "parked").unwrap();
        let b = write_conflict_copy(&f, "parked too").unwrap();
        assert_ne!(a, b);
        for (copy, text) in [(&a, "parked"), (&b, "parked too")] {
            assert_eq!(fs::read_to_string(copy).unwrap(), text);
            assert!(is_conflict_copy(copy), "{}", copy.display());
        }
        assert_eq!(all(&d), 3);
    }

    #[cfg(unix)]
    #[test]
    fn a_linked_scene_saves_into_the_real_file() {
        let d = scratch("linked");
        fs::create_dir_all(d.join("shared")).unwrap();
        fs::create_dir_all(d.join("book")).unwrap();
        fs::write(d.join("shared/scene.md"), "old").unwrap();
        let link = d.join("book/scene.md");
        std::os::unix::fs::symlink("../shared/scene.md", &link).unwrap();
        let seen = Fingerprint::read(&link);
        save_guarded(&link, "new", seen).unwrap();
        assert!(link.symlink_metadata().unwrap().is_symlink());
        assert_eq!(
            fs::read_to_string(d.join("shared/scene.md")).unwrap(),
            "new"
        );
        // And a race is parked in the book, where the writer sees it.
        BEFORE_PUBLISH.with(|cb| cb.set(Some(|p| fs::write(p, "other writing").unwrap())));
        save_guarded(&link, "newer", Some(Fingerprint::of("new"))).unwrap();
        assert_eq!(fs::read_to_string(&link).unwrap(), "newer");
        assert_eq!(on_show(&d.join("book")).len(), 2, "the scene and the copy");
        assert_eq!(all(&d.join("shared")), 1);
    }

    #[cfg(unix)]
    #[test]
    fn a_copy_of_a_private_scene_is_private() {
        use std::os::unix::fs::PermissionsExt;
        let d = scratch("private");
        let mode = |p: &Path| fs::metadata(p).unwrap().permissions().mode() & 0o777;
        for want in [0o600, 0o640, 0o644] {
            let f = d.join(format!("scene-{want:o}.md"));
            fs::write(&f, "words").unwrap();
            fs::set_permissions(&f, fs::Permissions::from_mode(want)).unwrap();
            let copy = write_conflict_copy(&f, "other words").unwrap();
            assert_eq!(mode(&copy), want, "the copy is as open as the scene");
        }
    }

    /// A book with one scene, and a file that a save left hidden beside it.
    fn cut_short(tag: &str, scene: &str, name: &str, hidden: &[u8]) -> (PathBuf, PathBuf, PathBuf) {
        let root = scratch(tag);
        let ch = root.join("manuscript");
        fs::create_dir_all(&ch).unwrap();
        let f = ch.join("01-Gravel.md");
        fs::write(&f, scene).unwrap();
        let left = ch.join(name);
        fs::write(&left, hidden).unwrap();
        (root, f, left)
    }

    fn later(minutes: u64) -> std::time::SystemTime {
        std::time::SystemTime::now() + std::time::Duration::from_secs(minutes * 60)
    }

    /// The lights go out between the writing of a save and its rename: the
    /// newest words are in the hidden file and nowhere else.
    #[test]
    fn words_from_a_save_cut_short_come_back() {
        let old = "---\ntitle: Gravel\n---\n\nThe lot was empty.\n";
        let new = "---\ntitle: Gravel\n---\n\nThe lot was empty. Then it wasn't.\n";
        for name in [
            ".~lock.01-Gravel.md.4242.7.tmp",
            ".~lock.01-Gravel.md.4242.tmp",
            ".01-Gravel.md.saving",
        ] {
            let (root, f, left) = cut_short("cut-short", old, name, new.as_bytes());
            let back = crate::project::restore_stranded_at(&root, later(5));
            assert_eq!(back.len(), 1, "{name}: {back:?}");
            assert_eq!(fs::read_to_string(&back[0]).unwrap(), new);
            assert_eq!(
                fs::read_to_string(&f).unwrap(),
                old,
                "the scene stays as it is"
            );
            assert!(!left.exists());
            let shown = back[0].file_name().unwrap().to_string_lossy().to_string();
            assert!(shown.starts_with("01-Gravel (from "), "{shown}");
            assert!(crate::project::restore_stranded_at(&root, later(5)).is_empty());
        }
    }

    /// What a cut can do to the end of a file: zeros, half a letter, half a
    /// word. What's readable is brought back as text that opens.
    #[test]
    fn a_save_cut_in_the_middle_of_a_letter_still_opens() {
        let mut half = "The lot was empty. Then a caf\u{e9}".as_bytes().to_vec();
        half.pop();
        half.extend([0; 40]);
        let name = ".~lock.01-Gravel.md.4242.7.tmp";
        let (root, _, _) = cut_short("half", "The lot was empty.\n", name, &half);
        let back = crate::project::restore_stranded_at(&root, later(5));
        assert_eq!(back.len(), 1);
        assert_eq!(
            fs::read_to_string(&back[0]).unwrap(),
            "The lot was empty. Then a caf"
        );
    }

    /// Nothing to show when every word is in the scene or its history.
    #[test]
    fn a_leftover_with_nothing_new_is_cleared_away() {
        let scene = "The lot was empty. Then it wasn't. Rain.\n";
        let name = ".~lock.01-Gravel.md.4242.7.tmp";
        for (what, hidden) in [
            ("the same", scene.as_bytes()),
            ("less", b"The lot was empty. Rain.\n"),
            ("cut in a word", b"The lot was empty. Then it was"),
            ("nothing", b""),
            ("zeros", &[0; 64]),
        ] {
            let (root, f, left) = cut_short("nothing-new", scene, name, hidden);
            assert!(
                crate::project::restore_stranded_at(&root, later(5)).is_empty(),
                "{what}"
            );
            assert!(!left.exists(), "{what}");
            assert_eq!(fs::read_to_string(&f).unwrap(), scene);
            assert_eq!(
                fs::read_dir(f.parent().unwrap()).unwrap().count(),
                1,
                "{what}"
            );
        }
        let (root, f, left) = cut_short("in-history", "All new.\n", name, scene.as_bytes());
        crate::history::snapshot(&root, &f, scene, None).unwrap();
        assert!(crate::project::restore_stranded_at(&root, later(5)).is_empty());
        assert!(!left.exists(), "it's in the scene's history");
    }

    /// Another window's save is under way for a moment. That's its own.
    #[test]
    fn a_save_under_way_in_another_window_is_left_alone() {
        let name = ".~lock.01-Gravel.md.4242.7.tmp";
        let (root, f, left) = cut_short("under-way", "Old.\n", name, b"New words.\n");
        assert!(crate::project::restore_stranded(&root).is_empty());
        assert!(left.exists());
        assert_eq!(fs::read_to_string(&f).unwrap(), "Old.\n");
    }

    /// A long name is cut short in the hidden one. The scene is still found.
    #[test]
    fn a_save_cut_short_is_brought_back_beside_a_scene_with_a_long_name() {
        let root = scratch("cut-long");
        let ch = root.join("manuscript");
        fs::create_dir_all(&ch).unwrap();
        let f = ch.join(format!("01-{}.md", "é".repeat(124)));
        fs::write(&f, "Old.\n").unwrap();
        fs::write(atomic::temp_path(&f), "New words.\n").unwrap();
        let back = crate::project::restore_stranded_at(&root, later(5));
        assert_eq!(back.len(), 1);
        assert_eq!(fs::read_to_string(&back[0]).unwrap(), "New words.\n");
        assert_eq!(back[0].extension().unwrap(), "md");
    }

    /// Grimoire's own files at the top of a book are made again when they're
    /// needed; a copy of one is nothing to show.
    #[test]
    fn a_leftover_of_the_books_own_files_is_not_shown() {
        let root = scratch("own-files");
        fs::write(root.join("project.md"), "# Old\n").unwrap();
        fs::write(root.join(".~lock.project.md.4242.7.tmp"), "# New words\n").unwrap();
        assert!(crate::project::restore_stranded_at(&root, later(5)).is_empty());
        assert_eq!(
            fs::read_to_string(root.join("project.md")).unwrap(),
            "# Old\n"
        );
    }

    #[test]
    fn an_untouched_file_saves() {
        let d = scratch("plain");
        let f = d.join("scene.md");
        fs::write(&f, "morning version\n").unwrap();
        let seen = Fingerprint::read(&f);
        assert_eq!(
            save_guarded(&f, "evening version\n", seen).unwrap(),
            SaveOutcome::Written
        );
        assert_eq!(fs::read_to_string(&f).unwrap(), "evening version\n");
        fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn a_file_changed_elsewhere_is_never_overwritten() {
        let d = scratch("conflict");
        let f = d.join("scene.md");
        fs::write(&f, "morning version\n").unwrap();
        let seen = Fingerprint::read(&f);

        // the phone saved while this copy was open
        fs::write(&f, "the paragraph written on the sofa\n").unwrap();

        let out = save_guarded(&f, "evening version\n", seen).unwrap();
        assert_eq!(
            out,
            SaveOutcome::Conflict {
                on_disk: "the paragraph written on the sofa\n".into()
            }
        );
        // the sofa's words are still there, untouched
        assert_eq!(
            fs::read_to_string(&f).unwrap(),
            "the paragraph written on the sofa\n"
        );
        fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn an_edit_of_the_same_length_is_still_caught() {
        let d = scratch("samelen");
        let f = d.join("scene.md");
        fs::write(&f, "cat\n").unwrap();
        let seen = Fingerprint::read(&f);
        fs::write(&f, "dog\n").unwrap(); // same byte count, different words
        assert!(matches!(
            save_guarded(&f, "owl\n", seen).unwrap(),
            SaveOutcome::Conflict { .. }
        ));
        fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn a_scene_that_is_new_on_disk_writes_and_a_surprise_file_does_not() {
        let d = scratch("new");
        let f = d.join("new-scene.md");
        assert_eq!(
            save_guarded(&f, "first words\n", None).unwrap(),
            SaveOutcome::Written
        );

        let g = d.join("already-there.md");
        fs::write(&g, "someone else got here first\n").unwrap();
        assert!(matches!(
            save_guarded(&g, "first words\n", None).unwrap(),
            SaveOutcome::Conflict { .. }
        ));
        fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn two_clashes_in_one_minute_park_two_copies() {
        let d = scratch("twice");
        let f = d.join("Gravel.md");
        fs::write(&f, "theirs\n").unwrap();
        let a = write_conflict_copy(&f, "first parked\n").unwrap();
        let b = write_conflict_copy(&f, "second parked\n").unwrap();
        assert_ne!(a, b);
        assert_eq!(fs::read_to_string(&a).unwrap(), "first parked\n");
        assert_eq!(fs::read_to_string(&b).unwrap(), "second parked\n");
        assert!(is_conflict_copy(&a) && is_conflict_copy(&b));
        fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn a_file_that_is_not_utf8_still_has_a_fingerprint() {
        let d = scratch("latin1");
        let f = d.join("note.md");
        fs::write(&f, b"caf\xe9\n").unwrap();
        let fp = Fingerprint::read(&f).expect("bytes, not text");
        assert_eq!(fp, Fingerprint::of_bytes(b"caf\xe9\n"));
        fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn the_losing_version_is_kept_beside_the_scene() {
        let d = scratch("copy");
        let f = d.join("The Crossing.md");
        fs::write(&f, "what the phone wrote\n").unwrap();
        let copy = write_conflict_copy(&f, "what this machine had\n").unwrap();
        assert_eq!(
            fs::read_to_string(&copy).unwrap(),
            "what this machine had\n"
        );
        assert_eq!(fs::read_to_string(&f).unwrap(), "what the phone wrote\n");
        let name = copy.file_name().unwrap().to_string_lossy().to_string();
        assert!(name.starts_with("The Crossing (from "), "{name}");
        assert!(name.ends_with(".md"), "{name}");
        fs::remove_dir_all(&d).unwrap();
    }
}
