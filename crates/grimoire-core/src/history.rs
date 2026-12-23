//! Scene history: dated copies of a scene, kept as you work.
//!
//! Autosave writes every couple of seconds, which is far too often to keep
//! every version, so a new copy is kept at most every few minutes — plus the
//! scene as it was on disk before this session first changed it, and a copy
//! before anything drastic (restoring an old version, replacing across the
//! book). Copies live at `.grimoire/history/<scene path>/<date>_<time>.md`:
//! ordinary Markdown files, readable without Grimoire.

use anyhow::{Context, Result};
use chrono::{DateTime, Local, NaiveDateTime, TimeZone};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::project;

/// How far apart ordinary snapshots are kept.
pub const GAP: Duration = Duration::from_secs(5 * 60);

const STAMP: &str = "%Y-%m-%d_%H%M%S";

pub fn dir_for(root: &Path, scene: &Path) -> PathBuf {
    root.join(".grimoire")
        .join("history")
        .join(crate::names::nfc(&raw_rel(root, scene)))
}

/// The scene's place in the book as spelled on disk. History is kept under
/// the composed (NFC) spelling so a Mac that hands over `e` + accent and a
/// Linux machine that wrote `é` share one scene's versions; this is the
/// spelling older history may have been kept under.
fn raw_rel(root: &Path, scene: &Path) -> PathBuf {
    let rel = scene.strip_prefix(root).unwrap_or(scene);
    // Only a scene has an ending to take off. A folder called `Vol. 1` hasn't.
    if rel.extension().is_some_and(|e| e == "md") {
        rel.with_extension("")
    } else {
        rel.to_path_buf()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Version {
    pub file: PathBuf,
    pub when: DateTime<Local>,
    pub text: String,
}

impl Version {
    pub fn body(&self) -> String {
        project::split_frontmatter(&self.text).1
    }

    pub fn words(&self) -> usize {
        crate::notes::count_words(&self.body())
    }
}

/// Every kept version of a scene, newest first.
pub fn versions(root: &Path, scene: &Path) -> Vec<Version> {
    stamped(root, scene)
        .into_iter()
        .filter_map(|(file, when)| {
            let text = fs::read_to_string(&file).ok()?;
            Some(Version { file, when, text })
        })
        .collect()
}

/// The first of these that can be read, reading no more than it must.
fn newest(kept: &[(PathBuf, DateTime<Local>)]) -> Option<Version> {
    kept.iter().find_map(|(file, when)| {
        let text = fs::read_to_string(file).ok()?;
        Some(Version {
            file: file.clone(),
            when: *when,
            text,
        })
    })
}

/// Every kept version's file and time, newest first, without reading them.
fn stamped(root: &Path, scene: &Path) -> Vec<(PathBuf, DateTime<Local>)> {
    let composed = dir_for(root, scene);
    let spelled = root
        .join(".grimoire")
        .join("history")
        .join(raw_rel(root, scene));
    let mut dirs = vec![composed.clone()];
    // The other spelling only counts when it's a different folder: on a Mac
    // (and in Box) both spellings open the same one, which would list every
    // version twice.
    if spelled != composed && !crate::names::same_file(&spelled, &composed) {
        dirs.push(spelled);
    }
    let mut out: Vec<(PathBuf, DateTime<Local>, u32)> = dirs
        .iter()
        .filter_map(|d| fs::read_dir(d).ok())
        .flat_map(|rd| rd.flatten())
        .filter_map(|e| {
            let file = e.path();
            let stem = file.file_stem()?.to_string_lossy().to_string();
            // `2026-09-16_214107` or, for two in one second, `…_214107-2`.
            let mut parts = stem.splitn(4, '-');
            let stamp = parts.by_ref().take(3).collect::<Vec<_>>().join("-");
            let nth = parts.next().and_then(|n| n.parse().ok()).unwrap_or(1);
            let naive = NaiveDateTime::parse_from_str(&stamp, STAMP).ok()?;
            // An hour that the clocks skip here can have gone by elsewhere.
            let when = [naive, naive + chrono::Duration::hours(1)]
                .iter()
                .find_map(|t| Local.from_local_datetime(t).earliest())?;
            Some((file, when, nth))
        })
        .collect();
    out.sort_by(|a, b| (b.1, b.2).cmp(&(a.1, a.2)).then_with(|| b.0.cmp(&a.0)));
    out.into_iter()
        .map(|(file, when, _)| (file, when))
        .collect()
}

/// Keep a copy of `text` unless the newest copy already says exactly that, or
/// (when `gap` is given) the newest copy is more recent than the gap.
/// Returns whether a copy was written.
pub fn snapshot(root: &Path, scene: &Path, text: &str, gap: Option<Duration>) -> Result<bool> {
    snapshot_at(root, scene, text, gap, Local::now())
}

#[cfg(test)]
thread_local! {static BEFORE_HISTORY_WRITE:std::cell::Cell<Option<fn(&Path)>>=const{std::cell::Cell::new(None)};}

fn snapshot_at(
    root: &Path,
    scene: &Path,
    text: &str,
    gap: Option<Duration>,
    now: DateTime<Local>,
) -> Result<bool> {
    // Every keystroke-pause lands here: read only the newest copy, not the
    // whole history.
    let kept = stamped(root, scene);
    if newest(&kept).is_some_and(|v| v.text == text) {
        return Ok(false);
    }
    if let Some(gap) = gap {
        // The clock can have gone back since the newest one: a flight west,
        // or a laptop that had the wrong time. The last one up to now counts.
        let last = kept.iter().map(|(_, when)| *when).find(|when| *when <= now);
        let age = last.and_then(|when| now.signed_duration_since(when).to_std().ok());
        if age.is_some_and(|age| age < gap) {
            return Ok(false);
        }
    }
    crate::project::own_dir(root, "history")?;
    let dir = dir_for(root, scene);
    fs::create_dir_all(&dir).with_context(|| format!("creating {}", dir.display()))?;
    let stamp = now.format(STAMP).to_string();
    let mut file = dir.join(format!("{stamp}.md"));
    let mut n = 2;
    let staged = crate::atomic::stage_like(&file, text.as_bytes(), scene)?;
    #[cfg(test)]
    BEFORE_HISTORY_WRITE.with(|hook| {
        if let Some(other) = hook.take() {
            other(&file);
        }
    });
    loop {
        match crate::atomic::publish_new(&staged, &file) {
            Ok(()) => {
                crate::atomic::sync_parent(&file);
                break;
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
                file = dir.join(format!("{stamp}-{n}.md"));
                n += 1;
            }
            Err(e) => {
                let _ = fs::remove_file(staged);
                return Err(e).with_context(|| format!("keeping history in {}", dir.display()));
            }
        }
    }
    Ok(true)
}

/// Scenes or folders moved or were renamed: their history goes with them.
/// Several at once (a swap) go through temporary names, so two histories
/// trading places can't land on each other.
pub fn follow_all(root: &Path, renames: &[(PathBuf, PathBuf)]) {
    let staged: Vec<(PathBuf, PathBuf)> = renames
        .iter()
        .enumerate()
        .filter_map(|(i, (from, to))| {
            // Kept under the composed spelling, or under the one on disk if an
            // older Grimoire wrote it before names were normalised.
            let spelled = root
                .join(".grimoire")
                .join("history")
                .join(raw_rel(root, from));
            let old = [dir_for(root, from), spelled]
                .into_iter()
                .find(|d| d.exists())?;
            let mut tmp = old.with_file_name(format!(".moving-{i}"));
            // A crash can have left one there. It's another scene's.
            let mut n = 2;
            while tmp.symlink_metadata().is_ok() {
                tmp = old.with_file_name(format!(".moving-{i}-{n}"));
                n += 1;
            }
            fs::rename(&old, &tmp).ok()?;
            Some((tmp, dir_for(root, to)))
        })
        .collect();
    for (tmp, new) in staged {
        if let Some(parent) = new.parent() {
            let _ = fs::create_dir_all(parent);
        }
        // History already waiting at the new path belongs to something that
        // was there once and isn't now: set it aside, so this scene's own
        // history isn't stranded under a temporary name or mixed with it.
        set_aside_dir(&new);
        let _ = fs::rename(&tmp, &new);
    }
}

/// A new scene is starting at `scene`: any history left there by one that
/// used the same path before is set aside (kept, never deleted), so the new
/// scene's list starts empty.
pub fn set_aside(root: &Path, scene: &Path) {
    set_aside_dir(&dir_for(root, scene));
}

fn set_aside_dir(dir: &Path) {
    if !dir.exists() {
        return;
    }
    let name = dir
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .to_string();
    let name = crate::names::cut(&name, 200);
    let mut n = 1;
    let mut to = dir.with_file_name(format!("{name}.orphaned-{n}"));
    while to.exists() {
        n += 1;
        to = dir.with_file_name(format!("{name}.orphaned-{n}"));
    }
    let _ = fs::rename(dir, &to);
}

/// One run of a word diff, for drawing.
#[derive(Debug, Clone, PartialEq)]
pub enum Piece {
    Same(String),
    /// In the old version, gone now.
    Removed(String),
    /// New since the old version.
    Added(String),
}

/// What changed between an old version and the current text, word by word.
pub fn diff(old: &str, new: &str) -> Vec<Piece> {
    use similar::{Algorithm, ChangeTag, TextDiff};
    let d = TextDiff::configure()
        .algorithm(Algorithm::Patience)
        .timeout(Duration::from_millis(250))
        .diff_words(old, new);
    let mut out: Vec<Piece> = Vec::new();
    for c in d.iter_all_changes() {
        let v = c.value().to_string();
        let piece = match c.tag() {
            ChangeTag::Equal => Piece::Same(v),
            ChangeTag::Delete => Piece::Removed(v),
            ChangeTag::Insert => Piece::Added(v),
        };
        // Merge neighbours of the same kind so runs draw as runs.
        match (out.last_mut(), &piece) {
            (Some(Piece::Same(a)), Piece::Same(b))
            | (Some(Piece::Removed(a)), Piece::Removed(b))
            | (Some(Piece::Added(a)), Piece::Added(b)) => a.push_str(b),
            _ => out.push(piece),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    #[test]
    fn review_simultaneous_history_entries_survive() {
        let d = std::env::temp_dir().join(format!("grimoire-history-race-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(d.join("manuscript")).unwrap();
        let scene = d.join("chapter.md");
        BEFORE_HISTORY_WRITE
            .with(|hook| hook.set(Some(|path| fs::write(path, "other revision").unwrap())));
        snapshot(&d, &scene, "this revision", None).unwrap();
        let all = versions(&d, &scene);
        assert!(all.iter().any(|v| v.text == "other revision"));
        assert!(all.iter().any(|v| v.text == "this revision"));
        fs::remove_dir_all(d).unwrap();
    }

    use super::*;
    use chrono::Duration as Span;

    fn root(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("grimoire-history-{tag}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(d.join("manuscript")).unwrap();
        d
    }

    /// A scene that only its writer may read stays that way in every copy.
    #[cfg(unix)]
    #[test]
    fn a_version_of_a_private_scene_is_private() {
        use std::os::unix::fs::PermissionsExt;
        let d = root("private");
        for want in [0o600, 0o640, 0o644] {
            let scene = d.join(format!("scene-{want:o}.md"));
            fs::write(&scene, "words").unwrap();
            fs::set_permissions(&scene, fs::Permissions::from_mode(want)).unwrap();
            assert!(snapshot(&d, &scene, "words", None).unwrap());
            let kept = newest(&stamped(&d, &scene)).unwrap().file;
            let mode = fs::metadata(kept).unwrap().permissions().mode() & 0o777;
            assert_eq!(mode, want, "as open as the scene");
        }
    }

    #[test]
    fn copies_are_spaced_out_and_never_repeat_themselves() {
        let d = root("gap");
        let scene = d.join("manuscript/01-Act-One/01-Gravel.md");
        let t0 = Local.with_ymd_and_hms(2026, 9, 16, 21, 0, 0).unwrap();
        assert!(
            snapshot_at(&d, &scene, "one", Some(GAP), t0).unwrap(),
            "the first copy is always kept"
        );
        assert!(
            !snapshot_at(&d, &scene, "one two", Some(GAP), t0 + Span::seconds(30)).unwrap(),
            "too soon"
        );
        assert!(
            snapshot_at(&d, &scene, "one two", Some(GAP), t0 + Span::minutes(6)).unwrap(),
            "after the gap"
        );
        assert!(
            !snapshot_at(&d, &scene, "one two", None, t0 + Span::minutes(7)).unwrap(),
            "identical text is never kept twice"
        );
        assert!(
            snapshot_at(&d, &scene, "one two three", None, t0 + Span::minutes(7)).unwrap(),
            "no gap: kept straight away"
        );

        let v = versions(&d, &scene);
        assert_eq!(
            v.iter().map(|v| v.text.as_str()).collect::<Vec<_>>(),
            ["one two three", "one two", "one"],
            "newest first"
        );
        assert!(
            v[0].file
                .starts_with(d.join(".grimoire/history/manuscript/01-Act-One/01-Gravel"))
        );
        fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn the_newest_readable_copy_decides_without_reading_the_rest() {
        let d = root("rv-newest");
        let scene = d.join("manuscript/01-Gravel.md");
        let t = Local.with_ymd_and_hms(2026, 9, 16, 21, 0, 0).unwrap();
        snapshot_at(&d, &scene, "old", None, t).unwrap();
        snapshot_at(&d, &scene, "kept", None, t + Span::minutes(1)).unwrap();
        // The newest is something that can't be read: the one under it counts.
        let dir = dir_for(&d, &scene);
        fs::create_dir_all(dir.join(format!("{}.md", (t + Span::minutes(2)).format(STAMP))))
            .unwrap();
        let n = newest(&stamped(&d, &scene)).expect("one is readable");
        assert_eq!(n.text, "kept");
        assert!(!snapshot_at(&d, &scene, "kept", None, t + Span::minutes(3)).unwrap());
        assert_eq!(stamped(&d, &scene).len(), 3, "listed without reading");
        assert_eq!(versions(&d, &scene).len(), 2);
        fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn two_copies_in_the_same_second_both_survive() {
        let d = root("same-second");
        let scene = d.join("manuscript/01-Gravel.md");
        let t = Local.with_ymd_and_hms(2026, 9, 16, 21, 0, 0).unwrap();
        snapshot_at(&d, &scene, "a", None, t).unwrap();
        snapshot_at(&d, &scene, "b", None, t).unwrap();
        assert_eq!(versions(&d, &scene).len(), 2);
        fs::remove_dir_all(&d).unwrap();
    }

    /// Replace across the book, restore and undo can all keep a version within
    /// one second. The last one is the newest.
    #[test]
    fn versions_of_the_same_second_are_in_the_order_they_were_kept() {
        let r = root("second");
        let scene = r.join("manuscript/01-A.md");
        let now = Local.with_ymd_and_hms(2026, 9, 16, 21, 0, 0).unwrap();
        for n in 1..=12 {
            snapshot_at(&r, &scene, &format!("draft {n}\n"), None, now).unwrap();
        }
        let kept: Vec<String> = versions(&r, &scene).into_iter().map(|v| v.text).collect();
        let want: Vec<String> = (1..=12).rev().map(|n| format!("draft {n}\n")).collect();
        assert_eq!(kept, want);
        assert_eq!(newest(&stamped(&r, &scene)).unwrap().text, "draft 12\n");
    }

    /// Fly west, and the clock on the laptop goes back by hours. The writing
    /// goes on, and so does its history.
    #[test]
    fn history_goes_on_when_the_clock_goes_back() {
        let r = root("clock-back");
        let scene = r.join("manuscript/01-A.md");
        let at = |h, m| Local.with_ymd_and_hms(2026, 9, 16, h, m, 0).unwrap();
        let keep = |text: &str, now| snapshot_at(&r, &scene, text, Some(GAP), now).unwrap();
        assert!(keep("in Tokyo\n", at(21, 0)));
        assert!(!keep("in Tokyo\n", at(10, 0)), "nothing new");
        assert!(keep("in New York\n", at(10, 0)));
        assert!(!keep("a minute on\n", at(10, 1)));
        assert!(keep("six minutes on\n", at(10, 6)));
        assert_eq!(versions(&r, &scene).len(), 3);
    }

    /// A folder made in Obsidian or a file manager can have a dot in its
    /// name. That's no ending like a scene's `.md`.
    #[test]
    fn history_follows_a_folder_with_a_dot_in_its_name() {
        let r = root("dots");
        let old = r.join("manuscript/03-Vol. 1");
        let new = r.join("manuscript/04-Vol. 1");
        snapshot(&r, &old.join("01-Mr. Fox.md"), "a fox\n", None).unwrap();
        follow_all(&r, &[(old.clone(), new.clone())]);
        assert!(versions(&r, &old.join("01-Mr. Fox.md")).is_empty());
        let v = versions(&r, &new.join("01-Mr. Fox.md"));
        assert_eq!(v.len(), 1, "its history came along");
        assert_eq!(v[0].text, "a fox\n");
    }

    /// A crash in the middle of a move can leave a history under a waiting
    /// name. The next move still takes its own history along.
    #[test]
    fn history_follows_when_an_earlier_move_was_cut_short() {
        let r = root("leftover");
        let old = r.join("manuscript/01-A.md");
        let new = r.join("manuscript/02-A.md");
        snapshot(&r, &old, "words\n", None).unwrap();
        let left = r.join(".grimoire/history/manuscript/.moving-0");
        fs::create_dir_all(&left).unwrap();
        fs::write(left.join("2026-09-16_214107.md"), "of another\n").unwrap();
        follow_all(&r, &[(old, new.clone())]);
        let v = versions(&r, &new);
        assert_eq!(v.len(), 1);
        assert_eq!(v[0].text, "words\n");
        assert!(left.exists(), "nothing written over it");
    }

    /// 2:30 on a March night doesn't exist where the clocks go forward, but a
    /// version written that night somewhere else can say so.
    #[test]
    fn a_version_from_an_hour_the_clocks_skip_is_listed() {
        let r = root("skipped");
        let scene = r.join("manuscript/01-A.md");
        let dir = dir_for(&r, &scene);
        fs::create_dir_all(&dir).unwrap();
        let start = chrono::NaiveDate::from_ymd_opt(2026, 1, 1)
            .unwrap()
            .and_hms_opt(0, 30, 0)
            .unwrap();
        // None on a computer whose zone has no such night.
        let skipped = (0..365 * 24)
            .map(|h| start + chrono::Duration::hours(h))
            .find(|t| Local.from_local_datetime(t).earliest().is_none());
        let when = skipped.unwrap_or(start);
        fs::write(dir.join(format!("{}.md", when.format(STAMP))), "at night\n").unwrap();
        assert_eq!(versions(&r, &scene).len(), 1, "{when}");
    }

    #[test]
    fn history_follows_a_renamed_scene() {
        let d = root("follow");
        let from = d.join("manuscript/01-Gravel.md");
        let to = d.join("manuscript/02-Gravel.md");
        snapshot(&d, &from, "kept", None).unwrap();
        snapshot(&d, &to, "other", None).unwrap();
        // A swap: each takes the other's name, and neither history is lost.
        follow_all(
            &d,
            &[(from.clone(), to.clone()), (to.clone(), from.clone())],
        );
        assert_eq!(versions(&d, &to)[0].text, "kept");
        assert_eq!(versions(&d, &from)[0].text, "other");
        fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn history_follows_onto_a_path_that_had_history_of_its_own() {
        let d = root("follow-onto");
        let from = d.join("manuscript/01-Gravel.md");
        let to = d.join("manuscript/03-Gravel.md");
        snapshot(&d, &from, "this scene's past", None).unwrap();
        // Left behind by a scene that used to be called 03-Gravel.
        snapshot(&d, &to, "someone else's past", None).unwrap();
        follow_all(&d, &[(from.clone(), to.clone())]);
        let v = versions(&d, &to);
        assert_eq!(v.len(), 1, "only its own history");
        assert_eq!(v[0].text, "this scene's past");
        let hidden: Vec<_> = fs::read_dir(d.join(".grimoire/history/manuscript"))
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().to_string())
            .filter(|n| n.starts_with(".moving-"))
            .collect();
        assert!(hidden.is_empty(), "nothing stranded: {hidden:?}");
        fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn a_new_scene_at_an_old_path_starts_with_no_history() {
        let d = root("set-aside");
        let scene = d.join("manuscript/03-Untitled.md");
        snapshot(&d, &scene, "the deleted one's words", None).unwrap();
        set_aside(&d, &scene);
        assert!(versions(&d, &scene).is_empty());
        let kept = d.join(".grimoire/history/manuscript/03-Untitled.orphaned-1");
        assert!(kept.is_dir(), "set aside, not deleted");
        fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn the_diff_marks_what_went_and_what_came() {
        let pieces = diff("Wren ran across the lot.", "Wren crossed the lot slowly.");
        assert!(
            pieces.contains(&Piece::Removed("ran across".into()))
                || pieces
                    .iter()
                    .any(|p| matches!(p, Piece::Removed(s) if s.contains("ran")))
        );
        assert!(
            pieces
                .iter()
                .any(|p| matches!(p, Piece::Added(s) if s.contains("crossed")))
        );
        let rebuilt_new: String = pieces
            .iter()
            .filter_map(|p| match p {
                Piece::Same(s) | Piece::Added(s) => Some(s.as_str()),
                Piece::Removed(_) => None,
            })
            .collect();
        assert_eq!(rebuilt_new, "Wren crossed the lot slowly.");
    }
}
