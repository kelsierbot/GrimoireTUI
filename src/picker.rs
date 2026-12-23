//! Which file? The drafts and the books in the places where people keep them,
//! so that nobody has to type a path to bring one in.
//!
//! The look round goes on off the screen's thread: a drive can be slow, and a
//! Mac asks the writer before it lets a program into Documents. It goes by
//! names and dates and opens no file (but the few lines with a book's title):
//! opening one that lives in the cloud would fetch the whole of it.

use std::cmp::Reverse;
use std::collections::{HashSet, VecDeque};
use std::fs;
use std::io::ErrorKind;
use std::path::{MAIN_SEPARATOR, Path, PathBuf, is_separator};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::time::{Duration, Instant, SystemTime};

use grimoire_core::names::{self, fold};
use grimoire_core::{cloud, import, shelf};

use crate::books;

/// How many folders down from a place the look round goes.
const DEEP: usize = 6;
/// More than this is no writing folder, and the look round comes to an end.
const MOST_FOLDERS: usize = 10_000;
const MOST_FOUND: usize = 20_000;

/// Files that hold somebody's draft, though Grimoire can't read it. They're in
/// the list all the same: a writer who can't find theirs has to be told why.
const FOREIGN: &[&str] = &["odt", "rtf", "doc", "docm", "dotx", "pages", "wpd", "rtfd"];

/// Folders with thousands of files in them, none of them anybody's writing.
const CROWDED: &[&str] = &[
    "node_modules",
    "target",
    "vendor",
    "venv",
    "site-packages",
    "__pycache__",
    "__MACOSX",
];

/// What a box is asking for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Wanted {
    Draft,
    Book,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Is {
    /// Word, Markdown or text: it comes in as a new book.
    Draft,
    /// A file that only another program reads.
    Foreign,
    Book,
    /// A copy of a book, one `.zip`.
    Copy,
    /// A folder to look inside, on the way along a typed path.
    Folder,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    pub path: PathBuf,
    pub is: Is,
    /// A book's title, or the file's own name.
    pub name: String,
    /// The folder it's in, for reading: "Documents/Writing".
    pub place: String,
    pub changed: Option<SystemTime>,
    /// Name and folder without capitals and accents, for looking it up.
    plain: String,
}

impl Found {
    fn new(path: PathBuf, is: Is, home: &Path) -> Found {
        let name = match (is, file_name(&path)) {
            (Is::Book, _) => books::title(&path),
            // The top of a drive has no name of its own.
            (_, none) if none.is_empty() => path.display().to_string(),
            (_, name) => name,
        };
        let when = |p: &Path| fs::metadata(p).ok()?.modified().ok();
        let changed = match is {
            // The last writing in it, not the last look at its folder.
            Is::Book => [".grimoire/resume.md", "novel.toml", "manuscript"]
                .iter()
                .filter_map(|p| when(&path.join(p)))
                .max(),
            _ => when(&path),
        };
        // Two books can have one title. The folder tells them apart then.
        let plainly = |name: &str| fold(&names::stem(name));
        let folder = match path.parent() {
            Some(dir) if is != Is::Book || plainly(&file_name(&path)) == plainly(&name) => dir,
            _ => &path,
        };
        let place = match folder.strip_prefix(home) {
            Ok(rest) if rest.as_os_str().is_empty() => "your home folder".to_string(),
            Ok(rest) => rest.display().to_string(),
            Err(_) => books::pretty(folder),
        };
        Found {
            plain: fold(&format!("{name} {place}")),
            path,
            is,
            name,
            place,
            changed,
        }
    }

    /// Word files come first: that's what most drafts are, and somebody with
    /// a thousand notes in Markdown would never see theirs. Then the newest.
    fn rank(&self) -> (bool, Reverse<Option<SystemTime>>) {
        let plain_text = self.is == Is::Draft && !has_ending(&self.path, &["docx"]);
        (plain_text, Reverse(self.changed))
    }
}

fn file_name(path: &Path) -> String {
    path.file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_default()
}

fn has_ending(path: &Path, endings: &[&str]) -> bool {
    path.extension().is_some_and(|e| {
        let e = e.to_string_lossy();
        endings.iter().any(|x| e.eq_ignore_ascii_case(x))
    })
}

