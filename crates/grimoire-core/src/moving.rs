//! The order of things in a folder, and moving one of them.
//!
//! Order lives in the number a name starts with (`02-The-Crossing.md`), so a
//! move is a set of renames. It's worked out from the order the writer will
//! see, and every name that already says the right thing stays as it is.

use crate::manuscript::{Section, section_of};
use crate::project::{Area, Kind, Project, apply_moves, rewrite_links, with_copies};
use crate::walk::Trail;
use crate::{names, sync, titles};
use anyhow::{Context, Result, bail};
use std::cmp::Ordering;
use std::fs;
use std::iter::Peekable;
use std::path::{Path, PathBuf};

/// What a move did on disk: every rename (old path → new path), where the
/// moved item ended up, and how many files had links rewritten. The moved
/// item's own rename comes first, so taking the move back can show it.
#[derive(Debug, Clone, PartialEq)]
pub struct Moved {
    /// Renames that came before the others: the folder it was in got another
    /// number to make room for it. Mostly there are none.
    pub room: Vec<(PathBuf, PathBuf)>,
    pub renames: Vec<(PathBuf, PathBuf)>,
    pub target: PathBuf,
    pub links: usize,
}

impl Moved {
    /// The renames as they were done, one group after the other. None at all
    /// when it was there already.
    pub fn batches(&self) -> Vec<Vec<(PathBuf, PathBuf)>> {
        let all = [&self.room, &self.renames];
        let done = all.into_iter().filter(|b| !b.is_empty());
        done.cloned().collect()
    }
}

/// What the tree orders in a folder: subfolders and `.md` files, nothing
/// hidden — and no conflict copies, which aren't places in the book but
/// versions of one, and travel with their original (see [`with_copies`]).
pub(crate) fn tree_entries(dir: &Path) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = fs::read_dir(dir)
        .map(|rd| {
            rd.flatten()
                .filter(|e| !e.file_name().to_string_lossy().starts_with('.'))
                .map(|e| e.path())
                .filter(|p| p.is_dir() || p.extension().and_then(|s| s.to_str()) == Some("md"))
                .collect()
        })
        .unwrap_or_default();
    let stems = sync::md_stems(dir);
    let hint = sync::provider_of(dir);
    v.retain(|p| {
        p.is_dir()
            || p.file_stem()
                .is_none_or(|s| sync::copy_of(dir, &s.to_string_lossy(), &stems, hint).is_none())
    });
    v.sort_by(|a, b| order_names(&name_of(a), &name_of(b)));
    v
}

fn name_of(path: &Path) -> String {
    path.file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .to_string()
}

/// The order of things in a folder, everywhere the book decides it: by the
/// leading number as a number (so `100-` comes after `99-`, not after `10-`),
/// then by name. Anything without a number comes after the numbered ones.
pub fn order_names(a: &str, b: &str) -> Ordering {
    let number = |s: &str| -> Option<u128> {
        let end = s.find(|c: char| !c.is_ascii_digit()).unwrap_or(s.len());
        s[..end].parse().ok()
    };
    match (number(a), number(b)) {
        (Some(x), Some(y)) => x.cmp(&y).then_with(|| by_name(a, b)),
        (Some(_), None) => Ordering::Less,
        (None, Some(_)) => Ordering::Greater,
        (None, None) => by_name(a, b),
    }
}

/// Two names as a person puts them in order, and as every file manager shows
/// them: `Chapter 2` before `Chapter 10`, `ash` before `Birch`, `Letter`
/// before `Letter 2`. A book brought in from another app often has no numbers
/// in front, and its order is all in its names.
fn by_name(a: &str, b: &str) -> Ordering {
    let plain = |s: &str| {
        let s = names::fold(s.strip_suffix(".md").unwrap_or(s));
        s.replace(['-', '_'], " ")
    };
    let (x, y) = (plain(a), plain(b));
    let (mut left, mut right) = (x.chars().peekable(), y.chars().peekable());
    loop {
        let (l, r) = match (left.peek().copied(), right.peek().copied()) {
            (None, None) => return a.cmp(b),
            (l, r) => (l, r),
        };
        let digit = |c: Option<char>| c.is_some_and(|c| c.is_ascii_digit());
        let order = if digit(l) && digit(r) {
            let (l, r) = (digits(&mut left), digits(&mut right));
            l.len().cmp(&r.len()).then_with(|| l.cmp(&r))
        } else {
            left.next();
            right.next();
            l.cmp(&r)
        };
        if order != Ordering::Equal {
            return order;
        }
    }
}

/// The number that starts here, as it is read: without the noughts in front.
fn digits(chars: &mut Peekable<std::str::Chars>) -> String {
    let mut n = String::new();
    while let Some(c) = chars.next_if(char::is_ascii_digit) {
        if !(n.is_empty() && c == '0') {
            n.push(c);
        }
    }
    n
}

/// `07-Low-Tide.md` → (7, 2, "Low-Tide.md").
pub(crate) fn split_number(path: &Path) -> Option<(usize, usize, String)> {
    let name = path.file_name()?.to_string_lossy();
    let (number, width, rest) = titles::order_number(&name)?;
    Some((number, width, rest.to_string()))
}

fn numbered_name(n: usize, width: usize, rest: &str) -> String {
    // `12.md` has no name but its number.
    let dash = if rest.is_empty() || rest == ".md" {
        ""
    } else {
        "-"
    };
    format!("{n:0width$}{dash}{rest}")
}

pub(crate) fn increment_number(number: usize) -> Result<usize> {
    number.checked_add(1).context(
        "folder numbering is exhausted. Renumber its files with smaller prefixes and try again",
    )
}

/// Move a scene or folder one place up or down. Within its folder it changes
/// places with its neighbour; at the top or bottom it crosses into the
/// neighbouring chapter (or act, for a chapter) — onto the end going up, the
/// start going down. Only files whose number has to change are renamed, and
/// `[[links]]` to anything renamed are rewritten across the book.
pub fn move_item(root: &Path, path: &Path, up: bool) -> Result<Moved> {
    let section = section_that_holds(root, path)?;
    let parent = path.parent().context("that has no folder")?;
    let here = tree_entries(parent);
    let at = here
        .iter()
        .position(|p| p == path)
        .context("it isn't in its folder any more")?;
    let beside = match up {
        true => at.checked_sub(1),
        false => Some(at + 1).filter(|&b| b < here.len()),
    };
    if let Some(beside) = beside {
        return place(root, path, name_of(path), parent, beside);
    }
    let story = section == Some(Area::Manuscript);
    let homes = section.map_or_else(Vec::new, |a| {
        homes(&a.path(root), parent, path.is_dir(), story)
    });
    let mine = homes.iter().position(|h| h == parent);
    let next = mine.and_then(|i| match up {
        true => homes[..i].last(),
        false => homes.get(i + 1),
    });
    match next {
        Some(dir) if up => place(root, path, name_of(path), dir, tree_entries(dir).len()),
        Some(dir) => place(root, path, name_of(path), dir, 0),
        None if up => bail!("it's already first"),
        None => bail!("it's already last"),
    }
}

