//! Which books this machine has had open: the last one, which `grimoire`
//! with no arguments opens, and a few before it for *Open another book…*.
//! `~/.config/grimoire/state.toml`, one `key = "value"` per line.

use grimoire_core::paths::home;
use std::path::{Path, PathBuf};

/// How many books *Open another book…* remembers.
const KEEP: usize = 8;

/// Where a first-time book goes if the writer never names one.
pub fn default_root() -> PathBuf {
    home().join("Documents").join("Grimoire")
}

/// Which books were open, in the config folder.
pub fn state_in(config: &Path) -> PathBuf {
    config.join("state.toml")
}

pub fn is_book(p: &Path) -> bool {
    p.join("manuscript").is_dir()
}

/// Shorten the home folder to ~ so printed paths stay readable.
pub fn pretty(p: &Path) -> String {
    pretty_from(&home(), p)
}

/// The same, for the home folder of somebody in particular.
pub fn pretty_from(home: &Path, p: &Path) -> String {
    let s = p.display().to_string();
    // Windows canonicalises to the \\?\C:\… form; nobody wants to read that.
    let s = s.strip_prefix(r"\\?\").map(str::to_string).unwrap_or(s);
    let h = home.display().to_string();
    let h = h.trim_end_matches(['/', '\\']);
    match s.strip_prefix(h) {
        // "/home/ada2" is somebody else, and no home folder is no `~`.
        Some(rest) if rest.is_empty() || rest.starts_with(['/', '\\']) => match h {
            "" | "." => s,
            _ => format!("~{rest}"),
        },
        _ => s,
    }
}

fn values(state: &Path, key: &str) -> Vec<PathBuf> {
    let Ok(s) = std::fs::read_to_string(state) else {
        return Vec::new();
    };
    let lead = format!("{key} = ");
    s.lines()
        .filter_map(|l| l.strip_prefix(&lead))
        .map(|v| v.trim().trim_matches('"'))
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .collect()
}

pub fn last(state: &Path) -> Option<PathBuf> {
    values(state, "last").into_iter().next()
}

/// The books opened here, newest first, leaving out any that have gone.
pub fn recent(state: &Path) -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = Vec::new();
    for p in values(state, "last")
        .into_iter()
        .chain(values(state, "recent"))
    {
        if is_book(&p) && !out.contains(&p) {
            out.push(p);
        }
    }
    out
}

/// `root` is the book open now: next launch opens it, and it heads the list.
/// A book that isn't there just now keeps its place, for when its drive is
/// plugged in again.
pub fn remember(state: &Path, root: &Path) {
    if let Some(dir) = state.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let mut body = format!("last = \"{}\"\n", root.display());
    let mut listed = vec![root.to_path_buf()];
    let (mut here, mut away) = (1, 0);
    for p in values(state, "last")
        .into_iter()
        .chain(values(state, "recent"))
    {
        let n = if is_book(&p) { &mut here } else { &mut away };
        if listed.contains(&p) || *n == KEEP {
            continue;
        }
        *n += 1;
        body.push_str(&format!("recent = \"{}\"\n", p.display()));
        listed.push(p);
    }
    let _ = grimoire_core::atomic::write_text(state, &body);
}

/// A book's title from its `novel.toml`, or its folder's name.
pub fn title(root: &Path) -> String {
    grimoire_core::shelf::book_title(root).unwrap_or_else(|| {
        root.file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| "Untitled".into())
    })
}

/// A new folder in `dir` for a book called `title`, numbered if that name
/// is taken.
pub fn beside(dir: &Path, title: &str) -> PathBuf {
    let name = grimoire_core::names::stem(title).replace('-', " ");
    let mut path = dir.join(&name);
    let mut n = 2;
    while path.exists() {
        path = dir.join(format!("{name} {n}"));
        n += 1;
    }
    path
}

/// "12 chapters, 40 scenes, 84,210 words".
pub fn tally(d: &grimoire_core::import::Draft) -> String {
    let n = |k: usize, one: &str, many: &str| {
        format!(
            "{} {}",
            grimoire_core::manuscript::commas(k),
            if k == 1 { one } else { many }
        )
    };
    format!(
        "{}, {}, {}",
        n(d.chapters(), "chapter", "chapters"),
        n(d.scenes(), "scene", "scenes"),
        n(d.words(), "word", "words")
    )
}

/// What was typed for a book's folder, as a path: `~/…` and `/…` are taken
/// as they are, and a plain name goes in the books folder, `home`, where
/// every book started by name is kept. A file dropped on the window comes in
/// the terminal's own writing: see [`as_dropped`].
pub fn typed_path(books_home: &Path, typed: &str) -> Option<PathBuf> {
    let place = |words: &str| {
        if words == "~" {
            return home();
        }
        let below = words.strip_prefix("~/");
        #[cfg(windows)]
        let below = below.or_else(|| words.strip_prefix("~\\"));
        // A whole path takes the place of the books folder.
        below.map_or_else(|| books_home.join(words), |rest| home().join(rest))
    };
    let typed = typed.trim();
    if typed.is_empty() {
        return None;
    }
    // What is there under exactly these words is what was meant: a name can
    // have quotes and backslashes of its own.
    let just_so = place(typed);
    if just_so.exists() {
        return Some(just_so);
    }
    match as_dropped(typed) {
        Some(words) if words.trim().is_empty() => None,
        Some(words) => Some(place(&words)),
        None => Some(just_so),
    }
}