/// Some programs keep a whole draft in a folder of their own, which a Mac
/// shows as one file. It's known by its ending, or by the file in it that
/// carries the same ending and a bit more. What's inside is their business.
fn is_a_programs_own(dir: &Path) -> bool {
    let ending = |p: &Path| {
        p.extension()
            .map(|e| e.to_string_lossy().to_lowercase())
            .unwrap_or_default()
    };
    let own = ending(dir);
    has_ending(dir, FOREIGN)
        || own.len() > 3
            && fs::read_dir(dir).into_iter().flatten().flatten().any(|e| {
                let inside = ending(&e.path());
                inside.len() > own.len() && inside.starts_with(&own)
            })
}

/// A program itself, which on a Mac is a folder too.
fn is_a_program(dir: &Path) -> bool {
    dir.join("Contents/Info.plist").is_file()
}

/// The name that *Save a copy* gives a file ends in the day it was saved.
/// Any other `.zip` is somebody's holiday pictures.
fn named_like_a_copy(path: &Path) -> bool {
    let name = file_name(&path.with_extension(""));
    let is_day = |w: &str| chrono::NaiveDate::parse_from_str(w, "%Y-%m-%d").is_ok();
    let mut words = name.rsplit(' ');
    match words.next() {
        Some(last) if is_day(last) => true,
        // The second one from that day.
        Some(n) if n.parse::<u32>().is_ok() => words.next().is_some_and(is_day),
        _ => false,
    }
}

/// What the file or the folder at `path` is to a box that asks for `wanted`.
/// It goes by names and opens nothing.
fn to_pick(path: &Path, folder: bool, wanted: Wanted) -> Option<Is> {
    let draft = wanted == Wanted::Draft;
    if folder {
        return if shelf::is_book(path) {
            (!draft).then_some(Is::Book)
        } else if is_a_programs_own(path) {
            draft.then_some(Is::Foreign)
        } else {
            (!is_a_program(path)).then_some(Is::Folder)
        };
    }
    // Word leaves "~$Draft.docx" beside a draft that's open in it.
    if file_name(path).starts_with("~$") {
        None
    } else if draft && has_ending(path, import::KINDS) {
        Some(Is::Draft)
    } else if draft && has_ending(path, FOREIGN) {
        Some(Is::Foreign)
    } else {
        (!draft && has_ending(path, &["zip"]) && named_like_a_copy(path)).then_some(Is::Copy)
    }
}

/// What's at a path that was typed whole, or dropped. It's taken for what it
/// is, whichever box it came to.
fn at(path: &Path) -> Option<Is> {
    if shelf::is_book(path) {
        Some(Is::Book)
    } else if import::is_draft(path) {
        Some(Is::Draft)
    } else if shelf::is_copy(path) {
        Some(Is::Copy)
    } else if path.is_dir() {
        to_pick(path, true, Wanted::Draft)
    } else {
        (path.exists() && path.extension().is_some()).then_some(Is::Foreign)
    }
}

/// A folder to look in, and how many folders down.
struct Place {
    dir: PathBuf,
    deep: usize,
}

/// Where people keep what they write: Documents, Desktop and Downloads, the
/// folders that a service keeps in step with other computers, and whatever
/// lies loose in the home folder itself.
fn places(home: &Path) -> Vec<Place> {
    let mut dirs = named_by_the_system(home);
    dirs.extend(["Documents", "Desktop", "Downloads"].map(|d| home.join(d)));
    dirs.push(home.join("Library/Mobile Documents/com~apple~CloudDocs"));
    dirs.extend(folders_in(&home.join("Library/CloudStorage")));
    dirs.extend(
        folders_in(home)
            .into_iter()
            .filter(|d| cloud::detect(d).is_some()),
    );
    let mut seen = HashSet::new();
    let mut found: Vec<Place> = dirs
        .into_iter()
        .filter(|d| d.is_dir() && seen.insert(d.clone()))
        .map(|dir| Place { dir, deep: DEEP })
        .collect();
    found.push(Place {
        dir: home.to_path_buf(),
        deep: 0,
    });
    found
}

