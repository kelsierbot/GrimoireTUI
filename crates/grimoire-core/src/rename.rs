//! Another name for a scene, a note or a folder, and taking that back to the
//! letter. The number in front stays, so nothing else in the folder shifts;
//! links to it follow, and the words on the page stay the writer's.

use crate::codex::{self, matches_link};
use crate::front::{self, one_line};
use crate::project::{
    self, Follow, Followed, Kind, LinkNames, Project, book_root, clash_message, display_title,
    leading_number,
};
use crate::sync::{self, Fingerprint, SaveOutcome};
use crate::{names, titles};
use anyhow::{Context, Result, bail, ensure};
use std::fs;
use std::path::{Path, PathBuf};

/// What a rename changed, for [`rename_back`].
#[derive(Debug, Clone)]
pub struct Renamed {
    pub from: PathBuf,
    pub to: PathBuf,
    /// Files somebody has to look at: a link in them could mean two notes, or
    /// they changed on disk just now.
    pub pending: Vec<PathBuf>,
    /// The title as it was written: the entry in the front matter, or all of a
    /// folder's `.title`.
    title: Option<String>,
    /// Every file with links, as it is now and as it was.
    links: Vec<Followed>,
}

enum Title<'a> {
    Typed(&'a str),
    AsWritten(Option<&'a str>),
}

/// Rename a scene or folder where it stands. A scene's `title:` is rewritten to
/// match, because that is the name the outline shows. `ordinary` is the word
/// test of the notebook index on this desk.
pub fn rename_with_dictionary(
    path: &Path,
    name: &str,
    ordinary: &dyn Fn(&str) -> bool,
) -> Result<Renamed> {
    let name = one_line(name);
    ensure!(!name.is_empty(), "it needs a name");
    let parent = path.parent().context("that has no folder to sit in")?;
    let prefix = leading_number(path)
        .map(|n| format!("{n:02}-"))
        .unwrap_or_default();
    let ext = if path.is_dir() { "" } else { ".md" };
    let file = names::fit(parent, &prefix, &names::stem(&name), ext);
    change(path, &parent.join(file), Title::Typed(&name), &[], ordinary)
}

/// Take a rename back: file name, title and links as they were, to the letter.
/// A file written in since keeps its words, and its links follow.
pub fn rename_back(done: &Renamed, ordinary: &dyn Fn(&str) -> bool) -> Result<Renamed> {
    let title = Title::AsWritten(done.title.as_deref());
    change(&done.to, &done.from, title, &done.links, ordinary)
}

fn change(
    path: &Path,
    target: &Path,
    title: Title,
    as_they_were: &[Followed],
    ordinary: &dyn Fn(&str) -> bool,
) -> Result<Renamed> {
    let parent = target.parent().context("that has no folder to sit in")?;
    let folder = path.is_dir();
    let root = book_root(parent);
    let mut done = Renamed {
        from: path.to_path_buf(),
        to: target.to_path_buf(),
        pending: Vec::new(),
        title: written_title(path, folder),
        links: Vec::new(),
    };
    // Which names mean this note is asked before anything changes.
    let follow = match &root {
        Some(root) if !folder => links_by_name(root, path, target, &title, ordinary)?,
        _ => LinkNames::new(),
    };
    let mut moved = put_there(path, target, folder)?;
    let own = as_they_were
        .iter()
        .find(|f| now_at(&f.file, &moved) == target);
    match put_title(target, folder, &title, own) {
        Ok(own) => done.links.extend(own),
        Err(e) => {
            // All or nothing: a full disk leaves the old name and title.
            while let Some((from, to)) = moved.pop() {
                let _ = fs::rename(to, from);
            }
            return Err(e);
        }
    }
    if let Some(root) = &root
        && !(moved.is_empty() && follow.is_empty() && as_they_were.is_empty())
    {
        for was in as_they_were {
            let file = now_at(&was.file, &moved);
            if file != target {
                done.links.extend(put_back(was, file));
            }
        }
        let exact: Vec<PathBuf> = done.links.iter().map(|f| f.file.clone()).collect();
        let more = project::follow_links(root, &moved, &follow, &exact, &mut done.pending);
        done.links.extend(more);
    }
    Ok(done)
}

fn written_title(path: &Path, folder: bool) -> Option<String> {
    if folder {
        return fs::read_to_string(path.join(titles::FILE)).ok();
    }
    let raw = fs::read_to_string(path).ok()?;
    front::title_entry(&raw).map(str::to_owned)
}

/// The words of a scene under its new title. `None` when they stay the same.
fn retitled(raw: &str, title: &Title) -> Option<String> {
    let text = match title {
        Title::Typed(name) => front::retitled(raw, name),
        Title::AsWritten(entry) => front::with_title_entry(raw, (*entry)?),
    };
    text.filter(|text| text != raw)
}

/// The title of what is at `path` now. `own` is the file itself before its own
/// links followed: when nobody has written in it since, they go back in the
/// same write, and it's given as [`put_back`] gives the others.
fn put_title(
    path: &Path,
    folder: bool,
    title: &Title,
    own: Option<&Followed>,
) -> Result<Option<Followed>> {
    if folder {
        match title {
            Title::Typed(name) => titles::keep(path, name),
            Title::AsWritten(was) => titles::put_back(path, *was),
        }
        return Ok(None);
    }
    // A file that isn't UTF-8 keeps its bytes: renamed, never rewritten.
    let Ok(raw) = fs::read_to_string(path) else {
        return Ok(None);
    };
    let read = Fingerprint::of(&raw);
    let own = own.filter(|own| own.after == read);
    let before = own.and_then(|own| own.before.as_ref());
    let text = retitled(before.unwrap_or(&raw), title);
    let text = text.as_ref().or(before).unwrap_or(&raw);
    if *text != raw {
        let saved = sync::save_guarded(path, text, Some(read))?;
        ensure!(
            matches!(saved, SaveOutcome::Written),
            "another program is writing in it. Try again in a moment"
        );
    }
    let after = Fingerprint::of(text);
    Ok(own.is_some().then(|| Followed {
        file: path.to_path_buf(),
        before: before.is_some().then_some(raw),
        after,
    }))
}

/// The file under its new name, and its conflict copies with it. Every move
/// that was made, from and to.
fn put_there(path: &Path, target: &Path, folder: bool) -> Result<Vec<(PathBuf, PathBuf)>> {
    if target == path {
        return Ok(Vec::new());
    }
    let parent = target.parent().context("that has no folder to sit in")?;
    // Capitals or accents apart from a neighbour is still a collision on a Mac,
    // on Windows and in Box; only this item's own name may change case.
    let file = target.file_name().unwrap_or_default().to_string_lossy();
    if let Some(other) = names::clash(parent, &file, Some(path)) {
        bail!("{}", clash_message(&file, &other));
    }
    if target.exists() && !names::same_file(target, path) {
        bail!("{} already exists", target.display());
    }
    let copies = if folder {
        Vec::new()
    } else {
        sync::copies_of(path)
    };
    fs::rename(path, target).with_context(|| format!("renaming {}", path.display()))?;
    // A USB stick on Linux says yes to a change of capitals alone and keeps
    // the old ones: it takes them by way of another name.
    if names::listed(path) && !names::listed(target) {
        project::rename_all(&[(path.to_path_buf(), target.to_path_buf())])?;
    }
    let mut moved = vec![(path.to_path_buf(), target.to_path_buf())];
    let stem = stem_of(target);
    for (copy, c) in copies {
        let to = parent.join(format!("{stem}{}.md", c.suffix));
        if !to.exists() && fs::rename(&copy, &to).is_ok() {
            moved.push((copy, to));
        }
    }
    Ok(moved)
}

/// Where a file is after the moves.
fn now_at(file: &Path, moved: &[(PathBuf, PathBuf)]) -> PathBuf {
    let new = moved.iter().find_map(|(from, to)| {
        let below = file.strip_prefix(from).ok()?;
        Some(if below.as_os_str().is_empty() {
            to.clone()
        } else {
            to.join(below)
        })
    });
    new.unwrap_or_else(|| file.to_path_buf())
}

/// A file as it was before its links followed, unless somebody has written in
/// it since. Gives what [`rename_back`] needs to do that again.
fn put_back(was: &Followed, file: PathBuf) -> Option<Followed> {
    let now = fs::read_to_string(&file).ok()?;
    if Fingerprint::of(&now) != was.after {
        return None;
    }
    let Some(before) = &was.before else {
        return Some(Followed {
            file,
            before: None,
            after: was.after,
        });
    };
    let saved = sync::save_guarded(&file, before, Some(was.after));
    matches!(saved, Ok(SaveOutcome::Written)).then(|| Followed {
        file,
        before: Some(now),
        after: Fingerprint::of(before),
    })
}

/// What a `[[link]]` by name turns into when the note it means goes from
/// `path` to `target`.
fn links_by_name(
    root: &Path,
    path: &Path,
    target: &Path,
    title: &Title,
    ordinary: &dyn Fn(&str) -> bool,
) -> Result<LinkNames> {
    let mut follow = LinkNames::new();
    let project = Project::load(root)?;
    let entries = codex::index(&project, &project.parents(), ordinary);
    let (old_stem, new_stem) = (stem_of(path), stem_of(target));
    let anothers = |name: &str| {
        let mut others = entries.iter().filter(|e| e.note != path);
        others.any(|e| matches_link(e, name))
    };
    let another_file = |name: &str| {
        let mut others = project.nodes.iter().filter(|n| n.path != path);
        others.any(|n| n.kind == Kind::Scene && stem_of(&n.path) == name)
    };
    let Some(note) = entries.iter().find(|e| e.note == path) else {
        // A scene. Its old file name can be what a note is called, and its new
        // one another scene's: a link by that meant the other one.
        let was = anothers(&old_stem).then(|| old_stem.clone());
        let is = new_stem != old_stem && !anothers(&new_stem) && another_file(&new_stem);
        let doubtful = was.into_iter().chain(is.then_some(new_stem));
        follow.extend(doubtful.map(|name| (name, None)));
        return Ok(follow);
    };
    let raw = fs::read_to_string(path).unwrap_or_default();
    let raw = retitled(&raw, title).unwrap_or(raw);
    let front = front::split(&raw).0;
    let new_title = display_title(target, front);
    let still = codex::names_of(&new_title, front, ordinary);
    let place = target
        .strip_prefix(root)?
        .with_extension("")
        .to_string_lossy()
        .replace('\\', "/");

    let names = note.names.iter().chain([&note.title, &old_stem]);
    for name in names {
        // With a slash it's a path to whoever reads the link.
        if name.contains('/') {
            continue;
        }
        let goes = if anothers(name) {
            None
        } else if *name == old_stem {
            // By the name of the file, as other apps link.
            let said_the_title = old_stem == note.title && new_stem != new_title;
            let to = if anothers(&new_stem) {
                &place
            } else {
                &new_stem
            };
            Some(Follow {
                place: to.clone(),
                bare: to.clone(),
                label: said_the_title.then(|| new_title.clone()),
            })
        } else if still.contains(name) {
            // A nickname is still a nickname, and it's a word on the page.
            continue;
        } else {
            let by_title = *name == note.title;
            let says = if by_title { &new_title } else { name };
            let in_a_link = !says.contains(['[', ']', '|', '#', '/', '\\']);
            Some(if by_title && in_a_link && !anothers(says) {
                Follow {
                    place: place.clone(),
                    bare: says.clone(),
                    label: None,
                }
            } else {
                Follow {
                    place: place.clone(),
                    bare: place.clone(),
                    label: (!says.contains(['[', ']'])).then(|| says.clone()),
                }
            })
        };
        follow.insert(name.clone(), goes);
    }
    // A name it gets that something else has: those links meant the other one.
    for name in still.iter().chain([&new_title, &new_stem]) {
        let had = note.names.contains(name) || [&note.title, &old_stem].contains(&name);
        if !had && (anothers(name) || another_file(name)) {
            follow.insert(name.clone(), None);
        }
    }
    Ok(follow)
}

fn stem_of(path: &Path) -> String {
    let stem = path.file_stem().unwrap_or_default();
    stem.to_string_lossy().into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::atomic::drive;
    use crate::dice::{Dice, many};
    use std::collections::BTreeMap;

    type Files = BTreeMap<PathBuf, Vec<u8>>;

    /// Every file of the book, but for the desk's own.
    fn files(root: &Path) -> Files {
        let mut out = Files::new();
        let mut dirs = vec![root.to_path_buf()];
        while let Some(dir) = dirs.pop() {
            for e in fs::read_dir(&dir).unwrap().flatten() {
                if e.file_name() == ".grimoire" {
                    continue;
                }
                if e.path().is_dir() {
                    dirs.push(e.path());
                } else {
                    out.insert(e.path(), fs::read(e.path()).unwrap());
                }
            }
        }
        out
    }

    /// The same files with the same bytes, or what's different.
    fn same(now: &Files, want: &Files, when: &str) {
        let only = |a: &Files, b: &Files| -> Vec<(PathBuf, String)> {
            let odd = a.iter().filter(|(p, words)| b.get(*p) != Some(words));
            odd.map(|(p, words)| (p.clone(), String::from_utf8_lossy(words).into_owned()))
                .collect()
        };
        let (more, less) = (only(now, want), only(want, now));
        assert!(
            more.is_empty() && less.is_empty(),
            "{when}\n now: {more:#?}\nwant: {less:#?}"
        );
    }

    const WORDS: &[&str] = &[
        "Wren", "Hale", "the", "Ferryman", "of", "Low", "Tide", "Élan", "O'Neil", "#2", "a/b",
        "x|y", "[odd]", "Ada:", "東京", "\"so\"", "10", "low", "...", "Mara", "Vess", "Pier",
    ];

    fn name(d: &mut Dice) -> String {
        let n = 1 + d.below(3);
        let words: Vec<&str> = (0..n).map(|_| *d.pick(WORDS)).collect();
        words.join(" ")
    }

    /// A file of a scene or a note: its name in `dir` and its front matter.
    fn write_one(d: &mut Dice, dir: &Path, at: usize) -> PathBuf {
        let title = name(d);
        let stem = match d.below(4) {
            0 => format!("{at:02}-{}", names::stem(&title)),
            1 => format!("{at} {}", names::stem(&name(d))),
            2 => names::stem(&title),
            _ => format!("{at:02}-Opening"),
        };
        let path = dir.join(format!("{stem}.md"));
        let also = format!("aliases: [{}, Bird{at}]\n", names::stem(&name(d)));
        let front = match d.below(5) {
            0 => String::new(),
            1 => format!("---\r\n# mine\r\ntitle: 'It''s {at}' # for now\r\n---\r\n"),
            2 => format!("---\ntitle: >-\n  Two\n  lines {at}\n{also}---\n\n"),
            3 => format!(
                "---\n{also}title: {}\npov: [[Bird1]]\n---\n",
                front::quoted(&title)
            ),
            _ => format!("---\ntitle: {}\n---\n\n", front::quoted(&title)),
        };
        fs::write(&path, front).unwrap();
        path
    }

    /// Prose with links by every name there is, and some by names of nobody.
    fn prose(d: &mut Dice, root: &Path, all: &[PathBuf]) -> String {
        let mut text = String::new();
        for _ in 0..d.below(7) {
            let about = d.pick(all).clone();
            let raw = fs::read_to_string(&about).unwrap();
            let front = front::split(&raw).0;
            let title = display_title(&about, front);
            let rel = about.strip_prefix(root).unwrap().with_extension("");
            let target = match d.below(6) {
                0 => title,
                1 => stem_of(&about),
                2 => rel.to_string_lossy().replace('\\', "/"),
                3 => format!("Bird{}", 1 + d.below(4)),
                4 => title.split(' ').next().unwrap_or("").to_string(),
                _ => name(d),
            };
            let tail = *d.pick(&["", "", "", "|her", "#Top", "#Top|him", ".md", "|", " "]);
            text += &format!("She paid [[{target}{tail}]] twice");
            text += d.pick(&[", ", ".\n\n", " [[", "]] ", "\r\n"]);
        }
        text
    }

    /// The prose around the links, and each link: its target and what it shows.
    fn parts(text: &str) -> (Vec<String>, Vec<(String, String)>) {
        let (mut around, mut links) = (Vec::new(), Vec::new());
        let mut rest = text;
        while let Some((before, after)) = rest.split_once("[[") {
            let Some((inner, after)) = after.split_once("]]") else {
                break;
            };
            around.push(before.to_string());
            let target = inner.split(['|', '#']).next().unwrap().to_string();
            let shown = inner.split_once('|').map_or(&*target, |(_, label)| label);
            links.push((target.clone(), shown.to_string()));
            rest = after;
        }
        around.push(rest.to_string());
        (around, links)
    }

    /// The notes a link could mean, by any of their names.
    fn notes_meant(root: &Path, target: &str, notes: &[codex::Entry]) -> Vec<PathBuf> {
        let link = format!("[[{target}|x]]");
        let by_path = target.contains('/');
        let bare = target.trim();
        let bare = bare.strip_suffix(".md").unwrap_or(bare);
        let all = notes.iter().filter(|e| {
            let one = std::slice::from_ref(*e);
            codex::link_at_root(&link, 3, one, by_path.then_some(root)).is_some()
                || !by_path && e.title == bare
        });
        all.map(|e| e.note.clone()).collect()
    }

    /// The files a link could mean the way other apps see it: by path or by
    /// file name.
    fn files_meant(root: &Path, target: &str, all: &Files) -> Vec<PathBuf> {
        let bare = target.trim();
        let bare = bare.strip_suffix(".md").unwrap_or(bare);
        let files = all
            .keys()
            .filter(|p| p.extension().is_some_and(|e| e == "md"));
        let named = files.filter(|p| **p == root.join(format!("{bare}.md")) || stem_of(p) == bare);
        named.cloned().collect()
    }

    fn notes(root: &Path) -> Vec<codex::Entry> {
        let p = Project::load(root).unwrap();
        codex::index(&p, &p.parents(), &|w| w == "Low")
    }

    #[test]
    fn a_rename_that_cant_be_finished_leaves_the_words_and_says_so() {
        let root =
            std::env::temp_dir().join(format!("grimoire-rename-full-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let write = |path: &str, text: &str| {
            let path = root.join(path);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(&path, text).unwrap();
            path
        };
        write("novel.toml", "title = \"Drift\"\n");
        let scene = write(
            "manuscript/01-One/01-Tide.md",
            "[[Ada Quill]] paid [[Bo]].\n",
        );
        let note = write(
            "characters/01-Ada-Quill.md",
            "---\ntitle: \"Ada Quill\"\n---\n\nOwes [[Bo]].\n",
        );
        let plain = write("characters/Bo.md", "Lends.\n");
        let before = files(&root);
        let rename = |path: &Path, name: &str| rename_with_dictionary(path, name, &|_| false);
        {
            let _back = drive::that_cant(drive::Cant {
                room: true,
                ..Default::default()
            });
            rename(&note, "Vess Hale").unwrap_err();
            same(&files(&root), &before, "a full disk");
            // No title to write, so it has its new name, and the desk can say
            // which links couldn't follow.
            let mut done = rename(&plain, "Finch").unwrap();
            done.pending.sort();
            assert_eq!(done.pending, [note.clone(), scene.clone()]);
            fs::rename(&done.to, &plain).unwrap();
            same(&files(&root), &before, "a full disk and links");
        }
        // Words that another program writes in it at that moment stay, also
        // where a drive can't trade the two files' places.
        let _back = drive::that_cant(drive::Cant {
            swap: true,
            ..Default::default()
        });
        sync::BEFORE_PUBLISH.with(|cb| cb.set(Some(|p| fs::write(p, "Theirs.").unwrap())));
        let e = rename(&note, "Vess Hale").unwrap_err();
        assert!(
            project::short_reason(&e).contains("another program"),
            "{e:#}"
        );
        let now = files(&root);
        assert_eq!(now[&note], b"Theirs.");
        assert_eq!(now[&scene], before[&scene]);
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn renames_keep_the_words_and_what_every_link_means() {
        let books = if cfg!(windows) { 200 } else { 500 };
        many(books, |seed, d| {
            let root =
                std::env::temp_dir().join(format!("grimoire-rename-{}-{seed}", std::process::id()));
            let _ = fs::remove_dir_all(&root);
            let one = root.join("manuscript/01-One");
            let dirs = [
                one.clone(),
                root.join("manuscript/2 Pier"),
                root.join("characters"),
            ];
            let mut all = Vec::new();
            for dir in &dirs {
                fs::create_dir_all(dir).unwrap();
                for at in 1..=2 + d.below(2) {
                    all.push(write_one(d, dir, at));
                }
            }
            for path in all.clone() {
                let text = fs::read_to_string(&path).unwrap() + &prose(d, &root, &all);
                fs::write(path, text).unwrap();
            }
            for turn in 0..6 {
                let before = files(&root);
                let was = notes(&root);
                let mut can: Vec<PathBuf> = before.keys().cloned().collect();
                can.retain(|p| p.extension().is_some_and(|e| e == "md"));
                can.extend(
                    fs::read_dir(root.join("manuscript"))
                        .unwrap()
                        .map(|e| e.unwrap().path()),
                );
                let path = d.pick(&can).clone();
                // Its own title once more, another one's, or one that nothing
                // else has.
                let new = if d.often(10) {
                    display_title(&path, None)
                } else if d.often(20) {
                    display_title(d.pick(&can), None)
                } else {
                    format!("{} Q{turn}", name(d))
                };
                let copies = sync::copies_of(&path);
                let Ok(done) = rename_with_dictionary(&path, &new, &|w| w == "Low") else {
                    assert_eq!(
                        files(&root),
                        before,
                        "{seed}: a refused rename changed something"
                    );
                    continue;
                };
                let after = files(&root);
                let is = notes(&root);
                // The conflict copies come along.
                let mut moved = vec![(done.from.clone(), done.to.clone())];
                moved.extend(copies.into_iter().map(|(copy, of)| {
                    let name = format!("{}{}.md", stem_of(&done.to), of.suffix);
                    (copy, done.to.with_file_name(name))
                }));
                assert_eq!(
                    before.len(),
                    after.keys().filter(|p| !p.ends_with(titles::FILE)).count()
                        + before.keys().filter(|p| p.ends_with(titles::FILE)).count(),
                    "{seed}/{turn}: {:#?} {:#?}",
                    before.keys(),
                    after.keys()
                );
                for (file, words) in &before {
                    if file.ends_with(titles::FILE) {
                        continue;
                    }
                    let now = &after[&now_at(file, &moved)];
                    let (old, new) = (
                        String::from_utf8(words.clone()).unwrap(),
                        String::from_utf8(now.clone()).unwrap(),
                    );
                    let say = format!(
                        "{seed}/{turn}: {} → {}\n{old}\n->\n{new}",
                        path.display(),
                        done.to.display()
                    );
                    let (old, new) = if *file == path {
                        let title = |t: &str| front::title_entry(t).map(str::to_owned);
                        let (Some(a), Some(_)) = (title(&old), title(&new)) else {
                            assert_eq!(title(&old), title(&new), "{say}");
                            continue;
                        };
                        (old, front::with_title_entry(&new, &a).unwrap())
                    } else {
                        (old, new)
                    };
                    let ((around, links), (around_now, links_now)) = (parts(&old), parts(&new));
                    assert_eq!(around, around_now, "{say}");
                    assert_eq!(links.len(), links_now.len(), "{say}");
                    for ((target, shown), (target_now, shown_now)) in links.iter().zip(&links_now) {
                        let mut meant = notes_meant(&root, target, &was);
                        let by_note = !meant.is_empty();
                        if !by_note {
                            meant = files_meant(&root, target, &before);
                        }
                        let ask = done.pending.contains(&now_at(file, &moved));
                        let kept = target == target_now;
                        if let [meant] = &meant[..] {
                            let mean = if by_note {
                                notes_meant(&root, target_now, &is)
                            } else {
                                files_meant(&root, target_now, &after)
                            };
                            let still = mean == [now_at(meant, &moved)];
                            assert!(still || kept && ask, "[[{target}]] means {mean:?} {say}");
                        } else {
                            assert!(kept, "[[{target}]] {say}");
                        }
                        let gone = |m: &PathBuf| moved.iter().any(|(from, _)| m.starts_with(from));
                        let named = meant.iter().any(gone);
                        // What it shows is the new name, or it's as it was.
                        assert!(
                            shown == shown_now || named && shown == target,
                            "[[{target}]] shows {shown_now}: {say}"
                        );
                    }
                }
                if d.often(70) {
                    let say = format!("{seed}/{turn}: {} \"{new}\"", path.display());
                    let back = rename_back(&done, &|w| w == "Low").unwrap();
                    same(&files(&root), &before, &format!("undo {say}"));
                    if d.often(60) {
                        rename_back(&back, &|w| w == "Low").unwrap();
                        same(&files(&root), &after, &format!("redo {say}"));
                    }
                }
            }
            fs::remove_dir_all(&root).unwrap();
        });
    }
}