/// The path in what a terminal writes when a file is dropped on it: in
/// quotes, with a backslash before each odd sign, or as a `file://` address,
/// each as the terminal likes. None when it's none of these, so the words are
/// a name somebody typed.
fn as_dropped(typed: &str) -> Option<String> {
    if let Some(address) = typed.strip_prefix("file:/") {
        return from_address(address);
    }
    if cfg!(windows) {
        let inside = |q: char| typed.strip_prefix(q)?.strip_suffix(q);
        return inside('"').or_else(|| inside('\'')).map(str::to_string);
    }
    let mut out = String::new();
    let mut chars = typed.chars();
    if !typed.starts_with(['\'', '"']) {
        // A backslash before a letter is one of the name's own.
        while let Some(c) = chars.next() {
            match chars.clone().next() {
                Some(next) if c == '\\' && !next.is_alphanumeric() => {
                    out.push(next);
                    chars.next();
                }
                _ => out.push(c),
            }
        }
        return Some(out);
    }
    // In quotes from the first sign to the last, or they are the name's own:
    // 'Tis the Season. A quote in the name is written '\'' or '"'"'.
    while let Some(c) = chars.next() {
        match c {
            '\'' => loop {
                match chars.next()? {
                    '\'' => break,
                    c => out.push(c),
                }
            },
            '"' => loop {
                match chars.next()? {
                    '"' => break,
                    '\\' if chars.clone().next().is_some_and(|n| "\"\\$`".contains(n)) => {
                        out.extend(chars.next());
                    }
                    c => out.push(c),
                }
            },
            '\\' => out.push(chars.next()?),
            _ => return None,
        }
    }
    Some(out)
}