fn folders_in(dir: &Path) -> Vec<PathBuf> {
    let mut found: Vec<PathBuf> = fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| !e.file_name().to_string_lossy().starts_with('.'))
        .map(|e| e.path())
        .filter(|p| p.is_dir())
        .collect();
    found.sort();
    found
}

/// On Linux these folders go by names in the writer's own language
/// ("Dokumente"), and a small file says which.
fn named_by_the_system(home: &Path) -> Vec<PathBuf> {
    let Ok(list) = fs::read_to_string(home.join(".config/user-dirs.dirs")) else {
        return Vec::new();
    };
    [
        "XDG_DOCUMENTS_DIR=",
        "XDG_DESKTOP_DIR=",
        "XDG_DOWNLOAD_DIR=",
    ]
    .iter()
    .filter_map(|name| {
        let said = list.lines().find_map(|l| l.trim().strip_prefix(name))?;
        let said = said.trim().trim_matches('"');
        let dir = match said.strip_prefix("$HOME") {
            Some(rest) => home.join(rest.trim_start_matches('/')),
            None => PathBuf::from(said),
        };
        // One that's switched off is said to be the home folder.
        (dir.is_absolute() && dir != home).then_some(dir)
    })
    .collect()
}

/// The sticks and drives that are plugged in. They aren't looked through:
/// they're there to go into, after the folders of the home folder.
fn drives(home: &Path) -> Vec<PathBuf> {
    let me = file_name(home);
    let mounts = [
        PathBuf::from("/Volumes"),
        Path::new("/run/media").join(&me),
        Path::new("/media").join(&me),
    ];
    let mut found: Vec<PathBuf> = mounts.iter().flat_map(|m| folders_in(m)).collect();
    // A Mac has a link to its own disk among them.
    found.retain(|d| !d.is_symlink());
    if cfg!(windows) {
        let letters = ('A'..='Z').map(|c| PathBuf::from(format!("{c}:\\")));
        found.extend(letters.filter(|d| d.is_dir()));
    }
    found
}

/// "Documents, Desktop and Downloads", for saying where it looked.
fn named(places: &[Place]) -> String {
    let names: Vec<String> = places
        .iter()
        .filter(|p| p.deep > 0)
        .map(|p| in_words(&p.dir))
        .collect();
    all_of(&names)
}

/// What a writer calls a place.
fn in_words(dir: &Path) -> String {
    let name = file_name(dir);
    // On a Mac what a service keeps lies in a folder with a name for
    // programs: "com~apple~CloudDocs", "GoogleDrive-" and the account.
    let service = dir.components().any(|c| c.as_os_str() == "Library");
    match cloud::detect(dir) {
        Some(client) if service => client.label().to_string(),
        _ => name,
    }
}

/// "one", "one and two", "one, two and three".
fn all_of(names: &[String]) -> String {
    match names.split_last() {
        None => String::new(),
        Some((one, [])) => one.clone(),
        Some((last, rest)) => format!("{} and {last}", rest.join(", ")),
    }
}

/// Go through the places, the near folders before the deep ones, and `tell`
/// what's in each folder. It ends when `tell` says no one is listening.
///
/// A place that the system keeps closed is told too. A Mac asks the writer
/// once, and a "no" said in passing would hide their draft for good.
fn look_round(
    home: &Path,
    places: &[Place],
    wanted: Wanted,
    known: &HashSet<PathBuf>,
    mut tell: impl FnMut(News) -> bool,
) {
    // Each folder once, whatever links lead to it.
    let mut seen = HashSet::new();
    let mut next = VecDeque::new();
    for p in places {
        if let Ok(real) = fs::canonicalize(&p.dir)
            && seen.insert(real.clone())
        {
            next.push_back((p.dir.clone(), real, p.deep));
        }
    }
    let (mut folders, mut files) = (0, 0);
    while let Some((dir, real, deep)) = next.pop_front() {
        folders += 1;
        if folders > MOST_FOLDERS || files > MOST_FOUND {
            return;
        }
        let inside = fs::read_dir(&dir);
        if deep == DEEP && matches!(&inside, Err(e) if e.kind() == ErrorKind::PermissionDenied) {
            tell(News::Closed(in_words(&dir)));
        }
        let mut here = Vec::new();
        for e in inside.into_iter().flatten().flatten() {
            let name = e.file_name().to_string_lossy().to_string();
            let Ok(kind) = e.file_type() else { continue };
            if name.starts_with('.') {
                continue;
            }
            let path = e.path();
            let linked = kind.is_symlink();
            let folder = kind.is_dir() || linked && path.is_dir();
            if folder && CROWDED.contains(&name.as_str()) {
                continue;
            }
            let real = || {
                if linked {
                    fs::canonicalize(&path).unwrap_or_else(|_| path.clone())
                } else {
                    real.join(e.file_name())
                }
            };
            match to_pick(&path, folder, wanted) {
                Some(Is::Folder) => {
                    let real = real();
                    if deep > 0 && seen.insert(real.clone()) {
                        next.push_back((path, real, deep - 1));
                    }
                }
                Some(Is::Book) => {
                    let real = real();
                    if !known.contains(&real) && seen.insert(real) {
                        here.push(Found::new(path, Is::Book, home));
                    }
                }
                Some(is) => here.push(Found::new(path, is, home)),
                None => {}
            }
        }
        files += here.len();
        if !tell(News::Found(here)) {
            return;
        }
    }
}

