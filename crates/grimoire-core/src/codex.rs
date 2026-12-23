//! The living codex: the notebook and the manuscript knowing each other.
//!
//! Every note in the notebook is a name the prose can mention — its title, any
//! `aliases:` in its frontmatter (the way Obsidian spells them), and the
//! distinctive words of a longer title ("Kaelen" from "Kaelen Voss", but not
//! "Ashen" from "Ashen Reach", which is an ordinary word). Nothing is stored:
//! the index is rebuilt from the files whenever the tree is read.

use std::cmp::Reverse;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

use crate::project::{Area, Kind, Project};
use crate::search::{self, Reading};

#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    pub note: PathBuf,
    pub title: String,
    /// The notebook section it lives in: "Characters", "Places", or a folder
    /// of its own inside Notes.
    pub section: String,
    /// Every spelling that means this note, longest first.
    pub names: Vec<String>,
    /// The same names the way the search reads a line.
    signs: Vec<Vec<char>>,
}

impl Entry {
    fn new(note: PathBuf, title: String, section: String, names: Vec<String>) -> Entry {
        let signs = names.iter().map(|n| Reading::of(n, true).signs).collect();
        Entry {
            note,
            title,
            section,
            names,
            signs,
        }
    }
}

/// `aliases: [Kae, the Ferryman]` or a YAML list under `aliases:`.
pub fn aliases(front: &str) -> Vec<String> {
    let mut names = crate::front::list(front, "aliases");
    names.extend(crate::front::list(front, "alias"));
    names
}

/// Every note in the notebook, with the names that mean it. `ordinary` says
/// whether a word is everyday English, so title words like "Ashen" or "Reach"
/// aren't treated as names on their own.
pub fn index(
    p: &Project,
    parents: &[Option<usize>],
    ordinary: &dyn Fn(&str) -> bool,
) -> Vec<Entry> {
    let mut out = Vec::new();
    for (i, n) in p.nodes.iter().enumerate() {
        if n.kind != Kind::Scene || !n.area.is_notebook() || p.in_trash(i) {
            continue;
        }
        // Characters and Places are sections of their own. Inside Notes, the
        // outermost folder names it (notes/01-Characters, from before sections).
        let mut section = n.area.title().to_string();
        if n.area == Area::Notes {
            let mut up = parents[i];
            while let Some(pi) = up {
                if p.nodes[pi].kind == Kind::Container {
                    section = p.nodes[pi].title.clone();
                }
                up = parents[pi];
            }
        }
        let names = names_of(&n.title, n.front.as_deref(), ordinary);
        out.push(Entry::new(n.path.clone(), n.title.clone(), section, names));
    }
    out
}

/// The names a note goes by: its title, its aliases, and the words of the title
/// that are names on their own.
pub(crate) fn names_of(
    title: &str,
    front: Option<&str>,
    ordinary: &dyn Fn(&str) -> bool,
) -> Vec<String> {
    let mut names: Vec<String> = vec![title.trim().to_string()];
    if let Some(f) = front {
        names.extend(aliases(f));
    }
    let words: Vec<&str> = title.split_whitespace().collect();
    if words.len() > 1 {
        for w in words {
            let w = search::name_in(w);
            if w.chars().count() >= 4
                && w.chars().next().is_some_and(char::is_uppercase)
                && !ordinary(&w.to_lowercase())
            {
                names.push(w.to_string());
            }
        }
    }
    names.retain(|s| s.chars().count() >= 2);
    names.sort_by_key(|s| std::cmp::Reverse(s.chars().count()));
    names.dedup();
    names
}

/// Where names from the index occur in one paragraph: (start, end, entry).
/// Whole words only, exact case, longest name first so "Kaelen Voss" wins
/// over "Kaelen"; a trailing possessive isn't part of the name.
pub fn spans(line: &str, entries: &[Entry]) -> Vec<(usize, usize, usize)> {
    let mut names: HashMap<char, Vec<(usize, &[char])>> = HashMap::new();
    for (i, entry) in entries.iter().enumerate() {
        for name in &entry.signs {
            if let Some(first) = name.first() {
                names.entry(*first).or_default().push((i, name));
            }
        }
    }
    let text = Reading::of(line, true);
    let word = |i: usize| search::border(&text.signs, i);
    let mut found = Vec::new();
    for (i, first) in text.signs.iter().enumerate() {
        for &(entry, name) in names.get(first).into_iter().flatten() {
            let end = i + name.len();
            if text.stands_at(i, name) && word(i) && word(end) {
                found.push((i, end, entry));
            }
        }
    }
    found.sort_by_key(|&(i, end, entry)| (Reverse(end - i), entry, i));
    let mut out: Vec<(usize, usize, usize)> = Vec::new();
    for (i, end, entry) in found {
        if out.iter().all(|&(from, to, _)| end <= from || to <= i) {
            out.push((i, end, entry));
        }
    }
    out.sort();
    out.into_iter()
        .map(|(i, end, entry)| {
            let (start, end) = text.place(i, end);
            (start, end, entry)
        })
        .collect()
}

