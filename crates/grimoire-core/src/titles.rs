//! What a part or a chapter is called.
//!
//! A scene has its title inside its file. A part and a chapter are folders, so
//! their title is the folder's name: `02-The-Long-Way` is "The Long Way". Not
//! every title fits in a folder's name, though. Windows takes no colon and no
//! question mark, and a dash stands for a space. So when the name can't say
//! the title exactly, the folder also holds a small hidden file, [`FILE`],
//! with the title as the writer typed it.
//!
//! The folder's name stays in charge. Rename the folder anywhere else and the
//! file doesn't belong to it any more, so the new name is the title. A
//! Grimoire from before this file passes over it, as it does over every
//! hidden file, and shows the folder's name.

use std::fs;
use std::path::Path;

use crate::names;

/// The file in a part's or a chapter's folder with its exact title.
pub const FILE: &str = ".title";

#[derive(serde::Deserialize)]
struct Kept {
    title: String,
    /// The folder's name without its number, which changes when it moves.
    folder: String,
}

/// The title of the part or chapter in the folder `dir`.
pub(crate) fn of_folder(dir: &Path) -> String {
    let name = name_of(dir);
    fs::read_to_string(dir.join(FILE))
        .ok()
        .and_then(|text| toml::from_str::<Kept>(&text).ok())
        .filter(|kept| {
            let composed = |s: &str| names::nfc(Path::new(s));
            composed(&kept.folder) == composed(after_number(&name)) && !kept.title.trim().is_empty()
        })
        .map(|kept| kept.title)
        .unwrap_or_else(|| from_name(&name))
}

/// The title of whatever is at `path`: a part, a chapter or a scene.
pub(crate) fn of(path: &Path) -> String {
    if path.is_dir() {
        return of_folder(path);
    }
    let front = fs::read_to_string(path)
        .ok()
        .and_then(|raw| crate::project::front_title(&raw));
    front.unwrap_or_else(|| of_file(path))
}

/// The title a scene's or a note's file name says, for one that has no title
/// inside.
pub(crate) fn of_file(path: &Path) -> String {
    let name = name_of(path);
    from_name(name.strip_suffix(".md").unwrap_or(&name))
}

/// Make `title` the title of the folder `dir`, which already has its name.
/// Nothing is written when the name says the title by itself. The words are
/// all in place by now, so a title that can't be kept is no reason to fail:
/// the folder's name is still there to show.
pub(crate) fn keep(dir: &Path, title: &str) {
    let name = name_of(dir);
    let title = title.split_whitespace().collect::<Vec<_>>().join(" ");
    let path = dir.join(FILE);
    if title.is_empty() || from_name(&name) == title {
        if path.is_file() {
            let _ = fs::remove_file(path);
        }
        return;
    }
    let line = |s: &str| toml::Value::from(s).to_string();
    let text = format!(
        "# This folder's title, just as it was typed. Rename the folder and its new name counts.\n\
         title = {}\nfolder = {}\n",
        line(&title),
        line(after_number(&name)),
    );
    if fs::read_to_string(&path).is_ok_and(|now| now == text) {
        return;
    }
    let _ = crate::atomic::write_text(&path, &text);
}

/// The title file of the folder `dir` as it was, or gone when there was none.
pub(crate) fn put_back(dir: &Path, was: Option<&str>) {
    let path = dir.join(FILE);
    let _ = match was {
        Some(text) => crate::atomic::write_text(&path, text),
        None if path.is_file() => fs::remove_file(path).map_err(Into::into),
        None => Ok(()),
    };
}

fn name_of(dir: &Path) -> String {
    dir.file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_default()
}

const BETWEEN: [char; 3] = ['-', '_', ' '];

/// The number in front of a name that puts it in order, how many digits it
/// has, and the name without it: `07-Low-Tide.md` is (7, 2, "Low-Tide.md").
///
/// A number that belongs to the name isn't one: a date (`2024-12-24 Diary`),
/// a year (`1984`, `1984 notes`), `3rd Street`, `1.5 Miles`. Grimoire never
/// makes such a name, but other apps do, and moving or renaming the file must
/// not take the date away.
pub(crate) fn order_number(name: &str) -> Option<(usize, usize, &str)> {
    let stem = name.strip_suffix(".md").unwrap_or(name);
    let width = stem
        .find(|c: char| !c.is_ascii_digit())
        .unwrap_or(stem.len());
    let number: usize = stem[..width].parse().ok()?;
    let after = &stem[width..];
    let from_zero = stem.starts_with('0');
    if !from_zero {
        let year = width == 4 && (1000..3000).contains(&number);
        if date_at_start(stem).is_some() || (year && (after.is_empty() || after.starts_with(' '))) {
            return None;
        }
    }
    let rest = if after.is_empty() || after.starts_with(BETWEEN) {
        after
    } else {
        // `01. The Storm`, `3) The Storm`, `01TheStorm`.
        match after.strip_prefix(['.', ')']) {
            Some(r) if !r.starts_with(|c: char| c.is_ascii_digit()) => r,
            _ if from_zero => after,
            _ => return None,
        }
    };
    let rest = rest.trim_start_matches(BETWEEN);
    Some((number, width, &name[stem.len() - rest.len()..]))
}