/// The section `path` is in, if it's something that has a place in the book.
fn section_that_holds(root: &Path, path: &Path) -> Result<Option<Area>> {
    if path.starts_with(root.join(".grimoire")) || Area::ALL.iter().any(|a| a.path(root) == path) {
        bail!("that can't be moved");
    }
    if sync::copy_of_path(path).is_some() {
        bail!("{COPY_STAYS}");
    }
    Ok(Area::ALL
        .into_iter()
        .find(|a| path.starts_with(a.path(root))))
}

const COPY_STAYS: &str = "a conflict copy goes with its scene";

/// Where something goes when it's dropped on a row of the outline.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Spot {
    /// Before everything else in this folder.
    First(PathBuf),
    Before(PathBuf),
    After(PathBuf),
}

/// Where `it` goes when it's dropped on the row `onto`, by what the outline
/// shows. On a folder it can be in, it becomes the first thing there; on
/// anything else it takes that row's place. `None` when it's dropped on
/// itself, and the error says why it can't go there.
///
/// In the story a scene goes into a chapter, so on a part it goes into the
/// part's first one. A chapter goes into a part or beside another chapter,
/// and a part goes beside a part.
pub fn spot_for(p: &Project, it: usize, onto: usize) -> Result<Option<Spot>, String> {
    let (node, row) = (&p.nodes[it], &p.nodes[onto]);
    if p.in_trash(it) {
        return Err("things in the trash stay where they are".into());
    }
    if node.copy_of.is_some() {
        return Err(COPY_STAYS.into());
    }
    let parents = p.parents();
    let itself = std::iter::successors(Some(onto), |&i| parents[i]).any(|i| i == it);
    if itself || parents[it].is_none() {
        return Ok(None);
    }
    if row.area != node.area {
        let home = p.roots.iter().find(|&&r| p.nodes[r].area == node.area);
        let home = home.map_or("its own section", |&r| &p.nodes[r].title);
        return Err(format!("{} stays in {home}", node.title));
    }
    // A conflict copy has no place of its own: its row is its scene's.
    let (mut at, mut after) = (onto, it < onto);
    if let Some(copy) = &row.copy_of
        && let Some(scene) = original(p, parents[onto], &copy.original)
    {
        if scene == it {
            return Ok(None);
        }
        (at, after) = (scene, true);
    }
    let beside = |at: usize, after: bool| {
        let path = p.nodes[at].path.clone();
        match after {
            true => Spot::After(path),
            false => Spot::Before(path),
        }
    };
    if node.kind == Kind::Scene {
        if row.kind == Kind::Scene {
            return Ok(Some(beside(at, after)));
        }
        let home = match node.in_manuscript {
            true => first_chapter(p, onto)
                .ok_or_else(|| format!("there's no chapter in {} yet", row.title))?,
            false => onto,
        };
        return Ok(Some(Spot::First(p.nodes[home].path.clone())));
    }
    let chapter = node.in_manuscript && section_of(p, it) == Section::Chapter;
    let holds = |i: usize| {
        let n = &p.nodes[i];
        match n.kind {
            Kind::Scene => false,
            Kind::Category => true,
            Kind::Container if n.in_manuscript => {
                section_of(p, i) == Section::Part && (chapter || n.depth < node.depth)
            }
            Kind::Container => n.depth < node.depth,
        }
    };
    loop {
        if holds(at) {
            return Ok(Some(Spot::First(p.nodes[at].path.clone())));
        }
        let Some(up) = parents[at] else {
            return Ok(None);
        };
        if holds(up) {
            return Ok(Some(beside(at, after)));
        }
        (at, after) = (up, it < up);
    }
}

/// The scene called `stem` in the folder `dir`, a conflict copy's original.
fn original(p: &Project, dir: Option<usize>, stem: &str) -> Option<usize> {
    p.nodes[dir?].children.iter().copied().find(|&i| {
        let n = &p.nodes[i];
        n.copy_of.is_none() && n.path.file_stem().is_some_and(|s| *s == *stem)
    })
}

/// The first folder at `from` or inside it where a scene can be: the one the
/// first scene is in, or a chapter with nothing in it yet.
fn first_chapter(p: &Project, from: usize) -> Option<usize> {
    let children = &p.nodes[from].children;
    if children.is_empty() {
        return (section_of(p, from) == Section::Chapter).then_some(from);
    }
    children.iter().find_map(|&c| match p.nodes[c].kind {
        Kind::Scene => Some(from),
        _ => first_chapter(p, c),
    })
}

/// Put a scene or a folder in the place [`spot_for`] gave, however far away
/// that is, in one step. No renames when it's there already.
pub fn move_to(root: &Path, path: &Path, spot: &Spot) -> Result<Moved> {
    let section = section_that_holds(root, path)?;
    let dir = match spot {
        Spot::First(dir) => dir,
        Spot::Before(other) | Spot::After(other) => other.parent().context("that has no folder")?,
    };
    if dir.starts_with(path) || !section.is_some_and(|a| dir.starts_with(a.path(root))) {
        bail!("it can't go there");
    }
    let here = tree_entries(dir);
    let place_of = |other: &Path| {
        let mut others = here.iter().filter(|p| *p != path);
        let at = others.position(|p| p == other);
        at.context("the outline changed in the meantime, so try again")
    };
    let at = match spot {
        Spot::First(_) => 0,
        Spot::Before(other) => place_of(other)?,
        Spot::After(other) => place_of(other)? + 1,
    };
    if here.iter().position(|p| p == path) == Some(at) {
        return Ok(Moved {
            room: Vec::new(),
            renames: Vec::new(),
            target: path.to_path_buf(),
            links: 0,
        });
    }
    place(root, path, name_of(path), dir, at)
}

/// Where something in `parent` can go when it leaves at the top or the bottom:
/// every folder of the section that could hold it, `parent` too, in the order
/// the book reads.
///
/// For a scene in a chapter those are the chapters, whichever part they're in,
/// and also the ones outside the parts, like a Prologue. A part with nothing
/// in it yet is passed by. A chapter, or a scene that stands beside chapters,
/// stays on its own level and goes from part to part.
fn homes(top: &Path, parent: &Path, folder: bool, story: bool) -> Vec<PathBuf> {
    let mut homes = Homes {
        level: depth(parent),
        parent,
        folder,
        story,
        in_chapter: !folder && !tree_entries(parent).iter().any(|p| p.is_dir()),
        found: Vec::new(),
    };
    homes.look_in(top, top, &mut Trail::from(top));
    homes.found
}

struct Homes<'a> {
    parent: &'a Path,
    /// How deep `parent` is.
    level: usize,
    /// It's a folder that moves, and not a scene.
    folder: bool,
    /// It's in the story, where a folder is a part or a chapter.
    story: bool,
    /// It's a scene, and `parent` is a chapter.
    in_chapter: bool,
    found: Vec<PathBuf>,
}

impl Homes<'_> {
    fn look_in(&mut self, dir: &Path, top: &Path, trail: &mut Trail) {
        let entries = tree_entries(dir);
        let folders: Vec<&PathBuf> = entries.iter().filter(|p| p.is_dir()).collect();
        let below = depth(dir) >= self.level;
        // A folder with only scenes in it is a chapter, and so is an empty
        // one by its name or by its place.
        let fits = if self.in_chapter {
            folders.is_empty() && (below || !entries.is_empty() || says_chapter(dir))
        } else if below {
            // A chapter doesn't go into another one: that would make a part
            // of it.
            let chapter = folders.is_empty() && (!entries.is_empty() || says_chapter(dir));
            !(self.folder && self.story && chapter)
        } else {
            !self.folder && folders.is_empty() && !entries.is_empty()
        };
        if dir == self.parent || (fits && dir != top) {
            self.found.push(dir.to_path_buf());
        }
        if self.in_chapter || !below {
            for inside in folders {
                if trail.enter(inside) {
                    self.look_in(inside, top, trail);
                    trail.leave();
                }
            }
        }
    }
}