/// What comes back from the look round.
enum News {
    /// Where it looks, in words, and the drives that are plugged in.
    Places(String, Vec<PathBuf>),
    /// One of them that Grimoire isn't let into.
    Closed(String),
    Found(Vec<Found>),
}

/// What a box has to choose from.
pub struct Picking {
    wanted: Wanted,
    home: PathBuf,
    /// Where it looks, in words.
    pub places: String,
    /// The ones of these that the system keeps closed.
    closed: Vec<String>,
    drives: Vec<PathBuf>,
    /// The books this computer knows of already, the last one open first.
    known: Vec<Arc<Found>>,
    /// The rest, the likeliest first.
    found: Vec<Arc<Found>>,
    looking: Option<Receiver<News>>,
    /// The look round goes on for as long as this is here.
    _here: Arc<()>,
    since: Instant,
    /// What goes with the words in the field, and the folder it's from when
    /// they are a path.
    pub rows: Vec<Arc<Found>>,
    pub folder: Option<PathBuf>,
    /// Why the picked one couldn't be brought in or opened.
    pub wrong: String,
}

impl Picking {
    /// Start looking in the usual places under `home`. `known` are the books
    /// that need no looking for, and `open` is the one that's open. Without
    /// `background` (in a test) the look round is over before this gives back.
    pub fn start(
        wanted: Wanted,
        (known, open): (Vec<PathBuf>, &Path),
        home: Option<&Path>,
        background: bool,
    ) -> Picking {
        let real = |p: &Path| fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
        let mut pass_by = HashSet::from([real(open)]);
        pass_by.extend(known.iter().map(|p| real(p)));
        let here = Arc::new(());
        let listening = Arc::downgrade(&here);
        let (tell, looking) = channel();
        let of = home.unwrap_or(Path::new("")).to_path_buf();
        let mut picking = Picking {
            wanted,
            places: String::new(),
            closed: Vec::new(),
            drives: Vec::new(),
            known: known
                .into_iter()
                .map(|p| Arc::new(Found::new(p, Is::Book, &of)))
                .collect(),
            found: Vec::new(),
            looking: Some(looking),
            _here: here,
            since: Instant::now(),
            rows: Vec::new(),
            folder: None,
            wrong: String::new(),
            home: of,
        };
        let Some(home) = home.map(Path::to_path_buf) else {
            picking.looking = None;
            return picking;
        };
        let look = move || {
            let places = places(&home);
            let drives = if background {
                drives(&home)
            } else {
                Vec::new()
            };
            let _ = tell.send(News::Places(named(&places), drives));
            look_round(&home, &places, wanted, &pass_by, |news| {
                listening.strong_count() > 0 && tell.send(news).is_ok()
            });
        };
        if background {
            std::thread::spawn(look);
        } else {
            look();
            // With its sender gone, the look round is known to be over.
            drop(look);
            picking.hear();
        }
        picking
    }

    /// Whether it's still looking round.
    pub fn looking(&self) -> bool {
        self.looking.is_some()
    }

    /// A path to read, with `~` for the home folder.
    pub fn short(&self, path: &Path) -> String {
        books::pretty_from(&self.home, path)
    }