/// The note a `[[link]]` under the cursor points at, by file name or title.
pub fn link_at(line: &str, cursor: usize, entries: &[Entry]) -> Option<usize> {
    link_at_root(line, cursor, entries, None)
}

/// Match explicit paths from the book root, including when another section
/// contains a nested folder with the same suffix.
pub fn link_at_root(
    line: &str,
    cursor: usize,
    entries: &[Entry],
    root: Option<&std::path::Path>,
) -> Option<usize> {
    let cursor = line
        .char_indices()
        .nth(cursor)
        .map_or(line.len(), |(b, _)| b);
    let mut from = 0;
    while let Some(offset) = line[from..].find("[[") {
        let start = from + offset;
        let inner = start + 2;
        let close = inner + line[inner..].find("]]")?;
        from = close + 2;
        if (start..from).contains(&cursor) {
            let target = line[inner..close].split(['|', '#']).next()?.trim();
            let mut matches = entries.iter().enumerate().filter(|(_, e)| {
                if target.contains('/')
                    && let Some(root) = root
                {
                    let file = target.strip_suffix(".md").unwrap_or(target);
                    e.note
                        .strip_prefix(root)
                        .is_ok_and(|path| path.with_extension("") == std::path::Path::new(file))
                } else {
                    matches_link(e, target)
                }
            });
            let (i, _) = matches.next()?;
            return matches.next().is_none().then_some(i);
        }
    }
    None
}

/// What a reader sees of a link to `target` that says no words of its own:
/// the title of the note, when the writer pointed at a file.
pub fn link_name(p: &Project, target: &str) -> String {
    let path = target.contains('/');
    let mut there = p.nodes.iter().filter(|n| {
        n.kind == Kind::Scene
            && if path {
                n.path
                    .strip_prefix(&p.root)
                    .is_ok_and(|at| at.with_extension("") == Path::new(target))
            } else {
                n.path.file_stem().is_some_and(|stem| stem == target)
            }
    });
    match there.next() {
        Some(n) => n.title.clone(),
        None if path => crate::titles::of_file(Path::new(target)),
        None => target.to_string(),
    }
}

pub(crate) fn matches_link(entry: &Entry, target: &str) -> bool {
    let target = target.strip_suffix(".md").unwrap_or(target);
    if target.contains('/') {
        return entry.note.with_extension("").ends_with(target);
    }
    entry.note.file_stem().is_some_and(|stem| stem == target)
        || entry.title == target
        || entry.names.iter().any(|name| name == target)
}

/// One scene that mentions a note.
#[derive(Debug, Clone, PartialEq)]
pub struct Appearance {
    pub scene: PathBuf,
    pub place: String,
    pub count: usize,
}

/// Every manuscript scene that mentions this note by any of its names, in
/// book order.
pub fn appearances(p: &Project, parents: &[Option<usize>], entry: &Entry) -> Vec<Appearance> {
    let one = std::slice::from_ref(entry);
    let mut out = Vec::new();
    for &r in &p.roots {
        walk(p, parents, r, one, &mut out);
    }
    out
}