fn depth(path: &Path) -> usize {
    path.components().count()
}

/// Whether the folder's own title says it's a chapter: "Chapter Two", or a
/// Prologue.
fn says_chapter(dir: &Path) -> bool {
    let title = titles::of(dir);
    let first = title.split_whitespace().next().unwrap_or("");
    first.eq_ignore_ascii_case("chapter") || crate::export::is_unnumbered(&title)
}

/// Put `path` right after `other`, in the same folder, and call it `name`
/// behind its number.
pub(crate) fn place_after(root: &Path, path: &Path, other: &Path, name: String) -> Result<Moved> {
    let dir = other.parent().context("that has no folder")?;
    let at = tree_entries(dir)
        .iter()
        .position(|p| p == other)
        .context("it isn't in its folder any more")?;
    // Any number will do in front: it gets its own from its place.
    place(root, path, format!("0-{name}"), dir, at + 1)
}

/// A number in front of a name, and how many digits it is written with.
type Number = (usize, usize);

/// Something that gets a place in a folder.
struct Item {
    path: PathBuf,
    name: String,
    /// It's in the folder under this name already.
    there: bool,
}

/// Put `path` into the folder `dir` as `name`, so that `at` others there come
/// before it.
fn place(root: &Path, path: &Path, name: String, dir: &Path, at: usize) -> Result<Moved> {
    let mut order: Vec<Item> = tree_entries(dir)
        .into_iter()
        .map(|path| Item {
            name: name_of(&path),
            path,
            there: true,
        })
        .collect();
    let mut places: Vec<Option<Number>> = order.iter().map(|i| number_of(&i.name)).collect();
    let from = order.iter().position(|i| i.path == path);
    // Something without a number shows after everything that has one. So when
    // the move goes past such a thing, the whole folder gets numbers, in the
    // order it shows.
    let passed = match from {
        Some(from) => from.min(at)..from.max(at) + 1,
        None => 0..at,
    };
    let all = places[passed].contains(&None);
    if let Some(from) = from {
        let item = order.remove(from);
        order.insert(at, item);
    } else {
        let item = Item {
            path: path.to_path_buf(),
            name,
            there: false,
        };
        order.insert(at, item);
        // The first in a chapter is one less than the one that was, when
        // there's room, and any other is one more than the one before.
        let first = places.first().copied().flatten().filter(|_| at == 0);
        let first = first.map(|(n, width)| (if n > 1 { n - 1 } else { n }, width));
        places.insert(at, first);
    }
    let mut renames = with_copies(&renumber(dir, &order, &places, all)?);
    let mut target = path.to_path_buf();
    if let Some(i) = renames.iter().position(|(from, _)| from == path) {
        target = renames[i].1.clone();
        renames[..=i].rotate_right(1);
    }
    // It can come out of a folder that gets another number to make room for
    // it. Then that's done first, and it moves from where it is by then.
    let around = |(from, _): &&(PathBuf, PathBuf)| from != path && path.starts_with(from);
    let around = renames.iter().find(around).cloned();
    let mut room = Vec::new();
    if let Some((was, _)) = &around {
        let inside = |p: &Path| p != was && p.starts_with(was);
        (renames, room) = renames.into_iter().partition(|(from, _)| inside(from));
    }
    let all = [&renames[..], &room[..]].concat();
    if let Some((was, is)) = &around {
        for (from, _) in &mut renames {
            *from = is.join(from.strip_prefix(was)?);
        }
        apply_moves(root, &room, false)?;
    }
    if let Err(e) = apply_moves(root, &renames, false) {
        let back: Vec<_> = room.into_iter().map(|(from, to)| (to, from)).collect();
        apply_moves(root, &back, false)?;
        return Err(e);
    }
    let links = rewrite_links(root, &all);
    Ok(Moved {
        room,
        renames,
        target,
        links,
    })
}

fn number_of(name: &str) -> Option<Number> {
    titles::order_number(name).map(|(n, width, _)| (n, width))
}