/// How long the date at the start of `name` is, if there is one there:
/// `2024-12-24` or `20241224`.
fn date_at_start(name: &str) -> Option<usize> {
    let bytes = name.as_bytes();
    let (month, day, end) = match bytes.get(4)? {
        b'-' | b'_' | b'.' | b' ' if bytes.get(7) == bytes.get(4) => (5, 8, 10),
        _ => (4, 6, 8),
    };
    let number = |from: usize, to: usize| -> Option<u32> {
        let digits = bytes.get(from..to)?;
        digits.iter().try_fold(0, |n, b| {
            b.is_ascii_digit().then(|| n * 10 + u32::from(b - b'0'))
        })
    };
    let a_day = (1000..3000).contains(&number(0, 4)?)
        && (1..=12).contains(&number(month, month + 2)?)
        && (1..=31).contains(&number(day, end)?)
        && !bytes.get(end).is_some_and(u8::is_ascii_digit);
    a_day.then_some(end)
}

/// A name in the Trash without the time it went there, and without the count
/// that keeps two apart that went in the same second:
/// `1727380000-2-01-Scene-One.md` was `01-Scene-One.md`.
pub(crate) fn without_stamp(name: &str) -> &str {
    let number = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    let Some((stamp, rest)) = name.split_once('-') else {
        return name;
    };
    if stamp.len() < 9 || !number(stamp) {
        return name;
    }
    match rest.split_once('-') {
        Some((count, rest)) if count.len() == 1 && number(count) => rest,
        _ => rest,
    }
}

/// `02-The-Long-Way` → `The-Long-Way`: the name without the number that puts
/// it in order. A name that's nothing but a number keeps it.
fn after_number(name: &str) -> &str {
    let name = without_stamp(name);
    match order_number(name) {
        Some((_, _, rest)) if !rest.is_empty() => rest,
        _ => name,
    }
}

/// The title a name on disk says. The first number is its place, and so is
/// one after it that starts with a zero (`01-02-The-Storm`). Any other number
/// is the writer's: `01-24-Hours-Later` is "24 Hours Later".
pub(crate) fn from_name(name: &str) -> String {
    let mut rest = after_number(name);
    while rest.starts_with('0') && after_number(rest) != rest {
        rest = after_number(rest);
    }
    spoken(rest)
}