/// The path in a `file://` address, given from its second slash on: every
/// `%20` is a space again.
fn from_address(rest: &str) -> Option<String> {
    let path = match rest.strip_prefix('/') {
        // `file://` and the computer's name, mostly none, before the path.
        Some(with_host) => &with_host[with_host.find('/')?..],
        None => return from_address(&format!("//{rest}")),
    };
    let mut bytes = Vec::new();
    let mut left = path.as_bytes();
    while let [b, more @ ..] = left {
        let sign = (*b == b'%')
            .then(|| std::str::from_utf8(more.get(..2)?).ok())
            .flatten()
            .and_then(|two| u8::from_str_radix(two, 16).ok());
        bytes.push(sign.unwrap_or(*b));
        left = if sign.is_some() { &more[2..] } else { more };
    }
    let path = String::from_utf8(bytes).ok()?;
    // `/C:/Books` is `C:/Books`.
    let drive = cfg!(windows) && path.as_bytes().get(2) == Some(&b':');
    Some(if drive { path[1..].to_string() } else { path })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_home_folder_itself_is_written_short() {
        let short = |home: &str, p: &str| pretty_from(Path::new(home), Path::new(p));
        assert_eq!(short("/home/ada", "/home/ada/Books/One"), "~/Books/One");
        assert_eq!(short("/home/ada", "/home/ada"), "~");
        assert_eq!(short("/home/ada/", "/home/ada/Books"), "~/Books");
        assert_eq!(short("/home/ada", "/home/ada2/Books"), "/home/ada2/Books");
        assert_eq!(short("", "/srv/Books"), "/srv/Books");
        assert_eq!(short(".", "./Books"), "./Books");
    }

    #[test]
    fn the_newest_book_leads_and_gone_ones_drop_out() {
        let dir = std::env::temp_dir().join(format!("grimoire-books-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let book = |n: &str| {
            let p = dir.join(n);
            std::fs::create_dir_all(p.join("manuscript")).unwrap();
            p
        };
        let (a, b, c) = (book("a"), book("b"), book("c"));
        let state = dir.join("state.toml");
        for p in [&a, &b, &c, &a] {
            remember(&state, p);
        }
        assert_eq!(last(&state), Some(a.clone()));
        assert_eq!(recent(&state), vec![a.clone(), c.clone(), b.clone()]);
        std::fs::remove_dir_all(&b).unwrap();
        assert_eq!(recent(&state), vec![a, c]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A book on a stick, and another one opened while the stick is in a
    /// drawer: it's on the list again when the stick is back.
    #[test]
    fn a_book_that_was_away_is_back_on_the_list_with_its_drive() {
        let dir = std::env::temp_dir().join(format!("grimoire-away-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let book = |n: &str| {
            let p = dir.join(n);
            std::fs::create_dir_all(p.join("manuscript")).unwrap();
            p
        };
        let state = dir.join("state.toml");
        let stick = book("stick/long");
        remember(&state, &stick);
        std::fs::rename(dir.join("stick"), dir.join("drawer")).unwrap();
        // More books than the list holds, and more that are gone for good.
        let others: Vec<PathBuf> = (0..KEEP - 1).map(|n| book(&format!("b{n}"))).collect();
        for p in &others {
            remember(&state, p);
        }
        assert_eq!(recent(&state).len(), KEEP - 1, "an away one isn't offered");
        std::fs::rename(dir.join("drawer"), dir.join("stick")).unwrap();
        assert!(recent(&state).contains(&stick));
        for n in 0..3 * KEEP {
            let p = book(&format!("gone{n}"));
            remember(&state, &p);
            std::fs::remove_dir_all(&p).unwrap();
        }
        remember(&state, &others[0]);
        let lines = std::fs::read_to_string(&state).unwrap().lines().count();
        assert!(lines <= 2 * KEEP, "the list grew to {lines}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_plain_name_goes_in_the_books_folder() {
        // Wherever the open book happens to be, a book started by name is
        // kept with the others.
        let open = Path::new("/home/me/Documents/Grimoire Books");
        assert_eq!(
            typed_path(open, "The Long Night"),
            Some(PathBuf::from(
                "/home/me/Documents/Grimoire Books/The Long Night"
            ))
        );
        assert_eq!(
            typed_path(open, "/elsewhere/Book"),
            Some(PathBuf::from("/elsewhere/Book"))
        );
        assert_eq!(typed_path(open, "  "), None);
        assert_eq!(
            typed_path(open, "'/drafts/My Novel.docx'"),
            Some(PathBuf::from("/drafts/My Novel.docx"))
        );
        if !cfg!(windows) {
            assert_eq!(
                typed_path(open, "/drafts/My\\ Novel.docx"),
                Some(PathBuf::from("/drafts/My Novel.docx"))
            );
        }
    }

    /// The ways a terminal writes the file that was dropped on it.
    fn dropped(file: &Path) -> Vec<String> {
        let path = file.to_str().unwrap().to_string();
        let forward = path.replace(std::path::MAIN_SEPARATOR, "/");
        let url: String = forward
            .bytes()
            .map(|b| match b {
                b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'/' | b'.' | b'-' | b'_' | b':' => {
                    char::from(b).to_string()
                }
                _ => format!("%{b:02X}"),
            })
            .collect();
        let slash = if cfg!(windows) { "/" } else { "" };
        let mut ways = vec![path.clone(), format!("file://{slash}{url}")];
        if cfg!(windows) {
            ways.push(format!("\"{path}\""));
        } else {
            ways.push(format!("'{}'", path.replace('\'', "'\\''")));
            ways.push(
                path.chars()
                    .map(|c| match c {
                        '/' | '.' | '-' | '_' => c.to_string(),
                        c if c.is_alphanumeric() => c.to_string(),
                        c => format!("\\{c}"),
                    })
                    .collect(),
            );
            if !path.contains(['"', '$', '`', '\\']) {
                ways.push(format!("\"{path}\""));
            }
        }
        ways
    }

    #[test]
    fn a_file_dropped_on_the_window_is_found_whatever_its_name() {
        let dir = std::env::temp_dir().join(format!("grimoire-dropped-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let mut names = vec![
            "Plain.docx",
            "My Novel.docx",
            "It's Raining.docx",
            "'Tis the Season.docx",
            "Night (second draft) & notes [v2].docx",
            "100% #1, really!.docx",
            "Été à Paris.docx",
        ];
        if !cfg!(windows) {
            names.extend(["He said \"no\" to $5.docx", "AC\\DC.docx", "The Boys'"]);
        }
        for name in names {
            let file = dir.join(name);
            std::fs::write(&file, "x").unwrap();
            for way in dropped(&file) {
                for typed in [way.clone(), format!("{way} "), format!(" {way}")] {
                    assert_eq!(
                        typed_path(Path::new("/books"), &typed).as_deref(),
                        Some(&*file),
                        "typed as {typed}"
                    );
                }
            }
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_name_typed_by_hand_keeps_its_marks() {
        let home = Path::new("/books");
        for name in [
            "'Tis the Season",
            "The Boys'",
            "Finch's \"Last\" Stand",
            "A Winter's Tale",
            "100% Wool",
        ] {
            assert_eq!(typed_path(home, name), Some(home.join(name)), "{name}");
        }
        // Quotes around the whole of it are only quotes.
        assert_eq!(
            typed_path(home, "\"The Long Night\""),
            Some(home.join("The Long Night"))
        );
        if !cfg!(windows) {
            assert_eq!(typed_path(home, "AC\\DC"), Some(home.join("AC\\DC")));
        }
    }
}