/// The renames that make the folder `dir` show `order`. `places` is the number
/// each place had until now. A name that is right already stays as it is;
/// after the first one that isn't, each number is higher than the one before,
/// so two that had the same one are told apart too. With `all`, what has no
/// number gets one.
fn renumber(
    dir: &Path,
    order: &[Item],
    places: &[Option<Number>],
    all: bool,
) -> Result<Vec<(PathBuf, PathBuf)>> {
    let widest = places.iter().flatten().map(|p| p.1).max();
    let mut renames: Vec<(PathBuf, PathBuf)> = Vec::new();
    // The one before: its number, if it has one, and its name.
    let mut last: Option<(Option<usize>, String)> = None;
    for (item, &place) in order.iter().zip(places) {
        let (own, rest) = match titles::order_number(&item.name) {
            Some((n, width, rest)) => (Some((n, width)), rest),
            None => (None, &item.name[..]),
        };
        let follows = last
            .as_ref()
            .is_none_or(|(_, before)| order_names(before, &item.name) == Ordering::Less);
        let stays = item.there
            && follows
            && match own {
                Some((n, _)) => {
                    let before = last.as_ref().and_then(|l| l.0);
                    place.is_none_or(|p| p.0 == n) && (renames.is_empty() || Some(n) > before)
                }
                None => !all,
            };
        if stays {
            last = Some((own.map(|o| o.0), item.name.clone()));
            continue;
        }
        let least = match &last {
            None => place.map_or(1, |p| p.0),
            Some((Some(before), _)) => increment_number(*before)?,
            // A number can't come behind something that has none.
            Some((None, _)) => return renumber(dir, order, places, true),
        };
        let n = place.map_or(least, |p| p.0.max(least));
        let width = place
            .map(|p| p.1)
            .or(widest)
            .max(own.map(|o| o.1))
            .unwrap_or_else(|| order.len().to_string().len().max(2));
        let to = numbered_name(n, width, rest);
        renames.push((item.path.clone(), dir.join(&to)));
        last = Some((Some(n), to));
    }
    Ok(renames)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dice::{Dice, many};
    use crate::project::{create, rename, restore, trash};
    use std::collections::BTreeMap;
    use std::fs;

    /// A book with these scenes, each with its own name as its words.
    fn book(tag: &str, files: &[&str]) -> PathBuf {
        let root =
            std::env::temp_dir().join(format!("grimoire-moving-{}-{tag}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        for file in files {
            let path = root.join("manuscript").join(file);
            if file.ends_with('/') {
                fs::create_dir_all(path).unwrap();
                continue;
            }
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, format!("words of {file}\n")).unwrap();
        }
        root
    }

    /// The files of a folder in the order the outline shows.
    fn shown(root: &Path, dir: &str) -> Vec<String> {
        let all = tree_entries(&root.join("manuscript").join(dir));
        let name = |p: &PathBuf| p.file_name().unwrap().to_string_lossy().into_owned();
        all.iter().map(name).collect()
    }

    /// Move the one with this name, and see the folder as it is then.
    fn moved(root: &Path, file: &str, up: bool) -> Result<Moved> {
        move_item(root, &root.join("manuscript").join(file), up)
    }

    #[test]
    fn a_move_goes_one_place_when_two_have_the_same_number() {
        // Two computers each added a third scene.
        for (up, mover, want) in [
            (false, "01-Ada.md", ["Bo", "Ada", "Cy", "Dee"]),
            (true, "01-Cy.md", ["Ada", "Cy", "Bo", "Dee"]),
            (false, "01-Cy.md", ["Ada", "Bo", "Dee", "Cy"]),
            (true, "02-Dee.md", ["Ada", "Bo", "Dee", "Cy"]),
        ] {
            let root = book("equal", &["01-Ada.md", "01-Bo.md", "01-Cy.md", "02-Dee.md"]);
            moved(&root, mover, up).unwrap();
            let now = shown(&root, "");
            let names: Vec<&str> = now.iter().map(|n| &n[3..n.len() - 3]).collect();
            assert_eq!(names, want, "{mover} {up}: {now:?}");
            fs::remove_dir_all(root).unwrap();
        }
    }

    #[test]
    fn the_first_of_the_next_chapter_is_the_first_even_when_that_begins_at_nought() {
        let root = book(
            "nought",
            &[
                "01-One/01-Zoe.md",
                "02-Two/00-Ada.md",
                "02-Two/01-Bo.md",
                "02-Two/05-Cy.md",
            ],
        );
        let done = moved(&root, "01-One/01-Zoe.md", false).unwrap();
        let now = shown(&root, "02-Two");
        assert_eq!(
            done.target.file_name().unwrap().to_str(),
            Some(&now[0][..]),
            "{now:?}"
        );
        assert_eq!(now[3], "05-Cy.md", "there was room before it");
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn the_last_of_the_chapter_before_is_the_last_there_too() {
        let root = book(
            "plain",
            &[
                "01-One/01-Ada.md",
                "01-One/Bo.md",
                "01-One/Cy.md",
                "02-Two/01-Zoe.md",
            ],
        );
        let done = moved(&root, "02-Two/01-Zoe.md", true).unwrap();
        let now = shown(&root, "01-One");
        assert_eq!(
            done.target.file_name().unwrap().to_str(),
            Some(&now[3][..]),
            "{now:?}"
        );
        assert_eq!(now.len(), 4);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_folder_from_another_app_is_in_the_order_a_person_reads() {
        let names = [
            "00-Front.md",
            "01-Scene 2.md",
            "01-Scene 10.md",
            "2-Later.md",
            "10-Last.md",
            "1984 notes.md",
            "2024-12-3 Diary.md",
            "2024-12-24 Diary.md",
            "ash.md",
            "Birch.md",
            "Chapter 1.md",
            "chapter-2.md",
            "Chapter 02b.md",
            "Chapter 10.md",
            "Émile.md",
            "Ferry.md",
            "Letter.md",
            "Letter 2.md",
            "Letters.md",
        ];
        for (i, a) in names.iter().enumerate() {
            for (j, b) in names.iter().enumerate() {
                assert_eq!(order_names(a, b), i.cmp(&j), "{a} and {b}");
            }
        }
        let root = book("order", &["Chapter 10.md", "Chapter 9.md", "Chapter 1.md"]);
        assert_eq!(
            shown(&root, ""),
            ["Chapter 1.md", "Chapter 9.md", "Chapter 10.md"]
        );
        let read = crate::project::Project::load(&root).unwrap();
        let titles: Vec<&str> = read.nodes.iter().map(|n| &n.title[..]).collect();
        assert_eq!(titles[1..], ["Chapter 1", "Chapter 9", "Chapter 10"]);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn two_scenes_with_one_name_keep_their_own_copies_when_they_swap() {
        let copy = "Untitled (Ada's conflicted copy 2026-12-01).md";
        let (one, two) = (format!("01-{copy}"), format!("02-{copy}"));
        let root = book(
            "swapped-copies",
            &["01-Untitled.md", &one, "02-Untitled.md", &two],
        );
        let ms = root.join("manuscript");
        let reads = |name: &str| fs::read_to_string(ms.join(name)).unwrap();
        for name in ["01-Untitled.md", &one, "02-Untitled.md", &two] {
            fs::write(ms.join(name), format!("Was {name}")).unwrap();
        }
        moved(&root, "01-Untitled.md", false).unwrap();
        assert_eq!(reads("01-Untitled.md"), "Was 02-Untitled.md");
        assert_eq!(reads(&one), format!("Was {two}"));
        assert_eq!(reads("02-Untitled.md"), "Was 01-Untitled.md");
        assert_eq!(reads(&two), format!("Was {one}"));
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_copy_that_becomes_a_scene_stands_right_after_the_one_it_was_a_copy_of() {
        let copy = "01-24 Hours (Ada's conflicted copy 2026-12-01).md";
        let files = ["01-24 Hours.md", copy, "01-Bo.md", "02-Cy.md", "05-Dee.md"];
        let root = book("both", &files);
        let copy = root.join("manuscript").join(copy);
        let seen = crate::sync::Fingerprint::read(&copy);
        crate::project::settle(&root, &copy, crate::project::Settle::KeepBoth, seen).unwrap();
        assert_eq!(
            shown(&root, ""),
            [
                "01-24 Hours.md",
                "02-24 Hours-Dropbox-copy.md",
                "03-Bo.md",
                "04-Cy.md",
                "05-Dee.md"
            ]
        );
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_conflict_copy_stays_beside_its_scene() {
        let copy = "01-Ada (Bo's conflicted copy 2026-12-01).md";
        let root = book("copy-alone", &["01-Ada.md", copy, "02-Bo.md"]);
        let e = moved(&root, copy, false).unwrap_err().to_string();
        assert!(e.contains("goes with its scene"), "{e}");
        fs::remove_dir_all(root).unwrap();
    }

    /// Something the outline doesn't show can be in the way: here a file that
    /// has the name the folder needs.
    #[test]
    fn a_move_that_cant_be_finished_leaves_every_name_as_it_was() {
        let root = book("half", &["Ada/One.md", "Bo/Two.md"]);
        let ms = root.join("manuscript");
        fs::write(ms.join("02-Ada"), "A list from another app.").unwrap();
        let before = all_of(&ms);
        assert!(moved(&root, "Ada", false).is_err());
        assert_eq!(all_of(&ms), before);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_scene_goes_from_the_last_chapter_into_an_epilogue_and_back() {
        let root = book(
            "epilogue",
            &[
                "01-Prologue/01-Ada.md",
                "02-Act/01-One/01-Bo.md",
                "02-Act/02-Two/01-Cy.md",
                "03-Epilogue/01-Dee.md",
            ],
        );
        let ms = root.join("manuscript");
        let down = moved(&root, "02-Act/02-Two/01-Cy.md", false).unwrap();
        assert_eq!(down.target, ms.join("03-Epilogue/01-Cy.md"));
        let back = move_item(&root, &down.target, true).unwrap();
        assert_eq!(back.target, ms.join("02-Act/02-Two/01-Cy.md"));
        // And from the Prologue into the first chapter, not beside it.
        let down = moved(&root, "01-Prologue/01-Ada.md", false).unwrap();
        assert_eq!(down.target, ms.join("02-Act/01-One/01-Ada.md"));
        // A chapter doesn't go into a chapter.
        for (chapter, up) in [("01-One", true), ("02-Two", false)] {
            let is = tree_entries(&ms.join("02-Act"));
            let chapter = is.iter().find(|p| p.ends_with(chapter)).unwrap();
            let e = move_item(&root, chapter, up).unwrap_err().to_string();
            assert!(e.contains("already"), "{e}");
        }
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_scene_goes_past_a_part_with_no_chapters() {
        let root = book(
            "empty-act",
            &[
                "01-Act/01-One/01-Ada.md",
                "02-Act/",
                "03-Act/01-Two/01-Bo.md",
            ],
        );
        let done = moved(&root, "01-Act/01-One/01-Ada.md", false).unwrap();
        assert_eq!(done.target, root.join("manuscript/03-Act/01-Two/01-Ada.md"));
        let back = move_item(&root, &done.target, true).unwrap();
        assert_eq!(back.target, root.join("manuscript/01-Act/01-One/01-Ada.md"));
        fs::remove_dir_all(root).unwrap();
    }

    /// The node with this file or folder name. In the trash there's a date in
    /// front of it.
    fn node(p: &Project, name: &str) -> usize {
        let is = |path: &Path| path.to_string_lossy().ends_with(name);
        let at = p.nodes.iter().position(|n| is(&n.path));
        at.unwrap_or_else(|| panic!("no {name}"))
    }

    /// Drop the one on the other.
    fn dropped(root: &Path, it: &str, onto: &str) -> Result<Moved, String> {
        let p = Project::load(root).unwrap();
        let (it, onto) = (node(&p, it), node(&p, onto));
        let spot = spot_for(&p, it, onto)?.ok_or("nothing to do")?;
        move_to(root, &p.nodes[it].path, &spot).map_err(|e| e.to_string())
    }

    #[test]
    fn a_chapter_that_leaves_its_part_passes_a_chapter_by() {
        let files = [
            "01-Part One/02-Bo/01-x.md",
            "02-The Storm/01-y.md",
            "03-Part Two/01-Cy/01-z.md",
        ];
        let root = book("pass", &files);
        moved(&root, "01-Part One/02-Bo", false).unwrap();
        assert_eq!(shown(&root, "02-The Storm"), ["01-y.md"]);
        assert_eq!(shown(&root, "03-Part Two"), ["01-Bo", "02-Cy"]);
        moved(&root, "03-Part Two/01-Bo", true).unwrap();
        assert_eq!(shown(&root, "02-The Storm"), ["01-y.md"]);
        assert_eq!(shown(&root, "01-Part One"), ["01-Bo"]);
        fs::remove_dir_all(root).unwrap();
    }

    /// The names in the order of the outline, without their numbers:
    /// "Prologue(p) One(a b)".
    fn names_in(dir: &Path) -> String {
        let name = |path: &PathBuf| {
            let name = path.file_stem().unwrap().to_string_lossy().into_owned();
            let name = titles::order_number(&name).map_or(&name[..], |(_, _, rest)| rest);
            match path.is_dir() {
                true => format!("{name}({})", names_in(path)),
                false => name.to_string(),
            }
        };
        let all: Vec<String> = tree_entries(dir).iter().map(name).collect();
        all.join(" ")
    }

    #[test]
    fn a_drop_puts_it_where_the_outline_says() {
        let files = [
            "01-Prologue/01-p.md",
            "02-Part-One/01-One/01-a.md",
            "02-Part-One/01-One/02-b.md",
            "02-Part-One/02-Two/01-c.md",
            "02-Part-One/02-Two/02-d.md",
            "02-Part-One/02-Two/02-d (Ada's conflicted copy 2026-12-01).md",
            "03-Part-Two/01-Three/01-e.md",
            "03-Part-Two/02-Chapter-Four/",
            "04-Part-Three/",
        ];
        let (one, two) = (
            "Part-One(One(a b) Two(c d))",
            "Part-Two(Three(e) Chapter-Four())",
        );
        for (it, onto, want) in [
            // A scene on a scene takes its place.
            (
                "01-a.md",
                "02-d.md",
                "Prologue(p) Part-One(One(b) Two(c d a)) 2 Part-Three()",
            ),
            (
                "01-e.md",
                "01-c.md",
                "Prologue(p) Part-One(One(a b) Two(e c d)) Part-Two(Three() Chapter-Four()) Part-Three()",
            ),
            (
                "02-b.md",
                "01-a.md",
                "Prologue(p) Part-One(One(b a) Two(c d)) 2 Part-Three()",
            ),
            // A version of a scene is no place of its own.
            (
                "01-a.md",
                "02-d (Ada's conflicted copy 2026-12-01).md",
                "Prologue(p) Part-One(One(b) Two(c d a)) 2 Part-Three()",
            ),
            (
                "01-e.md",
                "02-d (Ada's conflicted copy 2026-12-01).md",
                "Prologue(p) Part-One(One(a b) Two(c d e)) Part-Two(Three() Chapter-Four()) Part-Three()",
            ),
            // On a chapter it's the first scene there, from above and below.
            (
                "01-a.md",
                "02-Two",
                "Prologue(p) Part-One(One(b) Two(a c d)) 2 Part-Three()",
            ),
            (
                "01-e.md",
                "02-Two",
                "Prologue(p) Part-One(One(a b) Two(e c d)) Part-Two(Three() Chapter-Four()) Part-Three()",
            ),
            (
                "02-d.md",
                "02-Two",
                "Prologue(p) Part-One(One(a b) Two(d c)) 2 Part-Three()",
            ),
            (
                "01-a.md",
                "02-Chapter-Four",
                "Prologue(p) Part-One(One(b) Two(c d)) Part-Two(Three(e) Chapter-Four(a)) Part-Three()",
            ),
            // On a part, or on the whole manuscript, the first in there.
            (
                "01-a.md",
                "03-Part-Two",
                "Prologue(p) Part-One(One(b) Two(c d)) Part-Two(Three(a e) Chapter-Four()) Part-Three()",
            ),
            (
                "01-e.md",
                "manuscript",
                "Prologue(e p) 1 Part-Two(Three() Chapter-Four()) Part-Three()",
            ),
            // A chapter goes beside a chapter, and into a part.
            (
                "01-One",
                "02-Two",
                "Prologue(p) Part-One(Two(c d) One(a b)) 2 Part-Three()",
            ),
            (
                "01-Three",
                "02-d.md",
                "Prologue(p) Part-One(One(a b) Three(e) Two(c d)) Part-Two(Chapter-Four()) Part-Three()",
            ),
            (
                "01-One",
                "04-Part-Three",
                "Prologue(p) Part-One(Two(c d)) 2 Part-Three(One(a b))",
            ),
            (
                "02-Two",
                "02-Part-One",
                "Prologue(p) Part-One(Two(c d) One(a b)) 2 Part-Three()",
            ),
            // Out of its part, which gets another number to make room.
            (
                "02-Two",
                "01-Prologue",
                "Two(c d) Prologue(p) Part-One(One(a b)) 2 Part-Three()",
            ),
            (
                "01-One",
                "manuscript",
                "One(a b) Prologue(p) Part-One(Two(c d)) 2 Part-Three()",
            ),
            (
                "01-Prologue",
                "01-a.md",
                "Part-One(One(a b) Prologue(p) Two(c d)) 2 Part-Three()",
            ),
            // A part goes beside a part, wherever in there it's dropped.
            ("03-Part-Two", "01-a.md", "Prologue(p) 2 1 Part-Three()"),
            ("02-Part-One", "01-Three", "Prologue(p) 2 1 Part-Three()"),
            (
                "04-Part-Three",
                "01-Prologue",
                "Part-Three() Prologue(p) 1 2",
            ),
        ] {
            let root = book("drop", &files);
            let done = dropped(&root, it, onto).unwrap_or_else(|e| panic!("{it} on {onto}: {e}"));
            let ms = root.join("manuscript");
            let want: Vec<&str> = want
                .split(' ')
                .map(|w| match w {
                    "1" => one,
                    "2" => two,
                    w => w,
                })
                .collect();
            assert_eq!(names_in(&ms), want.join(" "), "{it} on {onto}");
            let mut all = Vec::new();
            movable(&ms, &mut all);
            let scene = all.iter().find(|p| p.to_string_lossy().ends_with("-d.md"));
            assert_eq!(
                sync::copies_of(scene.unwrap()).len(),
                1,
                "{it} on {onto}: its copy"
            );
            take_back(&root, &done);
            assert_eq!(
                names_in(&ms),
                format!("Prologue(p) {one} {two} Part-Three()")
            );
            fs::remove_dir_all(root).unwrap();
        }
    }

    #[test]
    fn a_drop_that_cant_be_says_why_and_changes_nothing() {
        let files = [
            "01-Part-One/01-One/01-a.md",
            "01-Part-One/01-One/01-a (Ada's conflicted copy 2026-12-01).md",
            "02-Part-Two/",
            "../characters/01-Family/01-Ada.md",
            "../characters/02-Bo.md",
        ];
        let root = book("cant", &files);
        trash(&root, &root.join("characters/02-Bo.md")).unwrap();
        fs::write(root.join("characters/02-Cy.md"), "Cy.").unwrap();
        let before = all_of(&root);
        for (it, onto, why) in [
            (
                "01-a.md",
                "02-Part-Two",
                "there's no chapter in Part Two yet",
            ),
            ("01-a.md", "02-Cy.md", "A stays in Manuscript"),
            ("02-Cy.md", "01-One", "Cy stays in Characters"),
            (
                "02-Bo.md",
                "01-One",
                "things in the trash stay where they are",
            ),
            (
                "01-a (Ada's conflicted copy 2026-12-01).md",
                "02-Part-Two",
                COPY_STAYS,
            ),
            ("01-One", "01-a.md", "nothing to do"),
            (
                "01-a.md",
                "01-a (Ada's conflicted copy 2026-12-01).md",
                "nothing to do",
            ),
            ("manuscript", "characters", "nothing to do"),
        ] {
            assert_eq!(
                dropped(&root, it, onto),
                Err(why.to_string()),
                "{it} on {onto}"
            );
        }
        // It's the first one there already.
        assert!(
            dropped(&root, "01-a.md", "01-One")
                .unwrap()
                .batches()
                .is_empty()
        );
        assert_eq!(all_of(&root), before);
        // Notes go into a folder, and out of it.
        let characters = root.join("characters");
        dropped(&root, "02-Cy.md", "01-Family").unwrap();
        assert_eq!(names_in(&characters), "Family(Cy Ada)");
        dropped(&root, "02-Ada.md", "characters").unwrap();
        assert_eq!(names_in(&characters), "Ada Family(Cy)");
        fs::remove_dir_all(root).unwrap();
    }

    /// The outline as the writer sees it: each thing by the mark it carries,
    /// so it's known again under any name, and what's inside it.
    #[derive(Debug, Clone, PartialEq)]
    struct Thing {
        mark: String,
        folder: bool,
        inside: Vec<Thing>,
    }

    fn outline(dir: &Path) -> Vec<Thing> {
        let thing = |path: &PathBuf| Thing {
            mark: mark_of(path),
            folder: path.is_dir(),
            inside: if path.is_dir() {
                outline(path)
            } else {
                Vec::new()
            },
        };
        tree_entries(dir).iter().map(thing).collect()
    }

    fn mark_of(path: &Path) -> String {
        let file = if path.is_dir() {
            path.join(".mark")
        } else {
            path.to_path_buf()
        };
        let text = fs::read_to_string(file).unwrap_or_default();
        text.split_whitespace()
            .find(|w| w.starts_with("mark"))
            .unwrap_or("")
            .to_string()
    }

    /// Every file under `dir` with its bytes.
    fn everything(dir: &Path, out: &mut BTreeMap<PathBuf, String>) {
        for e in fs::read_dir(dir).unwrap().flatten() {
            let path = e.path();
            if path.is_dir() {
                out.insert(path.clone(), String::new());
                everything(&path, out);
            } else {
                out.insert(path.clone(), fs::read_to_string(&path).unwrap());
            }
        }
    }

    fn all_of(root: &Path) -> BTreeMap<PathBuf, String> {
        let mut out = BTreeMap::new();
        everything(root, &mut out);
        // Grimoire's own folder, and the lock a move holds.
        out.retain(|p, _| !p.ends_with(".grimoire") && !p.ends_with("outline.lock"));
        out
    }

    /// The words of the whole book and its trash, links left out: a link
    /// follows what it names.
    fn words_of(all: &BTreeMap<PathBuf, String>) -> Vec<String> {
        let ours = |p: &&PathBuf| p.extension().is_some_and(|e| e == "md");
        let plain = |text: &String| {
            let mut parts = text
                .split("[[")
                .map(|part| part.split_once("]]").map_or(part, |p| p.1));
            parts.by_ref().collect::<Vec<_>>().join("")
        };
        let mut words: Vec<String> = all.keys().filter(ours).map(|p| plain(&all[p])).collect();
        words.sort();
        words
    }

    /// (mark of the version, mark of the scene it's a version of)
    fn versions(root: &Path) -> Vec<(String, String)> {
        let mut out: Vec<(String, String)> = all_of(&root.join("manuscript"))
            .keys()
            .filter_map(|p| {
                let of = format!("{}.md", sync::copy_of_path(p)?.original);
                Some((mark_of(p), mark_of(&p.with_file_name(of))))
            })
            .collect();
        out.sort();
        out
    }

    fn a_name(d: &mut Dice, at: usize) -> String {
        let word = *d.pick(&[
            "Ash",
            "Bay",
            "ash",
            "Émile",
            "The Long-Way",
            "Chapter 2",
            "Chapter 10",
            "Q",
        ]);
        match d.below(12) {
            0..=6 => format!("{at:02}-{word}"),
            7 => format!("{:02}-{word}", at.saturating_sub(1)),
            8 => format!("{at}-{word}"),
            9 => word.to_string(),
            10 => format!("2024-12-{at:02} {word}"),
            _ => format!("{:03} {word}", at * 3),
        }
    }

    /// Fill `dir` with scenes, and with folders `deep` levels down.
    fn fill(d: &mut Dice, dir: &Path, deep: usize, marks: &mut usize) {
        for at in 0..d.below(5) {
            *marks += 1;
            let mark = format!("mark{marks}");
            let name = a_name(d, at + 1);
            if deep > 0 && d.often(75) {
                let word = *d.pick(&["", "", "", " Prologue", " Chapter"]);
                let folder = format!("{name}{word}");
                if names::clash(dir, &folder, None).is_some() || dir.join(&folder).exists() {
                    continue;
                }
                let folder = dir.join(folder);
                fs::create_dir_all(&folder).unwrap();
                fs::write(folder.join(".mark"), mark).unwrap();
                fill(d, &folder, deep - 1, marks);
                continue;
            }
            let file = format!("{name}.md");
            if names::clash(dir, &file, None).is_some() || dir.join(&file).exists() {
                continue;
            }
            let file = dir.join(file);
            fs::write(&file, format!("Words of {mark} .\n")).unwrap();
            if d.often(12) {
                *marks += 1;
                let copy = dir.join(format!("{name} (Ada's conflicted copy 2026-12-01).md"));
                fs::write(copy, format!("Words of mark{marks} .\n")).unwrap();
            }
        }
        if d.often(20) {
            fs::write(dir.join("01-map.png"), "a map").unwrap();
        }
    }

    /// Everything that can move, and the folder it's in.
    fn movable(dir: &Path, out: &mut Vec<PathBuf>) {
        for path in tree_entries(dir) {
            out.push(path.clone());
            if path.is_dir() {
                movable(&path, out);
            }
        }
    }

    /// The scenes in the order the book reads: its mark, and whether it's in a
    /// chapter and not loose in a part.
    fn reading(things: &[Thing], out: &mut Vec<(String, bool)>) {
        let part = things.iter().any(|t| t.folder);
        for t in things {
            if t.folder {
                reading(&t.inside, out);
            } else {
                out.push((t.mark.clone(), !part));
            }
        }
    }

    fn take(things: &mut Vec<Thing>, mark: &str) -> Option<Thing> {
        if let Some(i) = things.iter().position(|t| t.mark == mark) {
            return Some(things.remove(i));
        }
        things.iter_mut().find_map(|t| take(&mut t.inside, mark))
    }

    /// The things beside `mark`, itself too, and its place among them.
    fn around<'a>(things: &'a [Thing], mark: &str) -> Option<(&'a [Thing], usize)> {
        match things.iter().position(|t| t.mark == mark) {
            Some(i) => Some((things, i)),
            None => things.iter().find_map(|t| around(&t.inside, mark)),
        }
    }

    /// One step of `mark` changed nothing but its place, and went one place.
    fn check_step(before: &[Thing], after: &[Thing], mark: &str, up: bool) -> Result<(), String> {
        let (mut rest, mut now) = (before.to_vec(), after.to_vec());
        let it = take(&mut rest, mark).unwrap();
        if take(&mut now, mark).as_ref() != Some(&it) || rest != now {
            return Err("something else changed".into());
        }
        let (was, at) = around(before, mark).unwrap();
        let (is, now) = around(after, mark).unwrap();
        let edge = if up { at == 0 } else { at + 1 == was.len() };
        if !edge {
            let want = if up { at - 1 } else { at + 1 };
            return match is.len() == was.len() && now == want {
                true => Ok(()),
                false => Err(format!("place {at} to {now}, not {want}")),
            };
        }
        if now != if up { is.len() - 1 } else { 0 } {
            return Err(format!("came in at {now} of {}", is.len()));
        }
        let (mut old, mut new) = (Vec::new(), Vec::new());
        reading(before, &mut old);
        reading(after, &mut new);
        let place = |all: &[(String, bool)]| all.iter().position(|(m, _)| m == mark);
        if let (Some(a), Some(b)) = (place(&old), place(&new)) {
            if (up && b > a) || (!up && b < a) {
                return Err("the wrong way".into());
            }
            let passed = if up { &old[b..a] } else { &old[a + 1..=b] };
            if old[a].1 && passed.iter().any(|(_, in_chapter)| *in_chapter) {
                return Err("past a scene in another chapter".into());
            }
        }
        Ok(())
    }

    /// The folders `mark` is in, the outermost first.
    fn above(things: &[Thing], mark: &str) -> Option<Vec<String>> {
        things.iter().find_map(|t| {
            if t.mark == mark {
                return Some(Vec::new());
            }
            let mut way = above(&t.inside, mark)?;
            way.insert(0, t.mark.clone());
            Some(way)
        })
    }

    /// A chapter stays a chapter: `mark`, a folder, didn't go into one.
    fn check_chapters(before: &[Thing], after: &[Thing], mark: &str) -> Result<(), String> {
        let (things, now) = around(after, mark).unwrap();
        let scenes = things.iter().any(|t| !t.folder);
        let folders = things.iter().filter(|t| t.folder).count();
        let was = above(before, mark).unwrap();
        match things[now].folder && scenes && folders == 1 && above(after, mark).unwrap() != was {
            true => Err("a chapter became a part".into()),
            false => Ok(()),
        }
    }

    /// `mark` was dropped on the row of `onto`, or on the section itself, and
    /// it's where the help says. `down` when it came from above that row.
    fn check_drop(
        before: &[Thing],
        after: &[Thing],
        mark: &str,
        onto: Option<&str>,
        down: bool,
    ) -> Result<(), String> {
        let (mut rest, mut now) = (before.to_vec(), after.to_vec());
        let it = take(&mut rest, mark).unwrap();
        if take(&mut now, mark).as_ref() != Some(&it) || rest != now {
            return Err("something else changed".into());
        }
        let (things, now) = around(after, mark).unwrap();
        let beside = |other: &str, down: bool| {
            let at = if down {
                now.checked_sub(1)
            } else {
                Some(now + 1)
            };
            at.and_then(|i| things.get(i))
                .is_some_and(|t| t.mark == other)
        };
        let folder_of = |mark: &str| around(after, mark).is_some_and(|(t, i)| t[i].folder);
        let way = above(after, mark).unwrap();
        let right = match onto {
            Some(onto) if !it.folder && !folder_of(onto) => beside(onto, down),
            _ if !it.folder => {
                let mut scenes = Vec::new();
                match onto.and_then(|onto| around(after, onto)) {
                    Some((t, i)) => reading(&t[i].inside, &mut scenes),
                    None => reading(after, &mut scenes),
                }
                now == 0 && scenes.first().is_some_and(|(m, _)| m == mark)
            }
            None => now == 0 && way.is_empty(),
            Some(onto) => {
                let mut near = above(after, onto).unwrap();
                near.push(onto.to_string());
                (now == 0 && way == near)
                    || near
                        .iter()
                        .any(|m| m != mark && (beside(m, true) || beside(m, false)))
            }
        };
        match right {
            true => check_chapters(before, after, mark),
            false => Err(format!("dropped on {onto:?}, it's in {way:?} at {now}")),
        }
    }

    /// As undo does it: the last group of renames first.
    fn take_back(root: &Path, done: &Moved) {
        for batch in done.batches().iter().rev() {
            let back: Vec<_> = batch.iter().map(|(a, b)| (b.clone(), a.clone())).collect();
            apply_moves(root, &back, true).unwrap();
        }
    }

    /// Drop anything on any row, and take it back.
    fn drop_somewhere(d: &mut Dice, root: &Path, at: &str) {
        let p = Project::load(root).unwrap();
        let rows: Vec<usize> = p.visible();
        let rows: Vec<usize> = rows
            .into_iter()
            .filter(|&i| p.nodes[i].in_manuscript)
            .collect();
        let (it, onto) = (*d.pick(&rows), *d.pick(&rows));
        let path = p.nodes[it].path.clone();
        let at = format!(
            "{at}: {} on {}",
            path.display(),
            p.nodes[onto].path.display()
        );
        let ms = root.join("manuscript");
        let (before, shown, copies) = (all_of(root), outline(&ms), versions(root));
        let spot = match spot_for(&p, it, onto) {
            Ok(Some(spot)) => spot,
            Ok(None) => return,
            Err(why) => {
                let copy = p.nodes[it].copy_of.is_some();
                assert!(
                    copy || why.starts_with("there's no chapter in "),
                    "{at}: {why}"
                );
                return;
            }
        };
        let row = &p.nodes[onto];
        let scene = match &row.copy_of {
            Some(c) => row.path.with_file_name(format!("{}.md", c.original)),
            None => row.path.clone(),
        };
        let mark = mark_of(&path);
        let target = (row.kind != Kind::Category).then(|| mark_of(&scene));
        let place = |i: usize| rows.iter().position(|&r| r == i);
        let down = row.copy_of.is_some() || place(it) < place(onto);
        let done = move_to(root, &path, &spot).unwrap_or_else(|e| panic!("{at}: {spot:?}: {e:#}"));
        let after = outline(&ms);
        if let Err(e) = check_drop(&shown, &after, &mark, target.as_deref(), down) {
            panic!(
                "{at}: {spot:?}: {e}\n{:#?}\n{:#?}",
                before.keys(),
                done.renames
            );
        }
        let first = done.renames.first().map(|(_, to)| to == &done.target);
        assert!(
            first != Some(false) || done.target == path,
            "{at}: the first"
        );
        let moved = !done.batches().is_empty();
        assert!(moved || after == shown, "{at}: {:?}", done.renames);
        assert_eq!(
            titles::of(&done.target),
            p.nodes[it].title,
            "{at}: the title"
        );
        assert_eq!(
            words_of(&all_of(root)),
            words_of(&before),
            "{at}: the words"
        );
        assert_eq!(versions(root), copies, "{at}: the versions");
        if d.often(30) {
            take_back(root, &done);
            assert_eq!(all_of(root), before, "{at}: taken back");
        }
    }

    #[test]
    fn any_move_is_one_place_and_can_be_taken_back() {
        let books = if cfg!(windows) { 60 } else { 400 };
        many(books, |seed, d| {
            let root = std::env::temp_dir()
                .join(format!("grimoire-outline-{}-{seed}", std::process::id()));
            let _ = fs::remove_dir_all(&root);
            let ms = root.join("manuscript");
            fs::create_dir_all(&ms).unwrap();
            let mut marks = 0;
            let deep = d.below(3);
            fill(d, &ms, deep, &mut marks);
            for turn in 0..10 {
                let mut can = Vec::new();
                movable(&ms, &mut can);
                if can.is_empty() {
                    break;
                }
                let path = d.pick(&can).clone();
                let mark = mark_of(&path);
                let title = titles::of(&path);
                let before = all_of(&root);
                let shown = outline(&ms);
                let copies = versions(&root);
                // A link that has to follow.
                if d.often(20) && path.is_file() {
                    let to = d.pick(&can).strip_prefix(&root).unwrap().with_extension("");
                    let to = to.to_string_lossy().replace('\\', "/");
                    let text = format!("{}See [[{to}|there]].\n", before[&path]);
                    fs::write(&path, text).unwrap();
                    continue;
                }
                let at = format!("{seed}/{turn} {}", path.display());
                match d.below(10) {
                    0..=2 => drop_somewhere(d, &root, &format!("{seed}/{turn}")),
                    3..=6 => {
                        let up = d.often(50);
                        let Ok(done) = move_item(&root, &path, up) else {
                            assert_eq!(all_of(&root), before, "{at}: refused, and changed");
                            continue;
                        };
                        let now = outline(&ms);
                        let right = check_step(&shown, &now, &mark, up)
                            .and_then(|()| check_chapters(&shown, &now, &mark));
                        if let Err(e) = right {
                            panic!(
                                "{at} up {up}: {e}\n{:#?}\n{:#?}",
                                before.keys(),
                                done.renames
                            );
                        }
                        assert_eq!(mark_of(&done.target), mark, "{at}: the target");
                        let first = &done.renames[0];
                        assert!(first.0 == path || done.target == path, "{at}: the first");
                        assert_eq!(titles::of(&done.target), title, "{at}: the title");
                        let after = all_of(&root);
                        assert_eq!(words_of(&after), words_of(&before), "{at}: the words");
                        assert_eq!(after.len(), before.len(), "{at}");
                        assert_eq!(versions(&root), copies, "{at}: the versions");
                        if d.often(50) {
                            take_back(&root, &done);
                            assert_eq!(all_of(&root), before, "{at}: taken back");
                        }
                    }
                    7 => {
                        // As the app does it: the versions of a scene go along.
                        let mut rest = shown.clone();
                        take(&mut rest, &mark).unwrap();
                        let mut gone = vec![path.clone()];
                        if path.is_file() {
                            gone.extend(sync::copies_of(&path).into_iter().map(|c| c.0));
                        }
                        let went: Vec<_> = gone.iter().map(|p| trash(&root, p).unwrap()).collect();
                        assert_eq!(outline(&ms), rest, "{at}: deleted");
                        if d.often(70) {
                            for (path, to) in gone.iter().zip(&went) {
                                assert_eq!(&restore(&root, to).unwrap(), path, "{at}");
                            }
                            assert_eq!(outline(&ms), shown, "{at}: restored");
                            assert_eq!(versions(&root), copies, "{at}: the versions");
                        }
                        assert_eq!(words_of(&all_of(&root)), words_of(&before), "{at}");
                    }
                    8 => {
                        let name = a_name(d, turn);
                        let dir = path.parent().unwrap();
                        let folder = d.often(30);
                        if let Ok(made) = create(dir, &name, folder) {
                            marks += 1;
                            let file = if folder {
                                made.join(".mark")
                            } else {
                                made.clone()
                            };
                            fs::write(file, format!("Words of mark{marks} .\n")).unwrap();
                            let mut now = outline(&ms);
                            take(&mut now, &format!("mark{marks}")).unwrap();
                            assert_eq!(now, shown, "{at}: a new one moved another");
                        }
                    }
                    _ => {
                        let name =
                            format!("{} {turn}", d.pick(&["Low Tide", "24 Hours", "Ada: a/b"]));
                        if rename(&path, &name).is_ok() {
                            assert_eq!(versions(&root), copies, "{at}: the versions");
                        }
                        let after = all_of(&root);
                        assert_eq!(
                            after.values().filter(|t| t.contains("mark")).count(),
                            before.values().filter(|t| t.contains("mark")).count(),
                            "{at}"
                        );
                    }
                }
                let left = all_of(&root)
                    .into_keys()
                    .find(|p| p.to_string_lossy().contains("moving-"));
                assert_eq!(left, None, "{at}");
            }
            fs::remove_dir_all(&root).unwrap();
        });
    }
}