    /// The places that the system doesn't let Grimoire into, in words.
    pub fn closed(&self) -> Option<String> {
        (!self.closed.is_empty()).then(|| all_of(&self.closed))
    }

    /// Take in what has turned up since the last time, for the words in the
    /// field, and say where the picked row is now. What the writer picked
    /// stays picked; until they can have read the rows it's the first one,
    /// the likeliest, whichever that is by now.
    pub fn catch_up(&mut self, typed: &str, sel: usize) -> Option<usize> {
        if !self.hear() || self.folder.is_some() {
            return None;
        }
        let held = self.rows.get(sel).map(|f| f.path.clone());
        let read = self.since.elapsed() > Duration::from_secs(1);
        self.choose(typed);
        Some(match held {
            Some(path) if sel > 0 || read => {
                self.rows.iter().position(|f| f.path == path).unwrap_or(0)
            }
            None if sel > 0 => self.rows.len(),
            _ => 0,
        })
    }

    /// Whether the look round has sent anything new.
    fn hear(&mut self) -> bool {
        let mut news = false;
        let had = self.found.len();
        while let Some(looking) = &self.looking {
            match looking.try_recv() {
                Ok(News::Places(words, drives)) => (self.places, self.drives) = (words, drives),
                Ok(News::Closed(place)) => self.closed.push(place),
                Ok(News::Found(found)) => self.found.extend(found.into_iter().map(Arc::new)),
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => self.looking = None,
            }
            news = true;
        }
        if self.found.len() > had {
            self.found.sort_by_key(|f| f.rank());
        }
        news
    }

    /// Set the rows to what goes with `typed`: a name to look for, or a path,
    /// which is followed along.
    pub fn choose(&mut self, typed: &str) {
        // "Documents/Novel" goes on from the home folder.
        let from_home = || {
            let path = self.home.join(typed.trim());
            let there = path.exists() || path.parent().is_some_and(Path::is_dir);
            let known = !self.home.as_os_str().is_empty();
            (known && typed.contains(is_separator) && there).then_some(path)
        };
        if let Some(path) = path_in(typed).or_else(from_home) {
            return self.along(&path, typed);
        }
        let words: Vec<String> = typed.split_whitespace().map(fold).collect();
        self.folder = None;
        self.rows = self
            .known
            .iter()
            .chain(&self.found)
            .filter(|f| words.iter().all(|w| f.plain.contains(w.as_str())))
            .cloned()
            .collect();
    }

    /// The rows for a typed path: the file or the book that's there, or what's
    /// in the folder it has come to that goes on like that.
    fn along(&mut self, path: &Path, typed: &str) {
        let found = |path: PathBuf, is: Is| Arc::new(Found::new(path, is, &self.home));
        self.folder = path.parent().map(Path::to_path_buf);
        // Without the slash at the end, if there is one.
        let itself = || path.components().collect::<PathBuf>();
        let start = match at(path) {
            Some(Is::Folder) => {
                self.folder = Some(itself());
                String::new()
            }
            Some(is) => {
                self.rows = vec![found(path.to_path_buf(), is)];
                return;
            }
            // There's no such folder, so there's nothing in it.
            None if typed.trim_end().ends_with(is_separator) => {
                self.folder = Some(itself());
                self.rows = Vec::new();
                return;
            }
            None => file_name(path),
        };
        let like = fold(&start);
        let mut rows: Vec<Arc<Found>> = self
            .folder
            .iter()
            .flat_map(fs::read_dir)
            .flatten()
            .flatten()
            .map(|e| e.path())
            .filter_map(|p| {
                let name = file_name(&p);
                if name.starts_with('.') && !start.starts_with('.') || !fold(&name).contains(&like)
                {
                    return None;
                }
                // Somebody who goes there themselves knows what they called
                // the copy of their book.
                let copy = self.wanted == Wanted::Book && shelf::is_copy(&p);
                let is = to_pick(&p, p.is_dir(), self.wanted).or(copy.then_some(Is::Copy))?;
                Some(found(p, is))
            })
            .collect();
        rows.sort_by_cached_key(|f| match f.is {
            Is::Folder => (true, (false, Reverse(None)), fold(&f.name)),
            _ => (false, f.rank(), String::new()),
        });
        if start.is_empty() && self.folder.as_deref() == Some(&self.home) {
            rows.extend(self.drives.iter().map(|d| found(d.clone(), Is::Folder)));
        }
        self.rows = rows;
    }