fn walk(
    p: &Project,
    parents: &[Option<usize>],
    idx: usize,
    one: &[Entry],
    out: &mut Vec<Appearance>,
) {
    let n = &p.nodes[idx];
    if p.in_trash(idx) || !n.in_manuscript {
        return;
    }
    if n.kind == Kind::Scene {
        let count: usize = n.body.split('\n').map(|l| spans(l, one).len()).sum();
        if count > 0 {
            out.push(Appearance {
                scene: n.path.clone(),
                place: search::place_of(p, parents, idx),
                count,
            });
        }
    }
    for &c in &n.children {
        walk(p, parents, c, one, out);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dice::many;
    use std::fs;

    #[test]
    fn aliases_read_both_ways_obsidian_writes_them() {
        assert_eq!(
            aliases("title: Kaelen\naliases: [Kae, \"the Ferryman\"]\n"),
            ["Kae", "the Ferryman"]
        );
        assert_eq!(
            aliases("aliases:\n  - Kae\n  - the Ferryman\nstatus: x\n"),
            ["Kae", "the Ferryman"]
        );
        assert!(aliases("title: Kaelen\n").is_empty());
    }

    fn entry(title: &str, names: &[&str]) -> Entry {
        Entry::new(
            PathBuf::from(format!("{title}.md")),
            title.into(),
            "Characters".into(),
            names.iter().map(|s| s.to_string()).collect(),
        )
    }

    #[test]
    fn names_match_whole_words_longest_first_and_keep_their_possessive_out() {
        let e = vec![
            entry("Kaelen Voss", &["Kaelen Voss", "Kaelen"]),
            entry("Wren", &["Wren"]),
        ];
        let line = "Kaelen Voss nodded. Kaelen's hand, then Wren. Wrenna laughed.";
        let found = spans(line, &e);
        let text = |s: usize, e: usize| line.chars().skip(s).take(e - s).collect::<String>();
        assert_eq!(
            found
                .iter()
                .map(|&(s, e, _)| text(s, e))
                .collect::<Vec<_>>(),
            ["Kaelen Voss", "Kaelen", "Wren"]
        );
        assert_eq!(found[1].2, 0);
        assert_eq!(found[2].2, 1);
    }

    #[test]
    fn a_link_under_the_cursor_finds_its_note() {
        let e = vec![entry("Kaelen", &["Kaelen"])];
        let line = "See [[01-Kaelen|him]] now";
        let mut e2 = e.clone();
        e2[0].note = PathBuf::from("notes/01-Characters/01-Kaelen.md");
        assert_eq!(link_at(line, 8, &e2), Some(0));
        assert_eq!(link_at(line, 1, &e2), None);
        assert_eq!(link_at(line, 24, &e2), None);
        let mut other = e2[0].clone();
        other.note = PathBuf::from("places/01-Kaelen.md");
        e2.push(other);
        assert_eq!(link_at("é [[places/01-Kaelen.md]]", 4, &e2), Some(1));
        e2[0].note = "/novel/notes/places/01-Kaelen.md".into();
        e2[1].note = "/novel/places/01-Kaelen.md".into();
        assert_eq!(
            link_at_root(
                "[[places/01-Kaelen]]",
                4,
                &e2,
                Some(std::path::Path::new("/novel"))
            ),
            Some(1)
        );
    }

    #[test]
    fn the_index_and_appearances_come_from_the_files() {
        let d = std::env::temp_dir().join(format!("grimoire-codex-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(d.join("manuscript/01-Act-One/01-Chapter-One")).unwrap();
        fs::create_dir_all(d.join("notes/01-Characters")).unwrap();
        fs::create_dir_all(d.join("notes/03-Regions")).unwrap();
        fs::write(
            d.join("manuscript/01-Act-One/01-Chapter-One/01-Gravel.md"),
            "Kae waited. Kaelen Voss came.\nKaelen left.\n",
        )
        .unwrap();
        fs::write(
            d.join("manuscript/01-Act-One/01-Chapter-One/02-Tide.md"),
            "Nobody here.\n",
        )
        .unwrap();
        fs::write(
            d.join("notes/01-Characters/01-Kaelen-Voss.md"),
            "---\ntitle: Kaelen Voss\naliases: [Kae]\n---\n\nGrey eyes.\n",
        )
        .unwrap();
        fs::write(
            d.join("notes/03-Regions/01-Ashen-Reach.md"),
            "---\ntitle: Ashen Reach\n---\n\nAsh.\n",
        )
        .unwrap();
        let p = Project::load(&d).unwrap();
        let parents = p.parents();
        let ordinary = |w: &str| matches!(w, "ashen" | "reach");
        let idx = index(&p, &parents, &ordinary);
        let kaelen = idx.iter().find(|e| e.title == "Kaelen Voss").unwrap();
        assert_eq!(
            kaelen.names,
            ["Kaelen Voss", "Kaelen", "Voss", "Kae"],
            "a surname on its own means them too"
        );
        assert_eq!(kaelen.section, "Characters");
        let reach = idx.iter().find(|e| e.title == "Ashen Reach").unwrap();
        assert_eq!(reach.section, "Regions", "a notebook folder of its own");
        assert_eq!(
            reach.names,
            ["Ashen Reach"],
            "ordinary words aren't names on their own"
        );
        let seen = appearances(&p, &parents, kaelen);
        assert_eq!(seen.len(), 1);
        assert_eq!(seen[0].count, 3);
        assert_eq!(seen[0].place, "Act One › Chapter One › Gravel");
        fs::remove_dir_all(&d).unwrap();
    }

    /// Characters and Places are sections of their own now; a note there is
    /// in that section, however deep it sits.
    #[test]
    fn a_note_in_a_section_is_in_that_section() {
        let d =
            std::env::temp_dir().join(format!("grimoire-codex-sections-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(d.join("manuscript/01-Part-One/01-Chapter-One")).unwrap();
        fs::create_dir_all(d.join("characters/01-Crew")).unwrap();
        fs::create_dir_all(d.join("places")).unwrap();
        fs::write(d.join("characters/wren.md"), "---\ntitle: Wren\n---\n").unwrap();
        fs::write(
            d.join("characters/01-Crew/01-Bo.md"),
            "---\ntitle: Bo\n---\n",
        )
        .unwrap();
        fs::write(d.join("places/harbour.md"), "---\ntitle: Harbour\n---\n").unwrap();
        let p = Project::load(&d).unwrap();
        let idx = index(&p, &p.parents(), &|_| false);
        let section = |t: &str| idx.iter().find(|e| e.title == t).unwrap().section.clone();
        assert_eq!(section("Wren"), "Characters");
        assert_eq!(section("Bo"), "Characters");
        assert_eq!(section("Harbour"), "Places");
        fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn a_name_is_seen_with_either_apostrophe_and_not_in_a_contraction() {
        let e = vec![
            entry("O'Brien", &["O'Brien"]),
            entry("Don", &["Don"]),
            entry("Zoë", &["Zoë"]),
        ];
        assert_eq!(spans("O’Brien’s coat", &e), vec![(0, 7, 0)]);
        assert_eq!(spans("O'Brien's coat", &e), vec![(0, 7, 0)]);
        assert_eq!(spans("Don’t, Don. Don't!", &e), vec![(7, 10, 1)]);
        // The accent as a code of its own, behind the letter.
        assert_eq!(spans("and Zoe\u{308} ran", &e), vec![(4, 8, 2)]);
        let names = names_of("Zoe\u{308} Quill", None, &|_| false);
        assert_eq!(names, ["Zoe\u{308} Quill", "Quill", "Zoe\u{308}"]);
    }

    #[test]
    fn names_are_found_quickly_and_all_of_them() {
        const WORDS: [&str; 16] = [
            "Ada",
            "Quill",
            "Ada Quill",
            "Don",
            "O'Brien",
            "O’Brien",
            "Zoë",
            "Zoe\u{308}",
            "Quill Pen",
            "Mr. Don",
            "the",
            "’s",
            "'t",
            " ",
            ", ",
            "—",
        ];
        many(30, |seed, d| {
            for step in 0..500 {
                let line: String = (0..d.below(9)).map(|_| *d.pick(&WORDS)).collect();
                let e: Vec<Entry> = (0..1 + d.below(4))
                    .map(|_| {
                        let names = [*d.pick(&WORDS[..11]), *d.pick(&WORDS[..11])];
                        let mut e = entry(names[0], &names);
                        e.names.sort_by_key(|n| Reverse(n.chars().count()));
                        entry(
                            names[0],
                            &e.names.iter().map(String::as_str).collect::<Vec<_>>(),
                        )
                    })
                    .collect();
                // Every name in turn, the longest first, where no other is yet.
                let mut names: Vec<(usize, &String)> = Vec::new();
                for (i, entry) in e.iter().enumerate() {
                    names.extend(entry.names.iter().map(|n| (i, n)));
                }
                let long = |n: &str| Reading::of(n, true).signs.len();
                names.sort_by_key(|(_, n)| Reverse(long(n)));
                let mut want: Vec<(usize, usize, usize)> = Vec::new();
                for (i, name) in names {
                    for (from, to) in search::matches_with(&line, name, Default::default()) {
                        if want.iter().all(|&(a, b, _)| to <= a || b <= from) {
                            want.push((from, to, i));
                        }
                    }
                }
                want.sort();
                assert_eq!(spans(&line, &e), want, "{seed}/{step}: {line:?} {e:?}");
            }
        });
    }
}