/// `The-Long-Way` → "The Long Way". A name in small letters only gets its
/// capitals; one with capitals has the ones the writer typed. A date stays
/// the way it's written.
pub(crate) fn spoken(name: &str) -> String {
    let (date, name) = name.split_at(date_at_start(name).unwrap_or(0));
    let small = !name.chars().any(char::is_uppercase);
    let words: Vec<String> = name
        .split(BETWEEN)
        .filter(|w| !w.is_empty())
        .map(|w| {
            if small {
                crate::project::capital(w)
            } else {
                w.to_string()
            }
        })
        .collect();
    let words = crate::project::rejoin_numbers(&words);
    let gap = if date.is_empty() || words.is_empty() {
        ""
    } else {
        " "
    };
    format!("{date}{gap}{words}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::project::{Project, create, move_item, rename, restore, trash};
    use std::path::PathBuf;

    const TITLES: [&str; 19] = [
        "Chapter 1: The Wall",
        "The King’s Speech",
        "24 Hours Later",
        "1943",
        "007",
        "The Road to Nowhere",
        "a small beginning",
        "Mother-in-Law",
        "Who Is There?",
        "“…and Then?”",
        "Café — Noir",
        "Smile 😀",
        "???",
        "2027-03-01, a Monday",
        "हिन्दी की कहानी",
        "ตอนที่ ๑ น้ำตก",
        "می‌خواهم",
        "第一章：風",
        "C:\\con",
    ];

    fn book(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("grimoire-titles-{tag}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(d.join("manuscript")).unwrap();
        fs::write(d.join("novel.toml"), "title = \"T\"\n").unwrap();
        d
    }

    /// What the outline calls the folder `dir` when the book is opened.
    fn shown(root: &Path, dir: &Path) -> String {
        let p = Project::load(root).unwrap();
        let node = p.nodes.iter().find(|n| n.path == dir);
        node.unwrap_or_else(|| panic!("{} isn't in the outline", dir.display()))
            .title
            .clone()
    }

    #[test]
    fn a_chapter_is_called_exactly_what_the_writer_typed() {
        let d = book("made");
        for title in TITLES {
            let made = create(&d.join("manuscript"), title, true).unwrap();
            assert_eq!(shown(&d, &made), title);
        }
        fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn a_renamed_chapter_is_too_and_keeps_its_place() {
        let d = book("renamed");
        create(&d.join("manuscript"), "First", true).unwrap();
        let mut at = create(&d.join("manuscript"), "Second", true).unwrap();
        for title in TITLES {
            at = rename(&at, title).unwrap();
            assert_eq!(shown(&d, &at), title);
            assert!(name_of(&at).starts_with("02-"), "{}", at.display());
        }
        // Only a mark or a capital changes: the folder's name can stay, the
        // title can't.
        for title in ["The Wall", "The Wall?", "The wall?", "The Wall"] {
            at = rename(&at, title).unwrap();
            assert_eq!(shown(&d, &at), title);
        }
        assert!(!at.join(FILE).exists(), "its name says it by itself again");
        fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn a_plain_title_needs_no_file() {
        let d = book("plain");
        for title in [
            "Chapter One",
            "Act 2",
            "Chapter Twenty-Seven",
            "The Lamp's Light",
        ] {
            let made = create(&d.join("manuscript"), title, true).unwrap();
            assert_eq!(fs::read_dir(&made).unwrap().count(), 0, "{title}");
            assert_eq!(shown(&d, &made), title);
        }
        fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn a_folder_renamed_anywhere_else_goes_by_its_new_name() {
        let d = book("elsewhere");
        let made = create(&d.join("manuscript"), "Who Is There?", true).unwrap();
        let renamed = d.join("manuscript/01-The-Visitor");
        fs::rename(&made, &renamed).unwrap();
        assert_eq!(shown(&d, &renamed), "The Visitor");
        // Only its number: that's a move, and the title stays.
        let made = create(&d.join("manuscript"), "Who Is There?", true).unwrap();
        let moved = d.join("manuscript/07-Who-Is-There");
        fs::rename(&made, &moved).unwrap();
        assert_eq!(shown(&d, &moved), "Who Is There?");
        // A file that says nothing sensible is no title at all.
        for strange in [
            "title = [",
            "",
            "title = \" \"\nfolder = \"Who-Is-There\"\n",
        ] {
            fs::write(moved.join(FILE), strange).unwrap();
            assert_eq!(shown(&d, &moved), "Who Is There", "{strange}");
        }
        fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn a_title_goes_where_its_chapter_goes() {
        let d = book("goes");
        let ms = d.join("manuscript");
        create(&ms, "One", true).unwrap();
        let made = create(&ms, "Two: The Wall", true).unwrap();
        let moved = move_item(&d, &made, true).unwrap().target;
        assert!(name_of(&moved).starts_with("01-"));
        assert_eq!(shown(&d, &moved), "Two: The Wall");
        let gone = trash(&d, &moved).unwrap();
        assert_eq!(shown(&d, &gone), "Two: The Wall");
        let back = restore(&d, &gone).unwrap();
        assert_eq!(shown(&d, &back), "Two: The Wall");
        // And into a copy of the book, and out of it again.
        let into = d.with_extension("copies");
        let _ = fs::remove_dir_all(&into);
        let day = chrono::NaiveDate::from_ymd_opt(2027, 1, 2).unwrap();
        let zip = crate::shelf::save_copy(&d, "T", &into, day).unwrap();
        let opened = crate::shelf::open_copy(&zip, &into).unwrap();
        let there = opened.join(back.strip_prefix(&d).unwrap());
        assert_eq!(shown(&opened, &there), "Two: The Wall");
        fs::remove_dir_all(&into).unwrap();
        fs::remove_dir_all(&d).unwrap();
    }

    /// Books from before the file: the title their folder's name says.
    #[test]
    fn a_folders_name_is_read_the_way_it_was_typed() {
        for (name, title) in [
            ("01-The-Archive", "The Archive"),
            ("01-the-archive", "The Archive"),
            ("07-Chapter-Twenty-Seven", "Chapter Twenty-Seven"),
            ("02-The-Road-to-Nowhere", "The Road to Nowhere"),
            ("01-24-Hours-Later", "24 Hours Later"),
            ("03-1943", "1943"),
            ("01-02-The-Storm", "The Storm"),
            ("12 The Storm", "The Storm"),
            ("12", "12"),
            ("The_Storm", "The Storm"),
            ("02-St.-Mary's", "St. Mary's"),
            // In the Trash.
            ("1727380000-12-Chapter-Twelve", "Chapter Twelve"),
            ("1727380000-2-12-Chapter-Twelve", "Chapter Twelve"),
            ("1727380000-The-Archive", "The Archive"),
            // From another app.
            ("2024-12-24", "2024-12-24"),
            ("2024-12-24 Diary", "2024-12-24 Diary"),
            ("03-2024-12-24 Diary", "2024-12-24 Diary"),
            ("20241224 Diary", "20241224 Diary"),
            ("2024-13-24 Diary", "13 24 Diary"),
            ("1984", "1984"),
            ("1984 notes", "1984 Notes"),
            ("1001-the-storm", "The Storm"),
            ("202412241530 The Storm", "The Storm"),
            ("3rd Street", "3rd Street"),
            ("1.5 Miles", "1.5 Miles"),
            ("01. The Storm", "The Storm"),
            ("3) The Storm", "The Storm"),
            ("01TheStorm", "TheStorm"),
            ("0", "0"),
            ("", ""),
        ] {
            assert_eq!(from_name(name), title, "{name}");
        }
    }
}