    /// How many rows there are to pick from: while no path is followed, a last
    /// one goes through the folders by hand.
    pub fn len(&self) -> usize {
        self.rows.len() + usize::from(self.folder.is_none())
    }

    /// What goes in the field to go through the folders by hand.
    pub fn by_hand(&self) -> String {
        in_folder(&self.home)
    }

    /// What goes in the field to look at the folder over this one.
    pub fn over(&self) -> Option<String> {
        self.folder.as_deref()?.parent().map(in_folder)
    }
}

/// The path in what was typed, if it is one: `/…`, `~/…`, or what a terminal
/// writes when a file is dropped on it. Anything else is a name to look for.
pub fn path_in(typed: &str) -> Option<PathBuf> {
    books::typed_path(Path::new(""), typed).filter(|p| p.has_root())
}

/// What goes in the field to look inside `dir`.
pub fn in_folder(dir: &Path) -> String {
    let mut words = books::pretty(dir);
    if !words.ends_with(is_separator) {
        words.push(MAIN_SEPARATOR);
    }
    words
}

/// "today", "yesterday", "Sep 14" or "Sep 14, 2024".
pub fn day(when: SystemTime, today: chrono::NaiveDate) -> String {
    in_a_word(chrono::DateTime::<chrono::Local>::from(when), today)
}

/// "today", "yesterday", "Dec 11", and the year when it was another one.
pub fn in_a_word(when: chrono::DateTime<chrono::Local>, today: chrono::NaiveDate) -> String {
    use chrono::Datelike;
    let day = when.date_naive();
    match (today - day).num_days() {
        0 => "today".into(),
        1 => "yesterday".into(),
        _ if day.year() == today.year() => day.format("%b %-d").to_string(),
        _ => day.format("%b %-d, %Y").to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc::Sender;

    fn folder(tag: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("grimoire-picker-{tag}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn a_file(name: &str) -> Found {
        Found {
            path: PathBuf::from(name),
            is: Is::Draft,
            name: name.into(),
            place: String::new(),
            changed: None,
            plain: fold(name),
        }
    }

    /// A box whose look round goes on for as long as the sender is there.
    fn still_looking() -> (Picking, Sender<News>) {
        let start = Picking::start(Wanted::Draft, (Vec::new(), Path::new("")), None, false);
        let (tell, looking) = channel();
        let picking = Picking {
            looking: Some(looking),
            ..start
        };
        (picking, tell)
    }

    fn names(picking: &Picking) -> Vec<&str> {
        picking.rows.iter().map(|f| f.name.as_str()).collect()
    }

    /// More turns up while somebody reads. Their row doesn't slip from under
    /// them, and until they can have read it the likeliest is on top.
    #[test]
    fn what_was_picked_stays_picked() {
        let (mut picking, tell) = still_looking();
        assert_eq!(picking.catch_up("", 0), None);
        let notes = vec![a_file("a.md"), a_file("b.md")];
        tell.send(News::Found(notes)).unwrap();
        assert_eq!(picking.catch_up("", 0), Some(0));
        assert_eq!(names(&picking), ["a.md", "b.md"]);

        // At once: the draft goes on top and is picked.
        tell.send(News::Found(vec![a_file("one.docx")])).unwrap();
        assert_eq!(picking.catch_up("", 0), Some(0));
        assert_eq!(names(&picking), ["one.docx", "a.md", "b.md"]);

        // Somebody went down to a.md.
        tell.send(News::Found(vec![a_file("two.docx")])).unwrap();
        assert_eq!(picking.catch_up("", 1), Some(2));
        assert_eq!(names(&picking)[2], "a.md");

        // Or reads the first row for a while.
        picking.since -= Duration::from_secs(2);
        let first = names(&picking)[0].to_string();
        let newer = Found {
            changed: Some(SystemTime::now()),
            ..a_file("newer.docx")
        };
        tell.send(News::Found(vec![newer])).unwrap();
        assert_eq!(picking.catch_up("", 0), Some(1));
        assert_eq!(names(&picking)[..2], ["newer.docx", first.as_str()]);

        // The last row stays the last row.
        let last = picking.rows.len();
        tell.send(News::Found(vec![a_file("c.md")])).unwrap();
        assert_eq!(picking.catch_up("", last), Some(last + 1));

        assert!(picking.looking());
        drop(tell);
        picking.catch_up("", 0);
        assert!(!picking.looking());
    }

    #[test]
    fn a_day_reads_like_a_day() {
        let today = chrono::Local::now().date_naive();
        let ago = |days: u64| SystemTime::now() - Duration::from_secs(days * 86_400);
        assert_eq!(day(ago(0), today), "today");
        assert_eq!(day(ago(1), today), "yesterday");
        let long_ago = day(ago(800), today);
        assert!(long_ago.contains(", 20"), "{long_ago}");
        // A clock that's ahead of this one says a date, and nothing falls over.
        let ahead = day(SystemTime::now() + Duration::from_secs(9 * 86_400), today);
        assert!(!ahead.is_empty() && ahead != "today", "{ahead}");
    }

    #[test]
    fn a_copy_goes_by_the_day_in_its_name() {
        for (name, copy) in [
            ("The Long Night 2026-11-16.zip", true),
            ("The Long Night 2026-11-16 2.zip", true),
            ("holiday.zip", false),
            ("Chapter 2.zip", false),
            ("2026.zip", false),
        ] {
            assert_eq!(named_like_a_copy(Path::new(name)), copy, "{name}");
        }
    }

    /// On Linux the folders have names in the writer's own language.
    #[test]
    fn documents_goes_by_its_own_name() {
        let home = folder("dirs");
        fs::create_dir_all(home.join(".config")).unwrap();
        fs::create_dir_all(home.join("Dokumente")).unwrap();
        fs::write(
            home.join(".config/user-dirs.dirs"),
            "# a comment\nXDG_DOCUMENTS_DIR=\"$HOME/Dokumente\"\nXDG_DESKTOP_DIR=\"$HOME/\"\n",
        )
        .unwrap();
        let places = places(&home);
        assert_eq!(named(&places), "Dokumente");
        // What lies loose in the home folder is looked at, and no deeper.
        assert_eq!(places.last().unwrap().dir, home);
        assert_eq!(places.last().unwrap().deep, 0);
        fs::remove_dir_all(&home).unwrap();
    }

    #[test]
    fn places_read_like_a_sentence() {
        let words = |n: &[&str]| all_of(&n.iter().map(|s| s.to_string()).collect::<Vec<_>>());
        assert_eq!(words(&[]), "");
        assert_eq!(words(&["Documents"]), "Documents");
        assert_eq!(words(&["Documents", "Desktop"]), "Documents and Desktop");
        assert_eq!(
            words(&["Documents", "Desktop", "Dropbox"]),
            "Documents, Desktop and Dropbox"
        );
        let mac = Path::new("/Users/me/Library/Mobile Documents/com~apple~CloudDocs");
        assert_eq!(in_words(mac), "iCloud Drive");
        assert_eq!(in_words(Path::new("/Users/me/Documents")), "Documents");
    }

    /// A link back to a folder above it goes round once.
    #[cfg(unix)]
    #[test]
    fn a_link_that_leads_back_ends() {
        let home = folder("loop");
        let inside = home.join("Documents/Drafts");
        fs::create_dir_all(&inside).unwrap();
        fs::write(inside.join("One.docx"), "").unwrap();
        std::os::unix::fs::symlink(home.join("Documents"), inside.join("again")).unwrap();
        let mut picking = Picking::start(
            Wanted::Draft,
            (Vec::new(), Path::new("")),
            Some(&home),
            false,
        );
        picking.choose("");
        assert_eq!(names(&picking), ["One.docx"]);
        fs::remove_dir_all(&home).unwrap();
    }

    #[test]
    fn a_name_is_no_path() {
        assert_eq!(path_in("The Long Night"), None);
        assert_eq!(path_in(""), None);
        let here = std::env::temp_dir();
        assert_eq!(path_in(here.to_str().unwrap()), Some(here));
    }
}
