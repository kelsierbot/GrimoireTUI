//! Bringing in a draft written somewhere else — a Word file, Markdown or plain
//! text — as a new book, split into parts, chapters and scenes at its
//! headings and scene breaks. Nothing is dropped: every word of the draft
//! lands in a scene, and the scene files are ordinary Markdown.

mod word;

use crate::export::to_roman;
use crate::notes::count_words;
use crate::project::{PART_WORDS, Shape, ShapeChapter, ShapePart, ShapeScene};
use crate::prose::{heading as heading_line, inline, is_scene_break, plain, written};
use anyhow::{Context, Result, bail};
use std::path::Path;

/// The kinds of file a draft can be, by extension.
pub const KINDS: &[&str] = &["docx", "md", "markdown", "txt", "text"];

/// Whether `path` looks like a draft Grimoire can bring in.
pub fn is_draft(path: &Path) -> bool {
    path.is_file()
        && path
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| KINDS.contains(&e.to_lowercase().as_str()))
}

/// A draft, read and split up, ready to become a book.
#[derive(Debug, Clone, PartialEq)]
pub struct Draft {
    /// From the file itself (a Word title, Markdown frontmatter, a lone top
    /// heading), or the file's name.
    pub title: String,
    pub shape: Shape,
    /// What came before the first chapter in a draft that has chapters: a
    /// title page, a contents list, the author's address. Kept, in Notes,
    /// rather than made into a chapter nobody wrote.
    pub before: String,
}

impl Draft {
    pub fn chapters(&self) -> usize {
        self.shape.parts.iter().map(|p| p.chapters.len()).sum()
    }

    pub fn scenes(&self) -> usize {
        self.shape
            .parts
            .iter()
            .flat_map(|p| &p.chapters)
            .map(|c| c.scenes.len())
            .sum()
    }

    pub fn words(&self) -> usize {
        count_words(&self.before) + self.manuscript_words()
    }

    /// The words that went into the manuscript itself.
    pub fn manuscript_words(&self) -> usize {
        self.shape
            .parts
            .iter()
            .flat_map(|p| &p.chapters)
            .flat_map(|c| &c.scenes)
            .map(|s| count_words(&s.body))
            .sum()
    }
}

/// One paragraph-level piece of the draft.
#[derive(Debug, Clone, PartialEq)]
enum Block {
    /// A heading the file marks as one (`#`, a Word heading style), by level.
    Heading(u8, String),
    /// The book's own title (Word's Title style).
    Title(String),
    /// `***`, `* * *`, `#`, `~`, `§`, `⁂`: the end of a scene.
    Break,
    Para(String),
}

/// Read the draft at `path`.
pub fn read(path: &Path) -> Result<Draft> {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_lowercase();
    let (blocks, front_title) = match ext.as_str() {
        "docx" => (word::blocks(path)?, None),
        "md" | "markdown" | "txt" | "text" => {
            let raw = std::fs::read(path).with_context(|| format!("reading {}", path.display()))?;
            // Old Macs ended a line with `\r`. Two more signs for a line's
            // and a paragraph's end come from page-layout programs.
            let text = decode(&raw)
                .replace("\r\n", "\n")
                .replace(['\r', '\u{2028}'], "\n")
                .replace('\u{2029}', "\n\n");
            let (front, body) = split_frontmatter(&text);
            (text_blocks(body, ext.starts_with('m')), front)
        }
        _ => {
            bail!("Grimoire can bring in a Word file (.docx), Markdown (.md) or plain text (.txt)")
        }
    };
    // "wolf_winter.docx" is "Wolf Winter".
    let fallback = path
        .file_stem()
        .map(|s| {
            s.to_string_lossy()
                .replace(['_', '-'], " ")
                .trim()
                .to_string()
        })
        .filter(|s| !s.is_empty())
        .map(|s| {
            if s.chars().any(char::is_uppercase) {
                s
            } else {
                s.split(' ')
                    .map(|w| {
                        let mut c = w.chars();
                        c.next()
                            .map(|f| f.to_uppercase().collect::<String>() + c.as_str())
                            .unwrap_or_default()
                    })
                    .collect::<Vec<_>>()
                    .join(" ")
            }
        })
        .unwrap_or_else(|| "Untitled".into());
    let draft = build(blocks, front_title, fallback);
    if draft.words() == 0 {
        bail!("there are no words in {} to bring in", path.display());
    }
    Ok(draft)
}

/// Make the book at `root` from `draft`: its manuscript, every section any
/// book has, and (if there was any) what came before the first chapter as a
/// note in Notes. `root` must be new or empty.
pub fn make_book(root: &Path, draft: &Draft) -> Result<()> {
    let parent = root
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    std::fs::create_dir_all(parent)?;
    let existed = match std::fs::read_dir(root) {
        Ok(mut entries) => {
            if entries.next().is_some() {
                bail!("{} already contains files", root.display());
            }
            true
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => false,
        Err(e) => return Err(e.into()),
    };
    // An empty folder that is there stays the same folder. The terminal may
    // stand in it, or it may be a drive.
    let beside = if existed {
        root.join("book")
    } else {
        root.to_path_buf()
    };
    let staging = loop {
        let dir = crate::atomic::temp_path(&beside);
        match std::fs::create_dir(&dir) {
            Ok(()) => break dir,
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e.into()),
        }
    };
    let result = (|| {
        build_import(&staging, draft)?;
        if existed {
            move_in(&staging, root)
        } else {
            crate::atomic::publish_new(&staging, root).context("publishing the imported book")
        }
    })();
    if result.is_err() {
        let _ = std::fs::remove_dir_all(&staging);
    } else {
        crate::atomic::sync_parent(root);
    }
    result
}

/// Everything in `staging` goes into `root`, or nothing does. The manuscript
/// is the last to go: a folder that has one is a book.
fn move_in(staging: &Path, root: &Path) -> Result<()> {
    let mut names: Vec<_> = std::fs::read_dir(staging)?
        .map(|e| Ok(e?.file_name()))
        .collect::<std::io::Result<_>>()?;
    names.sort_by_key(|n| n == "manuscript");
    for (i, name) in names.iter().enumerate() {
        if let Err(e) = crate::atomic::publish_new(&staging.join(name), &root.join(name)) {
            for done in &names[..i] {
                let _ = crate::atomic::publish_new(&root.join(done), &staging.join(done));
            }
            return Err(e).context("publishing the imported book");
        }
    }
    let _ = std::fs::remove_dir(staging);
    Ok(())
}

fn build_import(root: &Path, draft: &Draft) -> Result<()> {
    crate::project::scaffold_with(root, Some(&draft.title), &draft.shape)?;
    if !draft.before.trim().is_empty() {
        let notes = crate::project::Area::Notes.path(root);
        let note = crate::project::create(&notes, "Before the first chapter", false)?;
        let mut text = std::fs::read_to_string(&note)?;
        text.push_str("From the start of the draft, before its first chapter.\n\n");
        text.push_str(draft.before.trim());
        text.push('\n');
        crate::atomic::write_text(&note, &text)?;
    }
    Ok(())
}

/// Windows-1252's characters for the bytes 0x80 to 0x9F. The five bytes it
/// leaves unassigned stand for themselves, as a browser reads them.
const CP1252_HIGH: [char; 32] = [
    '€', '\u{81}', '‚', 'ƒ', '„', '…', '†', '‡', 'ˆ', '‰', 'Š', '‹', 'Œ', '\u{8D}', 'Ž', '\u{8F}',
    '\u{90}', '‘', '’', '“', '”', '•', '–', '—', '˜', '™', 'š', '›', 'œ', '\u{9D}', 'ž', 'Ÿ',
];

/// A text file's bytes as text. A byte order mark says how it's written
/// (UTF-8 or UTF-16) and is dropped. A byte that isn't UTF-8 is read as
/// Windows-1252: what an older Windows editor saves, curly quotes and all. In
/// a file with the line ends of an old Mac it's what that Mac saved.
fn decode(raw: &[u8]) -> String {
    let utf16 = |bytes: &[u8], le: bool| {
        let units: Vec<u16> = bytes
            .chunks(2)
            .map(|c| {
                let pair = [c[0], c.get(1).copied().unwrap_or(0)];
                if le {
                    u16::from_le_bytes(pair)
                } else {
                    u16::from_be_bytes(pair)
                }
            })
            .collect();
        String::from_utf16_lossy(&units)
    };
    if let Some(rest) = raw.strip_prefix(&[0xFF, 0xFE]) {
        return utf16(rest, true);
    }
    if let Some(rest) = raw.strip_prefix(&[0xFE, 0xFF]) {
        return utf16(rest, false);
    }
    let raw = raw.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(raw);
    // UTF-16 that doesn't say so: every other byte of plain letters is 0.
    let zeros = |odd: usize| raw.iter().skip(odd).step_by(2).filter(|b| **b == 0).count();
    if raw.len() >= 4 && raw.len().is_multiple_of(2) {
        let most = raw.len() / 4;
        if zeros(1) > most {
            return utf16(raw, true);
        }
        if zeros(0) > most {
            return utf16(raw, false);
        }
    }
    // Everything that is UTF-8 is read as that, and each byte that isn't is
    // read on its own. A draft pasted together over the years has both, and
    // one old quote mustn't turn every new one into three signs.
    let mac = raw.contains(&b'\r') && !raw.contains(&b'\n');
    let mut text = String::with_capacity(raw.len());
    for chunk in raw.utf8_chunks() {
        text.push_str(chunk.valid());
        text.extend(chunk.invalid().iter().map(|&b| match b {
            0x80.. if mac => MAC_ROMAN_HIGH[usize::from(b - 0x80)],
            0x80..=0x9F => CP1252_HIGH[usize::from(b - 0x80)],
            _ => char::from(b),
        }));
    }
    text
}

/// The signs above plain ASCII in the files of a Mac before OS X.
const MAC_ROMAN_HIGH: [char; 128] = [
    'Ä', 'Å', 'Ç', 'É', 'Ñ', 'Ö', 'Ü', 'á', 'à', 'â', 'ä', 'ã', 'å', 'ç', 'é', 'è', 'ê', 'ë', 'í',
    'ì', 'î', 'ï', 'ñ', 'ó', 'ò', 'ô', 'ö', 'õ', 'ú', 'ù', 'û', 'ü', '†', '°', '¢', '£', '§', '•',
    '¶', 'ß', '®', '©', '™', '´', '¨', '≠', 'Æ', 'Ø', '∞', '±', '≤', '≥', '¥', 'µ', '∂', '∑', '∏',
    'π', '∫', 'ª', 'º', 'Ω', 'æ', 'ø', '¿', '¡', '¬', '√', 'ƒ', '≈', '∆', '«', '»', '…', '\u{a0}',
    'À', 'Ã', 'Õ', 'Œ', 'œ', '–', '—', '“', '”', '‘', '’', '÷', '◊', 'ÿ', 'Ÿ', '⁄', '€', '‹', '›',
    'ﬁ', 'ﬂ', '‡', '·', '‚', '„', '‰', 'Â', 'Ê', 'Á', 'Ë', 'È', 'Í', 'Î', 'Ï', 'Ì', 'Ó', 'Ô',
    '\u{f8ff}', 'Ò', 'Ú', 'Û', 'Ù', 'ı', 'ˆ', '˜', '¯', '˘', '˙', '˚', '¸', '˝', '˛', 'ˇ',
];

/// Markdown frontmatter's `title:`, and the text after the frontmatter.
/// Only a block of `key: value` lines (and the indented or `- ` lines of a
/// list under a key) is front matter; prose between two `---` lines is the
/// story, and stays.
fn split_frontmatter(text: &str) -> (Option<String>, &str) {
    let (front, body) = crate::front::split(text);
    (front.and_then(|f| crate::front::get(f, "title")), body)
}

/// Paragraphs of Markdown or plain text: blank lines between them, headings
/// marked with `#` (Markdown only; in plain text a `#` line is a break).
///
/// A line that reads as a chapter or part heading stands on its own even
/// with no blank line around it, for a file with one paragraph on each line.
/// In a file hard-wrapped at a fixed width, the wrapped lines of one
/// paragraph are joined back with spaces; otherwise each line stays its own
/// paragraph, as it is in a scene.
fn text_blocks(text: &str, markdown: bool) -> Vec<Block> {
    let wrapped = is_hard_wrapped(text);
    let mut out = Vec::new();
    let mut para: Vec<String> = Vec::new();
    // In Markdown, a heading's marks are how it looks and a backslash says
    // how to read the next sign. In plain text everything is what it is.
    let said = |t: &str| if markdown { plain(t) } else { t.to_string() };
    let typed = |t: &str| {
        if markdown {
            without_backslashes(t)
        } else {
            t.to_string()
        }
    };
    // The line right above, when it stood alone as a heading.
    let mut headed: Option<&str> = None;
    let mut alone: Option<&str> = None;
    // Whether the paragraph began right under a heading.
    let mut under_a_heading = false;
    let flush = |para: &mut Vec<String>, out: &mut Vec<Block>| {
        if !para.is_empty() {
            out.push(Block::Para(if wrapped {
                unwrapped(para)
            } else {
                para.join("\n")
            }));
            para.clear();
        }
    };
    for line in text.lines() {
        // A page break of an old file is no sign of the story's.
        let line = line.trim_matches(['\u{b}', '\u{c}']);
        let t = line.trim();
        let (heading, only) = (headed.take(), alone.take());
        if t.is_empty() {
            if std::mem::take(&mut under_a_heading) {
                name_the_heading(&mut out, &mut para);
            }
            flush(&mut para, &mut out);
            continue;
        }
        let above = heading.or(only);
        if let Some((title, level)) = above.and_then(|title| Some((title, underlined(title, t)?))) {
            para.clear();
            if heading.is_some() {
                out.pop();
            }
            out.push(Block::Heading(level, said(title)));
            continue;
        }
        if is_break(t) {
            flush(&mut para, &mut out);
            out.push(Block::Break);
            continue;
        }
        // Inside a paragraph that is broken at a fixed width, a line that
        // starts with "Chapter Nine" is only the next piece of it.
        if (!wrapped || para.is_empty()) && one_line(t).is_some_and(|t| is_heading_line(&t)) {
            flush(&mut para, &mut out);
            out.push(Block::Para(typed(t)));
            headed = Some(t);
            continue;
        }
        if let Some((level, text)) = heading_line(t).filter(|_| markdown) {
            flush(&mut para, &mut out);
            out.push(Block::Heading(level, said(text)));
            continue;
        }
        alone = para.is_empty().then_some(t);
        if para.is_empty() {
            under_a_heading = heading.is_some();
        }
        let mut words = typed(line.trim_end());
        if wrapped && markdown && breaks_here(line) {
            words.push('\n');
        }
        para.push(words);
    }
    if under_a_heading {
        name_the_heading(&mut out, &mut para);
    }
    flush(&mut para, &mut out);
    out
}

/// Whether Markdown starts a new line after `line`, in a file where the end
/// of a line says nothing: it ends in two spaces or in a backslash.
fn breaks_here(line: &str) -> bool {
    let backslashes = line.len() - line.trim_end_matches('\\').len();
    line.ends_with("  ") || backslashes % 2 == 1
}

/// The paragraph that these lines of a hard-wrapped file make. A quote has a
/// `>` before each of them: one stays, at the start, and a line with nothing
/// else is a gap in the quote. A line that ends in `\n` was broken on purpose.
fn unwrapped(lines: &[String]) -> String {
    let mut out = String::new();
    let (mut quoted, mut new_line) = (false, true);
    for line in lines {
        let t = line.trim();
        let words = &t[quote_signs(t)..];
        let sign = words.len() < t.len();
        new_line |= sign && (!quoted || words.is_empty());
        quoted |= sign;
        if !out.is_empty() {
            out.push(if new_line { '\n' } else { ' ' });
        }
        if new_line && quoted {
            out.push_str(if words.is_empty() { ">" } else { "> " });
        }
        out.push_str(words);
        new_line = words.is_empty() || line.ends_with('\n');
    }
    out
}

/// How much of the start of `line` only says that it's a quote.
fn quote_signs(line: &str) -> usize {
    let words = line.trim_start_matches(|c: char| c == '>' || c.is_whitespace());
    match line.trim_start().starts_with('>') {
        true => line.len() - words.len(),
        false => 0,
    }
}

/// A line of Markdown as Grimoire writes it. Web word processors put a
/// backslash before many a sign that needs none, `1\.` and `\-`, and one at
/// the end of a line that ends early.
fn without_backslashes(line: &str) -> String {
    if !line.contains('\\') {
        return line.to_string();
    }
    let at_end = line.len() - line.trim_end_matches('\\').len();
    let (signs, words) = line[..line.len() - at_end % 2].split_at(quote_signs(line));
    format!("{signs}{}", written(&inline(words)))
}

/// A line that ends a scene. The ornaments of a printed book do it too.
fn is_break(line: &str) -> bool {
    const ORNAMENTS: &str = "◆◇◈♦❖❦❧☙✦✧✶✻✼❋❉※★☆✽✾❀♣♠♥";
    let mut signs = line.chars().filter(|c| !c.is_whitespace()).peekable();
    is_scene_break(line) || (signs.peek().is_some() && signs.all(|c| ORNAMENTS.contains(c)))
}

/// What a paragraph of one short line says, without its italics and bold:
/// `**Chapter One**` is a chapter too.
fn one_line(t: &str) -> Option<String> {
    let t = t.trim();
    (t.len() <= 300 && !t.contains('\n')).then(|| plain(t).trim().to_string())
}

/// The level of the heading that `line` makes of `title`, the line right
/// above it: a row of `=` or of `-`, the other way to write a heading in
/// Markdown and the only one in plain text. Under the end of a paragraph,
/// `---` is a scene break.
fn underlined(title: &str, line: &str) -> Option<u8> {
    let sign = line.chars().next().filter(|c| matches!(c, '=' | '-'))?;
    let (long, wide) = (line.chars().count(), title.chars().count());
    if long < 3 || wide > 80 || line.chars().any(|c| c != sign) {
        return None;
    }
    let drawn_to_fit = long > 3 && long.abs_diff(wide) <= 2;
    let ends_a_sentence = title
        .trim_end_matches(['"', '”', '’', '\'', '*', '_', ')', '»'])
        .ends_with(['.', '!', '?', '…', ',', ';', ':', '-', '–', '—']);
    match sign {
        '=' => Some(1),
        _ => (drawn_to_fit || !ends_a_sentence).then_some(2),
    }
}

/// The words a chapter number is spelled in: "Twenty-Three" is two of them.
const NUMBER_WORDS: [&str; 29] = [
    "one",
    "two",
    "three",
    "four",
    "five",
    "six",
    "seven",
    "eight",
    "nine",
    "ten",
    "eleven",
    "twelve",
    "thirteen",
    "fourteen",
    "fifteen",
    "sixteen",
    "seventeen",
    "eighteen",
    "nineteen",
    "twenty",
    "thirty",
    "forty",
    "fifty",
    "sixty",
    "seventy",
    "eighty",
    "ninety",
    "hundred",
    "zero",
];

const PLACE_WORDS: [&str; 22] = [
    "first",
    "second",
    "third",
    "fourth",
    "fifth",
    "sixth",
    "seventh",
    "eighth",
    "ninth",
    "tenth",
    "eleventh",
    "twelfth",
    "thirteenth",
    "fourteenth",
    "fifteenth",
    "sixteenth",
    "seventeenth",
    "eighteenth",
    "nineteenth",
    "twentieth",
    "last",
    "final",
];

/// How a line starts, read as a heading: "Chapter Twenty-One: The Sea",
/// "Book the Third".
struct Head<'a> {
    /// What kind of heading it is, or nothing.
    kind: Option<Kind>,
    numbered: bool,
    /// What comes after that: ": The Sea".
    rest: &'a str,
}

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Part,
    Chapter,
    /// A prologue, an epilogue or an interlude: a chapter with no number.
    Other,
}

impl Head<'_> {
    fn of(line: &str) -> Head<'_> {
        let (word, mut rest) = first_word(line);
        let kind = match word.to_lowercase().as_str() {
            "part" | "book" | "act" | "volume" => Some(Kind::Part),
            "chapter" => Some(Kind::Chapter),
            "prologue" | "epilogue" | "interlude" => Some(Kind::Other),
            _ => None,
        };
        let is_number = |w: &str| {
            let w = w.to_lowercase();
            !w.is_empty()
                && (w.chars().all(|c| c.is_ascii_digit())
                    || roman(&w.to_uppercase()).is_some()
                    || PLACE_WORDS.contains(&w.as_str())
                    || w.split('-').all(|part| NUMBER_WORDS.contains(&part)))
        };
        let mut numbered = false;
        while kind.is_some_and(|kind| kind != Kind::Other) {
            let next = rest.trim_start_matches(|c: char| c == ',' || c.is_whitespace());
            let (mut word, mut after) = first_word(next);
            if word.eq_ignore_ascii_case("the") && !numbered {
                (word, after) = first_word(after.trim_start());
            }
            if !is_number(word) {
                break;
            }
            (numbered, rest) = (true, after);
        }
        Head {
            kind,
            numbered,
            rest: rest.trim(),
        }
    }
}

/// The word that `line` starts with, and all that comes after it. A hyphen or
/// an apostrophe can be in a word: "Twenty-One", "I'd".
fn first_word(line: &str) -> (&str, &str) {
    let line = line.trim_start();
    let in_a_word = |i: usize, c: char| {
        let goes_on = line[i + c.len_utf8()..].starts_with(char::is_alphanumeric);
        c.is_alphanumeric() || (i > 0 && goes_on && matches!(c, '-' | '\'' | '’'))
    };
    let end = line.char_indices().find(|&(i, c)| !in_a_word(i, c));
    line.split_at(end.map_or(line.len(), |(i, _)| i))
}

/// A line, met inside a run of lines with no blank line around it, that is
/// surely a heading: "Chapter 3", "CHAPTER TWO: The Door", "Prologue",
/// "Part One". Stricter than a paragraph standing alone, so a wrapped line
/// that starts "chapter of her life" or "Chapter House" stays prose.
fn is_heading_line(t: &str) -> bool {
    if t.chars().count() > 70 || !t.starts_with(|c: char| c.is_uppercase()) {
        return false;
    }
    if is_typed_part(t) {
        return true;
    }
    if is_sentence(t) {
        return false;
    }
    let head = Head::of(t);
    match head.kind {
        Some(Kind::Chapter) => head.numbered,
        Some(Kind::Other) => head.rest.is_empty() || head.rest.starts_with([':', '.']),
        _ => false,
    }
}

/// Whether the file is hard-wrapped: paragraphs split by blank lines, and
/// inside a paragraph, lines broken at a fixed width rather than where the
/// writer pressed Enter. Every line is short, and the lines that wrap run
/// close to the width; verse and lists, with their short lines, don't.
fn is_hard_wrapped(text: &str) -> bool {
    let lines: Vec<&str> = text.lines().map(str::trim_end).collect();
    if lines.iter().any(|l| l.chars().count() > 100) {
        return false;
    }
    let mut wrapped_lengths = Vec::new();
    for group in lines.split(|l| l.trim().is_empty()) {
        if group.len() < 2 {
            continue;
        }
        for l in &group[..group.len() - 1] {
            wrapped_lengths.push(l.chars().count());
        }
    }
    let groups = lines
        .split(|l| l.trim().is_empty())
        .filter(|g| !g.is_empty())
        .count();
    !wrapped_lengths.is_empty()
        && groups >= 2
        && wrapped_lengths.iter().sum::<usize>() / wrapped_lengths.len() >= 50
}

/// "Part Two", "BOOK THE FIRST", "Act 3", "Part IV: The Sea": a heading for a
/// part. "Book of Days" is a chapter.
fn is_part(text: &str) -> bool {
    let head = Head::of(text);
    head.kind == Some(Kind::Part) && head.numbered
}

/// A paragraph standing alone that reads as a chapter heading in a file with
/// no headings marked: "Chapter 3", "CHAPTER THREE: The Door", "Prologue".
fn is_plain_chapter(text: &str) -> bool {
    let t = text.trim();
    !t.contains('\n')
        && t.chars().count() <= 70
        && matches!(Head::of(t).kind, Some(Kind::Chapter | Kind::Other))
}

/// The same two for a line that nothing marks as a heading.
fn is_typed_part(t: &str) -> bool {
    t.chars().count() <= 40 && is_part(t) && !is_sentence(t)
}

fn is_typed_chapter(t: &str) -> bool {
    is_plain_chapter(t) && !is_sentence(t)
}

/// Whether a line that starts like a heading goes on as a sentence: "Part I
/// liked best." or "Chapter nine was a disaster, and she knew it." A chapter's
/// name has a sign before it, a capital, or no full stop after it, and in old
/// books it starts with "in which".
fn is_sentence(line: &str) -> bool {
    let ends = line
        .trim_end_matches(['"', '\'', '”', '’', '»', ')', ']'])
        .ends_with(['.', '!', '?', '…', ',', ';', '—']);
    let rest = Head::of(line).rest;
    let mut words = rest.trim_start_matches([',', ' ']).split_whitespace();
    ends && words.next().is_some_and(|w| {
        w.starts_with(|c: char| c.is_lowercase()) && (w, words.next()) != ("in", Some("which"))
    })
}

/// What a paragraph says when it's a heading: its one line, or a chapter's
/// number with the name that stands right under it, "Chapter One: The Door".
fn heading_text(t: &str) -> Option<String> {
    one_line(t).or_else(|| {
        let (number, name) = t.trim().split_once('\n')?;
        named(&one_line(number)?, &one_line(name)?)
    })
}

/// The heading `number` with `name`, if one is a number that has no name yet
/// and the other reads as the name of a chapter.
fn named(number: &str, name: &str) -> Option<String> {
    let bare = |c: char| !c.is_alphanumeric();
    let is_name = name.starts_with(|c: char| c.is_uppercase() || c.is_ascii_digit())
        && !name.ends_with(['.', '!', '?', '…', ',', ';', ':', '-', '–', '—']);
    let whole = format!("{}: {}", tidy(number.trim_end_matches(bare)), tidy(name));
    (is_name
        && Head::of(number).rest.chars().all(bare)
        && (is_typed_chapter(&whole) || is_typed_part(&whole)))
    .then_some(whole)
}

/// A line alone right under a heading goes with it when it can be its name.
fn name_the_heading(out: &mut [Block], line: &mut Vec<String>) {
    if let ([name], Some(Block::Para(heading))) = (line.as_slice(), out.last_mut())
        && heading_text(&format!("{heading}\n{name}")).is_some()
    {
        heading.push('\n');
        heading.push_str(name.trim_end());
        line.clear();
    }
}

/// "PART ONE" as "Part One": a heading in capitals is a style, not a name.
/// "PART II" is "Part II".
fn tidy(heading: &str) -> String {
    let t = heading.trim();
    if t.chars().any(|c| c.is_lowercase()) || !t.chars().any(|c| c.is_uppercase()) {
        return t.to_string();
    }
    let mut before = None;
    t.split(' ')
        .map(|w| {
            let number = w.trim_end_matches([':', '.', ')', ',', '-', '–', '—']);
            let counts = match before.replace(w) {
                None => number != w || w == t,
                Some(what) => ["CHAPTER", "PART", "BOOK", "ACT", "VOLUME", "SCENE"].contains(&what),
            };
            if counts && roman(number).is_some() {
                w.to_string()
            } else {
                capitalised(w)
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// "TWENTY-THREE" as "Twenty-Three", "O'BRIEN" as "O'Brien", "DON'T" as
/// "Don't".
fn capitalised(word: &str) -> String {
    let mut out = String::new();
    let mut starts = true;
    for (i, c) in word.char_indices() {
        if starts {
            out.push(c);
        } else {
            out.extend(c.to_lowercase());
        }
        starts = match c {
            '\'' | '’' => matches!(&word[..i], "" | "O" | "D" | "L"),
            _ => !c.is_alphanumeric(),
        };
    }
    out
}

/// The number that `word` is in Roman numerals: "IV".
fn roman(word: &str) -> Option<usize> {
    (1..400).find(|n| to_roman(*n) == word)
}

/// The number that a line is, when it's nothing else: "3", "IV.", "Twelve".
fn lone_number(line: &str) -> Option<usize> {
    let bare = line.trim_end_matches('.');
    if bare.len() <= 3 && bare.chars().all(|c| c.is_ascii_digit()) {
        return bare.parse().ok();
    }
    let spelled = |n: &usize| {
        let word = crate::manuscript::numbered("", *n);
        word.trim().eq_ignore_ascii_case(&line.replace(' ', "-"))
    };
    roman(bare).or_else(|| (1..100).find(spelled))
}

/// The chapters of a draft that only counts them: 1, 2, 3, each on a line of
/// its own. A lone number somewhere in a story is the story's.
fn counted(blocks: &[Block]) -> Vec<(usize, String)> {
    let mut found: Vec<(usize, String)> = Vec::new();
    // The last number, and the words since then.
    let (mut last, mut words) = (0, 0);
    for (i, b) in blocks.iter().enumerate() {
        let Block::Para(t) = b else { continue };
        let said = one_line(t).unwrap_or_default();
        if is_typed_part(&said) {
            last = 0;
        } else if lone_number(&said) == Some(last + 1) && (found.is_empty() || words > 0) {
            if found.is_empty() && words > 300 {
                return Vec::new();
            }
            (last, words) = (last + 1, 0);
            found.push((i, format!("Chapter {}", said.trim_end_matches('.'))));
        } else {
            words += count_words(t);
        }
    }
    if found.len() < 2 || words == 0 {
        found.clear();
    }
    found
}

/// Word has a style for the book's name, and some writers give it to every
/// chapter. With no real headings, those are the chapters: from the first one
/// that reads as a chapter, or that has more under it than a title page has.
fn titles_as_chapters(blocks: &mut [Block]) {
    const TITLE_PAGE: usize = 60;
    let reads = |t: &str| is_part(t) || is_plain_chapter(t);
    // Each title, and the words under it.
    let mut titles: Vec<(usize, usize)> = Vec::new();
    for (i, b) in blocks.iter().enumerate() {
        match b {
            Block::Heading(..) => return,
            Block::Title(_) => titles.push((i, 0)),
            Block::Break => {}
            Block::Para(t) if heading_text(t).is_some_and(|t| is_typed_chapter(&t)) => return,
            Block::Para(t) => {
                if let Some(last) = titles.last_mut() {
                    last.1 += count_words(t);
                }
            }
        }
    }
    if titles.len() < 2 {
        return;
    }
    let first = titles.iter().position(|&(i, words)| {
        words > TITLE_PAGE || matches!(&blocks[i], Block::Title(t) if reads(t))
    });
    for &(i, _) in titles.iter().skip(first.unwrap_or(titles.len())) {
        if let Block::Title(t) = &blocks[i] {
            blocks[i] = Block::Heading(1, t.clone());
        }
    }
}

/// Each line of a typed table of contents reads as a chapter with nothing in
/// it. Where the headings at the front of a draft come again below, in their
/// order and with the story under them, the first ones are only words.
fn contents_as_words(blocks: &mut [Block]) {
    /// The words that can stand under one line of it: its name, or a page.
    const UNDER: usize = 12;
    struct Entry {
        at: usize,
        says: Vec<String>,
        words: usize,
    }
    let mut heads: Vec<Entry> = Vec::new();
    for (at, b) in blocks.iter().enumerate() {
        match b {
            Block::Heading(_, t) => heads.push(Entry {
                at,
                says: (t.split(|c: char| !c.is_alphanumeric()))
                    .filter(|w| !w.is_empty())
                    .map(str::to_lowercase)
                    .collect(),
                words: 0,
            }),
            Block::Para(t) | Block::Title(t) => {
                if let Some(head) = heads.last_mut() {
                    head.words += count_words(t);
                }
            }
            Block::Break => {}
        }
    }
    // One of them has the page or the name that the other leaves out.
    let same = |a: &Entry, b: &Entry| a.says.iter().zip(&b.says).all(|(a, b)| a == b);
    let words = |heads: &[Entry]| heads.iter().map(|h| h.words).sum::<usize>();
    // One time for all of it, or for the chapters of each part.
    for _ in 0..50 {
        let list = (0..heads.len().min(4)).find_map(|from| {
            let again = (from + 2..heads.len()).find(|&i| same(&heads[from], &heads[i]))?;
            let mut below = heads[again..].iter();
            let list = &heads[from..again];
            (list
                .iter()
                .all(|a| a.words <= UNDER && below.any(|b| same(a, b)))
                && words(&heads[again..]) > (10 * words(list)).max(50 * list.len()))
            .then_some(from..again)
        });
        let Some(list) = list else { return };
        for entry in heads.drain(list) {
            if let Block::Heading(_, t) = &blocks[entry.at] {
                blocks[entry.at] = Block::Para(t.clone());
            }
        }
    }
}

/// Turn the draft's blocks into parts, chapters and scenes.
fn build(mut blocks: Vec<Block>, front_title: Option<String>, fallback: String) -> Draft {
    // A scene break that has a style of its own.
    for b in &mut blocks {
        if matches!(b, Block::Heading(_, t) | Block::Title(t) if is_break(t)) {
            *b = Block::Break;
        }
    }
    titles_as_chapters(&mut blocks);
    // With no headings marked, lines that read as headings count as them. So
    // do the sure ones ("Chapter Two") where only the book's name is marked,
    // or a few other lines, and no chapter is.
    let marked: Vec<(u8, bool)> = blocks
        .iter()
        .filter_map(|b| match b {
            Block::Heading(l, t) => Some((*l, is_part(t) || is_plain_chapter(t))),
            _ => None,
        })
        .collect();
    let said = |b: &Block| match b {
        Block::Para(t) => heading_text(t),
        _ => None,
    };
    let typed = (blocks.iter().filter_map(said))
        .filter(|t| is_heading_line(t))
        .count();
    let top = marked.iter().map(|m| m.0).min().unwrap_or(1);
    let only_sure = !marked.is_empty();
    if !only_sure || (marked.iter().all(|m| !m.1) && (marked.len() == 1 || typed > marked.len())) {
        let numbers = if only_sure || blocks.iter().filter_map(said).any(|t| is_typed_chapter(&t)) {
            Vec::new()
        } else {
            counted(&blocks)
        };
        for b in &mut blocks {
            if let Some(t) = said(b)
                && (is_typed_chapter(&t) || is_typed_part(&t))
                && (!only_sure || is_heading_line(&t))
            {
                *b = Block::Heading(if is_part(&t) { top } else { top + 1 }, t);
            }
        }
        for (i, title) in numbers {
            blocks[i] = Block::Heading(top + 1, title);
        }
    }
    contents_as_words(&mut blocks);
    let mut title = front_title;
    if title.is_none() {
        title = blocks.iter().find_map(|b| match b {
            Block::Title(t) => Some(t.clone()),
            _ => None,
        });
    }
    // One top-level heading above deeper ones is the book's title, unless
    // it reads as a chapter ("Prologue").
    let levels: Vec<u8> = blocks
        .iter()
        .filter_map(|b| match b {
            Block::Heading(l, t) if !is_part(t) => Some(*l),
            _ => None,
        })
        .collect();
    if let Some(&top) = levels.iter().min() {
        let at_top = levels.iter().filter(|&&l| l == top).count();
        let first_heading = blocks.iter().position(|b| matches!(b, Block::Heading(..)));
        if at_top == 1
            && levels.iter().any(|&l| l > top)
            && let Some(i) = first_heading
            && let Block::Heading(l, t) = &blocks[i]
            && *l == top
            && !is_part(t)
            && !is_plain_chapter(t)
        {
            // Where the file has another title of its own, this one's words
            // are kept with what comes before the first chapter.
            let t = t.clone();
            title.get_or_insert_with(|| t.clone());
            blocks[i] = Block::Title(t);
        }
    }
    let is_the_title = |t: &str, title: &Option<String>| {
        let plain = |t: &str| t.trim().to_lowercase();
        title.as_ref().is_some_and(|title| plain(title) == plain(t))
    };
    // The chapters are the level most "Chapter …" headings sit at; with
    // none named that way, the highest level that isn't a part.
    let named: Vec<u8> = blocks
        .iter()
        .filter_map(|b| match b {
            Block::Heading(l, t)
                if is_plain_chapter(t) && t.to_lowercase().starts_with("chapter") =>
            {
                Some(*l)
            }
            _ => None,
        })
        .collect();
    let chapter_level = if named.is_empty() {
        blocks
            .iter()
            .filter_map(|b| match b {
                Block::Heading(l, t) if !is_part(t) => Some(*l),
                _ => None,
            })
            .min()
    } else {
        (1..=9u8).max_by_key(|l| named.iter().filter(|&&n| n == *l).count())
    };
    // "Prologue" above the chapters' level is a chapter too.
    let heads_chapter = |l: u8, t: &str| {
        Some(l) == chapter_level || (is_plain_chapter(t) && chapter_level.is_some_and(|c| l <= c))
    };
    for b in &mut blocks {
        if let Block::Heading(_, t) = b {
            *t = tidy(t);
        }
    }
    // A draft with chapters: anything before the first one isn't a chapter.
    let structured = blocks.iter().any(|b| matches!(b, Block::Heading(..)));
    let mut started = !structured;
    let mut before: Vec<String> = Vec::new();

    let mut parts: Vec<ShapePart> = Vec::new();
    let mut part: Option<ShapePart> = None;
    let mut chapters: Vec<ShapeChapter> = Vec::new();
    let mut chapter: Option<ShapeChapter> = None;
    let mut scene_title: Option<String> = None;
    let mut body: Vec<String> = Vec::new();

    fn close_scene(
        chapter: &mut Option<ShapeChapter>,
        title: &mut Option<String>,
        body: &mut Vec<String>,
    ) {
        let text = body.join("\n\n");
        body.clear();
        let titled = title.take();
        if text.trim().is_empty() && titled.is_none() {
            return;
        }
        let ch = chapter.get_or_insert_with(|| ShapeChapter {
            title: "Opening".into(),
            scenes: Vec::new(),
        });
        let n = ch.scenes.len() + 1;
        ch.scenes.push(ShapeScene {
            title: titled.unwrap_or_else(|| crate::manuscript::numbered("Scene", n)),
            status: "draft",
            target: None,
            body: text,
        });
    }
    fn close_chapter(chapters: &mut Vec<ShapeChapter>, chapter: &mut Option<ShapeChapter>) {
        if let Some(c) = chapter.take() {
            chapters.push(c);
        }
    }

    // A heading above the chapters with a chapter right under it is a part,
    // whatever its name: "Summer".
    let named_part = |i: usize| {
        let above = |b: &Block| matches!(b, Block::Heading(l, t) if chapter_level.is_some_and(|c| *l < c) && !is_plain_chapter(t));
        above(&blocks[i])
            && matches!(blocks[i + 1..].iter().find(|b| **b != Block::Break),
                Some(b @ Block::Heading(l, t)) if heads_chapter(*l, t) && !is_part(t) && !above(b))
    };
    let parts_at: Vec<bool> = (0..blocks.len())
        .map(|i| matches!(&blocks[i], Block::Heading(_, t) if is_part(t)) || named_part(i))
        .collect();
    for (b, heads_a_part) in blocks.into_iter().zip(parts_at) {
        let heads_a_chapter = match &b {
            Block::Heading(l, t) => heads_a_part || heads_chapter(*l, t),
            _ => false,
        };
        if !started && !heads_a_chapter {
            match b {
                Block::Title(t) if is_the_title(&t, &title) => {}
                Block::Title(t) | Block::Heading(_, t) | Block::Para(t) => before.push(t),
                Block::Break => {}
            }
            continue;
        }
        started = true;
        match b {
            // The title is the book's name; a second one is just words.
            Block::Title(t) if is_the_title(&t, &title) => {}
            Block::Title(t) => body.push(t),
            Block::Heading(_, t) if heads_a_part => {
                close_scene(&mut chapter, &mut scene_title, &mut body);
                close_chapter(&mut chapters, &mut chapter);
                let earlier = std::mem::take(&mut chapters);
                match part.take() {
                    Some(mut p) => {
                        p.chapters = earlier;
                        parts.push(p);
                    }
                    // Chapters before the first part (a prologue) stand on
                    // their own, ahead of it.
                    None if !earlier.is_empty() => parts.push(ShapePart {
                        title: None,
                        chapters: earlier,
                    }),
                    None => {}
                }
                part = Some(ShapePart {
                    title: Some(t),
                    chapters: Vec::new(),
                });
            }
            // One more heading above the chapters, with words of its own
            // ("Thanks"), is a chapter too.
            Block::Heading(l, t)
                if heads_chapter(l, &t) || chapter_level.is_some_and(|c| l < c) =>
            {
                close_scene(&mut chapter, &mut scene_title, &mut body);
                close_chapter(&mut chapters, &mut chapter);
                // "1" alone isn't a name anyone could find in the outline.
                let title = if t.chars().all(|c| c.is_ascii_digit() || c == '.') && !t.is_empty() {
                    format!("Chapter {}", t.trim_end_matches('.'))
                } else {
                    t
                };
                chapter = Some(ShapeChapter {
                    title,
                    scenes: Vec::new(),
                });
            }
            Block::Heading(_, t) => {
                close_scene(&mut chapter, &mut scene_title, &mut body);
                scene_title = Some(t);
            }
            Block::Break => close_scene(&mut chapter, &mut scene_title, &mut body),
            Block::Para(t) => body.push(t),
        }
    }
    // "END" or "THE END" closing a manuscript is a marker, and the export
    // adds its own; kept, it would print twice.
    if body.last().is_some_and(|t| {
        matches!(
            t.trim().to_lowercase().trim_matches(['.', '*']),
            "end" | "the end"
        )
    }) {
        body.pop();
    }
    close_scene(&mut chapter, &mut scene_title, &mut body);
    close_chapter(&mut chapters, &mut chapter);
    match part.take() {
        Some(mut p) => {
            p.chapters = chapters;
            parts.push(p);
        }
        None => parts.push(ShapePart {
            title: None,
            chapters,
        }),
    }
    // A draft with no chapter headings at all is one chapter.
    for p in &mut parts {
        for c in &mut p.chapters {
            if c.title == "Opening" && chapter_level.is_none() {
                c.title = "Chapter One".into();
            }
        }
    }
    parts.retain(|p| p.title.is_some() || !p.chapters.is_empty());
    Draft {
        title: title.unwrap_or(fallback),
        shape: Shape {
            // A draft already past 80,000 aims for the next ten thousand.
            target_words: {
                let words: usize = parts
                    .iter()
                    .flat_map(|p| &p.chapters)
                    .flat_map(|c| &c.scenes)
                    .map(|s| count_words(&s.body))
                    .sum();
                80_000.max((words / 10_000 + 1) * 10_000)
            },
            daily_target: 1_000,
            part_label: part_word(&parts).into(),
            parts,
        },
        before: before.join("\n\n"),
    }
}

/// What the draft itself calls its parts, or what a new book would.
fn part_word(parts: &[ShapePart]) -> &'static str {
    let titles = parts.iter().filter_map(|p| p.title.as_deref());
    titles
        .filter_map(|t| t.split_whitespace().next())
        .find_map(|first| {
            let says = |w: &&str| w.eq_ignore_ascii_case(first);
            PART_WORDS.into_iter().chain(["Volume"]).find(says)
        })
        .unwrap_or(PART_WORDS[0])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words(s: &str) -> usize {
        s.split_whitespace().count()
    }

    /// Each part's title, and its chapters' titles with their scenes'.
    type Outline = Vec<(Option<String>, Vec<(String, Vec<String>)>)>;

    fn shape_of(d: &Draft) -> Outline {
        d.shape
            .parts
            .iter()
            .map(|p| {
                (
                    p.title.clone(),
                    p.chapters
                        .iter()
                        .map(|c| {
                            (
                                c.title.clone(),
                                c.scenes.iter().map(|s| s.title.clone()).collect(),
                            )
                        })
                        .collect(),
                )
            })
            .collect()
    }

    #[test]
    fn markdown_splits_at_chapters_and_scene_breaks_and_keeps_every_word() {
        let md = "---\ntitle: The Salt Archive\n---\n\nA note before it all.\n\n## Chapter One\n\nThe rain had stopped.\n\n\\#\n\nOren had promised.\n\n## CHAPTER TWO\n\nShe crossed the lot.\n";
        let (front, body) = split_frontmatter(md);
        let d = build(text_blocks(body, true), front, "x".into());
        assert_eq!(d.title, "The Salt Archive");
        assert_eq!(d.before, "A note before it all.");
        assert_eq!(
            shape_of(&d),
            vec![(
                None,
                vec![
                    (
                        "Chapter One".into(),
                        vec!["Scene One".into(), "Scene Two".into()]
                    ),
                    ("Chapter Two".into(), vec!["Scene One".into()]),
                ]
            )]
        );
        let body_words = words(
            "A note before it all. The rain had stopped. Oren had promised. She crossed the lot.",
        );
        assert_eq!(d.words(), body_words);
    }

    #[test]
    fn a_draft_keeps_its_own_word_for_its_big_pieces() {
        for (heading, word) in [
            ("# Part One\n\n## Chapter 1\n\n", "Part"),
            ("# Act 1\n\n## Chapter 1\n\n", "Act"),
            ("# BOOK ONE\n\n## Chapter 1\n\n", "Book"),
            ("# VOLUME I\n\n## Chapter 1\n\n", "Volume"),
            ("# Chapter 1\n\n", "Act"),
        ] {
            let md = format!("{heading}Boats.\n");
            let d = build(text_blocks(&md, true), None, "x".into());
            assert_eq!(d.shape.part_label, word, "{heading}");
        }
    }

    #[test]
    fn a_lone_top_heading_is_the_title_and_parts_hold_chapters() {
        let md = "# Wolf Winter\n\n## Prologue\n\nCold.\n\n# Part One\n\n## 1\n\nSnow.\n\n## 2\n\nMore snow.\n\n# Part Two\n\n## 3\n\n### The Thaw\n\nWater.\n";
        let d = build(text_blocks(md, true), None, "x".into());
        assert_eq!(d.title, "Wolf Winter");
        assert_eq!(
            shape_of(&d),
            vec![
                (None, vec![("Prologue".into(), vec!["Scene One".into()])]),
                (
                    Some("Part One".into()),
                    vec![
                        ("Chapter 1".into(), vec!["Scene One".into()]),
                        ("Chapter 2".into(), vec!["Scene One".into()]),
                    ]
                ),
                (
                    Some("Part Two".into()),
                    vec![("Chapter 3".into(), vec!["The Thaw".into()])]
                ),
            ]
        );
    }

    #[test]
    fn a_prologue_above_the_chapters_level_is_a_chapter_not_the_title() {
        let md = "# Prologue\n\nBefore the war.\n\n# Part One\n\n## Chapter 1\n\nBoats.\n\n## Chapter 2\n\n### The Pier\n\nGone.\n";
        let d = build(text_blocks(md, true), None, "Harbour".into());
        assert_eq!(d.title, "Harbour");
        assert_eq!(
            shape_of(&d),
            vec![
                (None, vec![("Prologue".into(), vec!["Scene One".into()])]),
                (
                    Some("Part One".into()),
                    vec![
                        ("Chapter 1".into(), vec!["Scene One".into()]),
                        ("Chapter 2".into(), vec!["The Pier".into()]),
                    ]
                ),
            ]
        );
    }

    #[test]
    fn plain_text_finds_chapter_lines_and_a_file_with_none_is_one_chapter() {
        let txt = "CHAPTER ONE\n\nIt began\nwith a letter.\n\n#\n\nThen another.\n\nChapter 2: The Reply\n\nNo one wrote back.\n\nTHE END\n";
        let d = build(text_blocks(txt, false), None, "Letters".into());
        assert_eq!(d.title, "Letters");
        assert_eq!(d.words(), 11, "THE END is left for the export to add");
        assert_eq!(
            shape_of(&d),
            vec![(
                None,
                vec![
                    (
                        "Chapter One".into(),
                        vec!["Scene One".into(), "Scene Two".into()]
                    ),
                    ("Chapter 2: The Reply".into(), vec!["Scene One".into()]),
                ]
            )]
        );
        let none = build(
            text_blocks("Just a story.\n\n***\n\nThe last line.", false),
            None,
            "Tiny".into(),
        );
        assert_eq!(
            shape_of(&none),
            vec![(
                None,
                vec![(
                    "Chapter One".into(),
                    vec!["Scene One".into(), "Scene Two".into()]
                )]
            )]
        );
    }

    #[test]
    fn review_word_notes_survive_import() {
        use std::io::{Cursor, Write};
        let mut z = zip::ZipWriter::new(Cursor::new(Vec::new()));
        for (name, body) in [
            (
                "document",
                "<w:body><w:p><w:r><w:t>Main prose</w:t><w:footnoteReference w:id='2'/><w:endnoteReference w:id='3'/></w:r></w:p></w:body>",
            ),
            (
                "footnotes",
                "<w:footnote w:id='2'><w:p><w:r><w:t>footnote words</w:t></w:r></w:p></w:footnote>",
            ),
            (
                "endnotes",
                "<w:endnote w:id='3'><w:p><w:r><w:t>endnote words</w:t></w:r></w:p></w:endnote>",
            ),
        ] {
            z.start_file(
                format!("word/{name}.xml"),
                zip::write::SimpleFileOptions::default(),
            )
            .unwrap();
            write!(z, "<w:{name} xmlns:w='{W}'>{body}</w:{name}>").unwrap();
        }
        let draft = read_bytes(
            "review-notes",
            "draft.docx",
            &z.finish().unwrap().into_inner(),
        );
        let text = all_text(&draft);
        assert!(text.contains("footnote words") && text.contains("endnote words"));
    }

    /// The outline of the finished book, as the desk shows it.
    fn outline_of(draft: &Draft, tag: &str) -> Vec<String> {
        let root = std::env::temp_dir().join(format!("grimoire-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        make_book(&root, draft).unwrap();
        let book = crate::project::Project::load(&root).unwrap();
        let titles = book
            .nodes
            .iter()
            .filter(|n| n.in_manuscript && n.kind == crate::project::Kind::Container)
            .map(|n| n.title.clone())
            .collect();
        std::fs::remove_dir_all(&root).unwrap();
        titles
    }

    #[test]
    fn a_heading_keeps_its_colon_and_its_question_mark_in_the_book() {
        use std::io::{Cursor, Write};
        let headings = ["Chapter 1: The Wall", "Chapter 2: Who Is There?"];
        let mut z = zip::ZipWriter::new(Cursor::new(Vec::new()));
        let body: String = headings
            .iter()
            .map(|h| {
                format!(
                    "<w:p><w:pPr><w:pStyle w:val='Heading1'/></w:pPr><w:r><w:t>{h}</w:t></w:r></w:p>\
                     <w:p><w:r><w:t>Words.</w:t></w:r></w:p>"
                )
            })
            .collect();
        z.start_file(
            "word/document.xml",
            zip::write::SimpleFileOptions::default(),
        )
        .unwrap();
        write!(
            z,
            "<w:document xmlns:w='{W}'><w:body>{body}</w:body></w:document>"
        )
        .unwrap();
        let word = read_bytes(
            "heading-marks",
            "draft.docx",
            &z.finish().unwrap().into_inner(),
        );
        assert_eq!(outline_of(&word, "heading-marks-word"), headings);
        let markdown: String = headings
            .iter()
            .map(|h| format!("# {h}\n\nWords.\n\n"))
            .collect();
        let markdown = read_bytes("heading-marks", "draft.md", markdown.as_bytes());
        assert_eq!(outline_of(&markdown, "heading-marks-md"), headings);
    }

    #[test]
    fn review_failed_import_leaves_no_book_on_the_shelf() {
        let root =
            std::env::temp_dir().join(format!("grimoire-import-blocked-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(root.join("manuscript"), "another file").unwrap();
        let draft = read_bytes("review-partial", "draft.txt", b"My scene.");
        assert!(make_book(&root, &draft).is_err());
        assert!(!root.join("novel.toml").exists());
        assert_eq!(
            std::fs::read_to_string(root.join("manuscript")).unwrap(),
            "another file"
        );
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn word_keeps_italics_and_reads_heading_styles_by_name() {
        let body = r#"
            <w:p><w:pPr><w:pStyle w:val="Titel"/></w:pPr><w:r><w:t>The Long Night</w:t></w:r></w:p>
            <w:p><w:pPr><w:pStyle w:val="berschrift1"/></w:pPr><w:r><w:t>The Lamp</w:t></w:r></w:p>
            <w:p><w:r><w:t xml:space="preserve">It was </w:t></w:r><w:r><w:rPr><w:i/></w:rPr><w:t xml:space="preserve">very </w:t></w:r><w:r><w:t>late.</w:t></w:r></w:p>
            <w:p><w:r><w:t>* * *</w:t></w:r></w:p>
            <w:p><w:r><w:rPr><w:b/></w:rPr><w:t>Morning.</w:t></w:r><w:del><w:r><w:t>gone</w:t></w:r></w:del></w:p>"#;
        let styles = r#"
            <w:style w:type="paragraph" w:styleId="Titel"><w:name w:val="Title"/></w:style>
            <w:style w:type="paragraph" w:styleId="berschrift1"><w:name w:val="heading 1"/></w:style>"#;
        let d = word_with("by-name", body, &[("word/styles.xml", styles)]);
        assert_eq!(d.title, "The Long Night");
        assert_eq!(
            chapters_of(&d),
            [("The Lamp", vec!["It was *very* late.", "**Morning.**"])]
        );
        // With no styles in the file, the names that Word gives them do.
        let d = word(
            "by-id",
            &body
                .replace("Titel", "Title")
                .replace("berschrift1", "Heading2"),
        );
        assert_eq!(d.title, "The Long Night");
        assert_eq!(chapters_of(&d)[0].0, "The Lamp");
    }

    /// Write `bytes` as `name` in a fresh folder for `tag`, and read it in.
    fn read_bytes(tag: &str, name: &str, bytes: &[u8]) -> Draft {
        let d = std::env::temp_dir().join(format!("grimoire-import-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        let path = d.join(name);
        std::fs::write(&path, bytes).unwrap();
        let draft = read(&path).unwrap();
        std::fs::remove_dir_all(&d).unwrap();
        draft
    }

    fn all_text(d: &Draft) -> String {
        d.shape
            .parts
            .iter()
            .flat_map(|p| &p.chapters)
            .flat_map(|c| &c.scenes)
            .map(|s| s.body.as_str())
            .collect::<Vec<_>>()
            .join("\n\n")
    }

    #[test]
    fn text_in_other_encodings_comes_in_as_written() {
        // Windows-1252: curly quotes, an em dash and an accent.
        let d = read_bytes(
            "cp1252",
            "lantern.txt",
            b"Chapter One\r\n\r\n\x93Hello,\x94 she said \x97 caf\xe9 n\x92 all.\r\n",
        );
        assert_eq!(
            all_text(&d),
            "\u{201c}Hello,\u{201d} she said \u{2014} caf\u{e9} n\u{2019} all."
        );

        // A UTF-8 byte order mark doesn't hide the front matter.
        let d = read_bytes(
            "bom8",
            "lantern.md",
            "\u{feff}---\ntitle: The Lantern\n---\n\n# Chapter One\n\nWords here.\n".as_bytes(),
        );
        assert_eq!(d.title, "The Lantern");
        assert_eq!(all_text(&d), "Words here.");

        // UTF-16, both ways round.
        let text = "Chapter One\r\n\r\nCaf\u{e9} \u{201c}noir\u{201d}.\r\n";
        let mut le = vec![0xFF, 0xFE];
        let mut be = vec![0xFE, 0xFF];
        for u in text.encode_utf16() {
            le.extend_from_slice(&u.to_le_bytes());
            be.extend_from_slice(&u.to_be_bytes());
        }
        for (tag, bytes) in [("utf16le", le), ("utf16be", be)] {
            let d = read_bytes(tag, "noir.txt", &bytes);
            assert_eq!(all_text(&d), "Caf\u{e9} \u{201c}noir\u{201d}.", "{tag}");
            assert_eq!(shape_of(&d)[0].1[0].0, "Chapter One", "{tag}");
        }
    }

    #[test]
    fn plain_text_with_a_paragraph_on_each_line_still_finds_its_chapters() {
        let txt = "Chapter One\nIt began with a letter.\nShe read it twice.\nChapter Two\nNo one wrote back.\n";
        let d = build(text_blocks(txt, false), None, "Letters".into());
        assert_eq!(
            shape_of(&d),
            vec![(
                None,
                vec![
                    ("Chapter One".into(), vec!["Scene One".into()]),
                    ("Chapter Two".into(), vec!["Scene One".into()]),
                ]
            )]
        );
        assert_eq!(
            all_text(&d),
            "It began with a letter.\nShe read it twice.\n\nNo one wrote back.",
            "each line stays its own paragraph"
        );
        // A wrapped line that only starts with the word is still prose.
        let txt = "It began with a letter that turned the page on the next\nchapter of her life, and she knew it.\n";
        let d = build(text_blocks(txt, false), None, "Letters".into());
        assert_eq!(d.chapters(), 1);
        assert!(all_text(&d).contains("chapter of her life"));
    }

    #[test]
    fn hard_wrapped_paragraphs_are_joined_back_into_one() {
        let txt = "CHAPTER ONE\n\n\
                   The rain had stopped by the time Ada Quill reached the\n\
                   harbour, and the boats knocked together in the dark like\n\
                   old friends who had run out of things to say.\n\n\
                   She waited at the end of the pier for a long while, counting\n\
                   the lamps along the far shore until she lost her place.\n";
        let d = build(text_blocks(txt, false), None, "Harbour".into());
        assert_eq!(
            all_text(&d),
            "The rain had stopped by the time Ada Quill reached the \
             harbour, and the boats knocked together in the dark like \
             old friends who had run out of things to say.\n\n\
             She waited at the end of the pier for a long while, counting \
             the lamps along the far shore until she lost her place."
        );
        // Short lines with blank lines between them (verse, a list) stay
        // as they are.
        let verse = "The wind\nthe salt\nthe door\n\nand then\nthe tide\n";
        let d = build(text_blocks(verse, false), None, "Verse".into());
        assert_eq!(
            all_text(&d),
            "The wind\nthe salt\nthe door\n\nand then\nthe tide"
        );
    }

    #[test]
    fn only_real_front_matter_is_taken_as_front_matter() {
        let md = "---\ntitle: The Lantern\nauthor: Ada Quill\ntags:\n  - fiction\n---\n\nWords.\n";
        assert_eq!(
            split_frontmatter(md),
            (Some("The Lantern".into()), "\nWords.\n")
        );
        // Prose between two rules is the story, not front matter.
        let story = "---\n\nThe night was cold. She said: not now.\n\n---\n\nMorning came.\n";
        let (front, body) = split_frontmatter(story);
        assert_eq!(front, None);
        assert_eq!(body, story);
        let d = build(text_blocks(body, true), front, "Night".into());
        assert!(all_text(&d).contains("The night was cold. She said: not now."));
        assert!(all_text(&d).contains("Morning came."));
    }

    /// The folder may be the one the terminal stands in, or a drive: a new
    /// folder in its place would leave the writer in one that's gone.
    #[test]
    fn a_draft_goes_into_the_empty_folder_that_is_there() {
        let dir = std::env::temp_dir().join(format!("grimoire-import-here-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let root = dir.join("Here");
        std::fs::create_dir_all(&root).unwrap();
        #[cfg(unix)]
        let same = {
            use std::os::unix::fs::MetadataExt;
            |p: &Path| std::fs::metadata(p).unwrap().ino()
        };
        #[cfg(windows)]
        let same = |p: &Path| crate::names::file_number(p).map(|n| [n[0], n[1]]);
        let before = same(&root);
        let draft = build(
            text_blocks("# Chapter One\n\nThe lamp went out.\n", true),
            None,
            "The Lamp".into(),
        );
        make_book(&root, &draft).unwrap();
        assert_eq!(same(&root), before, "another folder in its place");
        let p = crate::project::Project::load(&root).unwrap();
        assert!(
            p.nodes
                .iter()
                .any(|n| n.body.contains("The lamp went out."))
        );
        // Nothing is left beside the book, in it or around it.
        for at in [&dir, &root] {
            for e in std::fs::read_dir(at).unwrap() {
                let name = e.unwrap().file_name();
                assert!(!crate::atomic::is_temp(Path::new(&name)), "{name:?}");
            }
        }
        // A second time there are things in it, and they stay.
        assert!(make_book(&root, &draft).is_err());
        assert!(root.join("manuscript").is_dir());
        let _ = std::fs::remove_dir_all(&dir);
    }

    fn md(text: &str) -> Draft {
        build(text_blocks(text, true), None, "x".into())
    }

    fn txt(text: &str) -> Draft {
        build(text_blocks(text, false), None, "x".into())
    }

    fn part_titles(d: &Draft) -> Vec<Option<&str>> {
        d.shape.parts.iter().map(|p| p.title.as_deref()).collect()
    }

    #[test]
    fn a_part_with_nothing_in_it_yet_keeps_its_place() {
        let d = txt(
            "Part One\n\nChapter One\n\nIt was dark.\n\nPart Two: The Ferry\n\nPart Three: The Sea\n",
        );
        assert_eq!(
            part_titles(&d),
            [
                Some("Part One"),
                Some("Part Two: The Ferry"),
                Some("Part Three: The Sea")
            ]
        );
        let kept = outline_of(&d, "empty-parts");
        assert!(kept.iter().any(|t| t == "Part Three: The Sea"), "{kept:?}");
    }

    #[test]
    fn a_title_with_a_line_under_it_is_a_heading() {
        let d = md(
            "Chapter One\n===========\n\nIt was dark.\n\nThe Door\n--------\n\nShe left.\n---\nShe came back.\n",
        );
        let scenes: Vec<_> = d.shape.parts[0].chapters[0]
            .scenes
            .iter()
            .map(|s| (s.title.as_str(), s.body.as_str()))
            .collect();
        assert_eq!(d.shape.parts[0].chapters[0].title, "Chapter One");
        assert_eq!(
            scenes,
            [
                ("Scene One", "It was dark."),
                ("The Door", "She left."),
                ("Scene Three", "She came back.")
            ]
        );
        let d = txt("THE LAMP\n========\n\nChapter One\n-----------\n\nIt was dark.\n");
        assert_eq!(d.title, "THE LAMP");
        assert_eq!(d.before, "");
        assert_eq!(d.shape.parts[0].chapters[0].title, "Chapter One");
        assert_eq!(all_text(&d), "It was dark.");
    }

    #[test]
    fn a_heading_keeps_every_word_and_sign_of_its_own() {
        let d = md("## A Song in C#\n\nShe sang.\n\n## The End of It ##\n\nHe left.\n");
        let titles: Vec<_> = d.shape.parts[0]
            .chapters
            .iter()
            .map(|c| c.title.as_str())
            .collect();
        assert_eq!(titles, ["A Song in C#", "The End of It"]);
        // The file's own title is another one than the heading's.
        let d = read_bytes(
            "two-titles",
            "lamp.md",
            b"---\ntitle: The Lamp\n---\n\n# The Lamp, or the Long Night\n\n## Chapter One\n\nIt was dark.\n",
        );
        assert_eq!(d.title, "The Lamp");
        assert_eq!(d.before, "The Lamp, or the Long Night");
    }

    #[test]
    fn parts_with_names_of_their_own_are_parts() {
        let d = md(
            "# Summer\n\n## Chapter 1\n\nHot.\n\n## Chapter 2\n\nHotter.\n\n# Winter\n\n## Chapter 3\n\nCold.\n\n# Thanks\n\nTo Vess.\n",
        );
        assert_eq!(
            shape_of(&d)
                .iter()
                .map(|(t, c)| (
                    t.as_deref(),
                    c.iter().map(|c| c.0.as_str()).collect::<Vec<_>>()
                ))
                .collect::<Vec<_>>(),
            [
                (Some("Summer"), vec!["Chapter 1", "Chapter 2"]),
                (Some("Winter"), vec!["Chapter 3", "Thanks"]),
            ]
        );
    }

    #[test]
    fn one_wrong_byte_spoils_only_itself() {
        let mut raw = "“Hello,” she said — café.\n\nIt isn".as_bytes().to_vec();
        raw.push(0x92);
        raw.extend("t “over”.\n".as_bytes());
        let d = read_bytes("mixed", "lantern.txt", &raw);
        assert_eq!(
            all_text(&d),
            "“Hello,” she said — café.\n\nIt isn’t “over”."
        );
    }

    #[test]
    fn a_text_from_an_old_mac_has_its_lines_and_its_quotes() {
        let d = read_bytes(
            "old-mac",
            "lantern.txt",
            b"Chapter One\r\r\xd2Hello,\xd3 she said \xd1 caf\x8e n\xd5 all.\r\rHe left.\r",
        );
        assert_eq!(d.shape.parts[0].chapters[0].title, "Chapter One");
        assert_eq!(all_text(&d), "“Hello,” she said — café n’ all.\n\nHe left.");
    }

    #[test]
    fn a_number_in_roman_letters_stays_one() {
        let titles = |text: &str| -> Vec<String> {
            let d = txt(text);
            let parts = d.shape.parts.iter();
            parts
                .flat_map(|p| {
                    let own = p.title.clone().into_iter();
                    own.chain(p.chapters.iter().map(|c| c.title.clone()))
                })
                .collect()
        };
        assert_eq!(
            titles(
                "PART II: THE SEA\n\nCHAPTER III\n\nIt was dark.\n\nCHAPTER IV. THE MIX\n\nHe left.\n\nCHAPTER XLIX - LIV\n\nShe left.\n"
            ),
            [
                "Part II: The Sea",
                "Chapter III",
                "Chapter IV. The Mix",
                "Chapter XLIX - Liv"
            ]
        );
    }

    /// A draft of anything a writer's file may hold, in any order. Each word
    /// that starts with "w" stands in it once.
    fn any_draft(d: &mut crate::dice::Dice, markdown: bool) -> (String, usize) {
        let mut n = 0;
        let mut out = String::new();
        let wrapped = d.often(20);
        let few_signs = d.often(50);
        for _ in 0..1 + d.below(14) {
            let mut some = |most: usize, d: &mut crate::dice::Dice| -> String {
                let many = 1 + d.below(most);
                let words: Vec<String> = (0..many)
                    .map(|_| {
                        n += 1;
                        let (before, after) = match d.below(if few_signs { 40 } else { 12 }) {
                            0 => ("“", "”"),
                            1 => ("*", "*"),
                            2 => ("", ","),
                            3 => ("", "."),
                            4 => ("caf\u{e9} ", " —"),
                            5 => ("", "#"),
                            _ => ("", ""),
                        };
                        format!("{before}w{n}w{after}")
                    })
                    .collect();
                words.join(" ")
            };
            let numbers = ["One", "2", "III", "Twenty-Three", "4."];
            let piece = match d.below(22) {
                0 | 1 => format!("Chapter {}", d.pick(&numbers)),
                2 => format!("Chapter {}: {}", d.pick(&numbers), some(4, d)),
                3 => format!("CHAPTER {}", some(3, d).to_uppercase()),
                4 => format!("Part {}", d.pick(&numbers)),
                5 => format!("PART {}: {}", d.pick(&numbers), some(3, d)),
                6 => d.pick(&["Prologue", "Epilogue", "INTERLUDE"]).to_string(),
                7 | 8 if markdown => format!("{} {}", "#".repeat(1 + d.below(4)), some(4, d)),
                9 if markdown => format!(
                    "{} Chapter {}: {}",
                    "#".repeat(1 + d.below(3)),
                    d.pick(&numbers),
                    some(3, d)
                ),
                10 => {
                    let title = some(4, d);
                    let long = if d.often(50) {
                        title.chars().count()
                    } else {
                        3
                    };
                    format!("{title}\n{}", d.pick(&["=", "-"]).repeat(long))
                }
                11 | 12 => d
                    .pick(&["***", "* * *", "#", "---", "⁂", "~", "§"])
                    .to_string(),
                13 => {
                    let lines: Vec<String> = (0..2 + d.below(3)).map(|_| some(9, d)).collect();
                    lines.join("\n")
                }
                14 => format!("   {}  ", some(6, d)),
                _ => some(30, d),
            };
            out.push_str(&piece);
            out.push_str(match d.below(10) {
                0 => "\n",
                1 => "\n\n\n",
                _ if wrapped => "\n\n",
                _ => "\n\n",
            });
        }
        (out, n)
    }

    /// Every "w17w" of the draft, in the order the book has them. The book's
    /// own title comes first.
    fn marks_in(d: &Draft) -> (Vec<usize>, Vec<usize>) {
        let find = |text: &str| -> Vec<usize> {
            text.to_lowercase()
                .split(|c: char| !c.is_ascii_alphanumeric())
                .filter_map(|w| w.strip_prefix('w')?.strip_suffix('w')?.parse().ok())
                .collect()
        };
        let mut inside = find(&d.before);
        for p in &d.shape.parts {
            inside.extend(find(p.title.as_deref().unwrap_or("")));
            for c in &p.chapters {
                inside.extend(find(&c.title));
                for s in &c.scenes {
                    inside.extend(find(&s.title));
                    inside.extend(find(&s.body));
                }
            }
        }
        (find(&d.title), inside)
    }

    #[test]
    fn any_draft_comes_in_with_every_word_once_and_in_order() {
        crate::dice::many(20_000, |seed, d| {
            let markdown = d.often(60);
            let (text, words) = any_draft(d, markdown);
            let front = d.often(20).then(|| "The Lamp".to_string());
            let draft = build(text_blocks(&text, markdown), front, "x".into());
            let (title, inside) = marks_in(&draft);
            let ordered = inside.windows(2).all(|w| w[0] < w[1]);
            let mut all = [title, inside].concat();
            all.sort_unstable();
            assert!(
                ordered && all == (1..=words).collect::<Vec<_>>(),
                "seed {seed}, markdown {markdown}\n{text}\n----\n{:?}\n{:?}\nbefore: {:?}",
                draft.title,
                shape_of(&draft),
                draft.before,
            );
        });
    }

    #[test]
    fn any_text_reads_the_same_however_it_was_saved() {
        crate::dice::many(20_000, |seed, d| {
            let (text, _) = any_draft(d, true);
            let utf16 = |le: bool| -> Vec<u8> {
                text.encode_utf16()
                    .flat_map(|u| if le { u.to_le_bytes() } else { u.to_be_bytes() })
                    .collect()
            };
            // Two or three signs alone don't tell how they were saved.
            let raw: Vec<u8> = match d.below(if text.len() > 20 { 6 } else { 4 }) {
                0 => text.clone().into_bytes(),
                1 => [&[0xEF, 0xBB, 0xBF], text.as_bytes()].concat(),
                2 => [vec![0xFF, 0xFE], utf16(true)].concat(),
                3 => [vec![0xFE, 0xFF], utf16(false)].concat(),
                4 => utf16(true),
                _ => utf16(false),
            };
            assert_eq!(decode(&raw), text, "seed {seed}");
        });
    }

    #[test]
    fn markdown_from_another_program_comes_in_as_it_reads() {
        // A web word processor writes bold headings and a backslash in front
        // of every sign that could mean something.
        let d = md(
            "# **THE LAMP**\n\n## **Chapter 1**\n\nWait\\! It wasn\\'t *the* end\\. 5 \\* 3\\.\n\n\\*\\*\\*\n\nShe left\\-\n\n\\* \\* \\*\n\nHe stayed, in C:\\Lamps.\\\nAnd left\\.\n\n## *Chapter 2:* The ***Argo***\n\nIt sank.\n",
        );
        assert_eq!(d.title, "THE LAMP");
        assert_eq!(
            chapters_of(&d),
            [
                (
                    "Chapter 1",
                    vec![
                        "Wait! It wasn't *the* end. 5 * 3.",
                        "She left-",
                        "He stayed, in C:\\Lamps.\nAnd left."
                    ]
                ),
                ("Chapter 2: The Argo", vec!["It sank."])
            ]
        );
        // In plain text a backslash is one.
        let d = txt("Chapter 1\n\nWait\\! 5 \\* 3.\n");
        assert_eq!(all_text(&d), "Wait\\! 5 \\* 3.");
    }

    const W: &str = "http://schemas.openxmlformats.org/wordprocessingml/2006/main";

    /// A Word file made of these parts ("word/document.xml" and its text).
    fn word_file(parts: &[(&str, String)]) -> Vec<u8> {
        use std::io::{Cursor, Write};
        let mut z = zip::ZipWriter::new(Cursor::new(Vec::new()));
        for (name, xml) in parts {
            z.start_file(*name, zip::write::SimpleFileOptions::default())
                .unwrap();
            z.write_all(xml.as_bytes()).unwrap();
        }
        z.finish().unwrap().into_inner()
    }

    /// The draft of a Word file with this inside its body.
    fn word(tag: &str, body: &str) -> Draft {
        word_with(tag, body, &[])
    }

    fn word_with(tag: &str, body: &str, others: &[(&str, &str)]) -> Draft {
        let spaces = format!(
            "xmlns:w='{W}' xmlns:mc='http://schemas.openxmlformats.org/markup-compatibility/2006' xmlns:v='urn:schemas-microsoft-com:vml' xmlns:o='urn:schemas-microsoft-com:office:office'"
        );
        let mut parts = vec![(
            "word/document.xml",
            format!("<w:document {spaces}><w:body>{body}</w:body></w:document>"),
        )];
        for (name, inside) in others {
            let kind = name
                .trim_start_matches("word/")
                .trim_end_matches(".xml")
                .to_string();
            parts.push((name, format!("<w:{kind} {spaces}>{inside}</w:{kind}>")));
        }
        read_bytes(tag, "lamp.docx", &word_file(&parts))
    }

    /// A paragraph of plain words.
    fn wp(text: &str) -> String {
        format!("<w:p><w:r><w:t xml:space='preserve'>{text}</w:t></w:r></w:p>")
    }

    /// A paragraph with these properties around its words.
    fn wps(props: &str, text: &str) -> String {
        format!("<w:p><w:pPr>{props}</w:pPr><w:r><w:t>{text}</w:t></w:r></w:p>")
    }

    /// Each chapter's title with the words of its scenes.
    fn chapters_of(d: &Draft) -> Vec<(&str, Vec<&str>)> {
        d.shape
            .parts
            .iter()
            .flat_map(|p| &p.chapters)
            .map(|c| {
                let scenes = c.scenes.iter().map(|s| s.body.as_str()).collect();
                (c.title.as_str(), scenes)
            })
            .collect()
    }

    #[test]
    fn a_chapter_line_that_is_only_bold_in_word_starts_a_chapter() {
        let bold = |t: &str| format!("<w:p><w:r><w:rPr><w:b/></w:rPr><w:t>{t}</w:t></w:r></w:p>");
        let d = word(
            "bold",
            &[
                bold("Chapter One"),
                wp("It was dark."),
                bold("CHAPTER TWO: THE DOOR"),
                wp("She left."),
            ]
            .concat(),
        );
        assert_eq!(
            chapters_of(&d),
            [
                ("Chapter One", vec!["It was dark."]),
                ("Chapter Two: The Door", vec!["She left."])
            ]
        );
    }

    #[test]
    fn chapters_that_are_only_a_number_are_chapters() {
        let d = txt("The Lamp\n\n1\n\nIt was dark.\n\n2\n\nShe left.\n\n3\n\nIt burned.\n");
        assert_eq!(
            chapters_of(&d),
            [
                ("Chapter 1", vec!["It was dark."]),
                ("Chapter 2", vec!["She left."]),
                ("Chapter 3", vec!["It burned."])
            ]
        );
        assert_eq!(d.before, "The Lamp");
        // Numbers that don't count up from one are the story's.
        let d = txt("He looked at the board.\n\n7\n\nThen it changed.\n\n12\n\nHe ran.\n");
        assert_eq!(d.shape.parts[0].chapters.len(), 1);
    }

    #[test]
    fn words_moved_or_boxed_in_word_come_in_once() {
        let moved = "<w:p><w:r><w:t>One.</w:t></w:r></w:p><w:p><w:moveFrom w:id='1'><w:r><w:t>Moved.</w:t></w:r></w:moveFrom></w:p><w:p><w:r><w:t>Two.</w:t></w:r></w:p><w:p><w:moveTo w:id='2'><w:r><w:t>Moved.</w:t></w:r></w:moveTo></w:p>";
        assert_eq!(all_text(&word("moved", moved)), "One.\n\nTwo.\n\nMoved.");
        let inside = "<w:txbxContent><w:p><w:r><w:t>A sign.</w:t></w:r></w:p></w:txbxContent>";
        let boxed = format!(
            "<w:p><w:r><w:t xml:space='preserve'>Before it, </w:t></w:r><w:r><mc:AlternateContent><mc:Choice Requires='wps'>{inside}</mc:Choice><mc:Fallback><w:pict>{inside}</w:pict></mc:Fallback></mc:AlternateContent></w:r><w:r><w:t>after it.</w:t></w:r></w:p>"
        );
        assert_eq!(
            all_text(&word("boxed", &boxed)),
            "Before it, after it.\n\nA sign."
        );
    }

    #[test]
    fn no_two_words_of_a_word_file_grow_together() {
        let d = word(
            "joined",
            "<w:p><w:r><w:t>twenty</w:t><w:noBreakHyphen/><w:t>three</w:t></w:r><w:r><w:br w:type='textWrapping'/><w:t>lamps</w:t></w:r><w:r><w:br w:type='page'/><w:t>and</w:t><w:cr/><w:t>one co</w:t><w:softHyphen/><w:t>rner</w:t></w:r></w:p>",
        );
        assert_eq!(all_text(&d), "twenty-three\nlamps\nand\none corner");
        // A big first letter is a paragraph of its own in the file.
        let d = word(
            "drop-cap",
            &[
                wps("<w:framePr w:dropCap='drop' w:lines='3'/>", "I"),
                wp("t was dark."),
            ]
            .concat(),
        );
        assert_eq!(all_text(&d), "It was dark.");
    }

    #[test]
    fn a_scene_break_that_word_drew_as_a_line_is_one() {
        // `***` and Enter: Word takes the stars away and draws a line under
        // the paragraph above.
        let line =
            "<w:pBdr><w:bottom w:val='dotted' w:sz='24' w:space='1' w:color='auto'/></w:pBdr>";
        let rule = "<w:p><w:r><w:pict><v:rect style='width:0;height:1.5pt' o:hr='t'/></w:pict></w:r></w:p>";
        let d = word(
            "lines",
            &[
                wp("One."),
                wps(line, "Two."),
                wp("Three."),
                wps(line, ""),
                wp("Four."),
                rule.to_string(),
                wp("Five."),
            ]
            .concat(),
        );
        assert_eq!(
            chapters_of(&d),
            [(
                "Chapter One",
                vec!["One.\n\nTwo.", "Three.", "Four.", "Five."]
            )]
        );
    }

    #[test]
    fn a_heading_word_numbers_by_itself_is_a_chapter() {
        let styles = "<w:style w:type='paragraph' w:styleId='Kap'><w:name w:val='Chapter Title'/><w:basedOn w:val='H1'/></w:style><w:style w:type='paragraph' w:styleId='H1'><w:name w:val='heading 1'/><w:pPr><w:numPr><w:numId w:val='3'/></w:numPr><w:outlineLvl w:val='0'/></w:pPr></w:style><w:style w:type='paragraph' w:styleId='Mine'><w:name w:val='My own'/><w:pPr><w:outlineLvl w:val='0'/></w:pPr></w:style>";
        let empty = "<w:p><w:pPr><w:pStyle w:val='Kap'/></w:pPr></w:p>";
        let d = word_with(
            "numbered",
            &[
                empty.to_string(),
                wp("It was dark."),
                wps("<w:pStyle w:val='Kap'/>", "The Door"),
                wp("She left."),
                empty.to_string(),
                wp("It burned."),
                wps("<w:pStyle w:val='Mine'/>", "The Ferry"),
                wp("He stayed."),
            ]
            .concat(),
            &[("word/styles.xml", styles)],
        );
        assert_eq!(
            chapters_of(&d),
            [
                ("Chapter 1", vec!["It was dark."]),
                ("The Door", vec!["She left."]),
                ("Chapter 3", vec!["It burned."]),
                ("The Ferry", vec!["He stayed."])
            ]
        );
    }

    #[test]
    fn a_word_file_with_its_parts_under_other_names_opens() {
        let rels = |targets: &[(&str, &str)]| {
            let each: String = targets
                .iter()
                .map(|(kind, target)| format!("<Relationship Id='r{kind}' Type='http://schemas.openxmlformats.org/officeDocument/2006/relationships/{kind}' Target='{target}'/>"))
                .collect();
            format!(
                "<Relationships xmlns='http://schemas.openxmlformats.org/package/2006/relationships'>{each}</Relationships>"
            )
        };
        let strict = "http://purl.oclc.org/ooxml/wordprocessingml/main";
        let d = read_bytes(
            "renamed-parts",
            "lamp.docx",
            &word_file(&[
                (
                    "_rels/.rels",
                    rels(&[("officeDocument", "/word/document2.xml")]),
                ),
                (
                    "word/_rels/document2.xml.rels",
                    rels(&[("styles", "styles2.xml"), ("footnotes", "footnotes2.xml")]),
                ),
                (
                    "word/document2.xml",
                    format!(
                        "<w:document xmlns:w='{strict}'><w:body><w:p><w:pPr><w:pStyle w:val='a1'/></w:pPr><w:r><w:t>The Door</w:t></w:r></w:p><w:p><w:r><w:t>It was dark.</w:t><w:footnoteReference w:id='2'/><w:footnoteReference w:id='9'/></w:r></w:p></w:body></w:document>"
                    ),
                ),
                (
                    "word/styles2.xml",
                    format!(
                        "<w:styles xmlns:w='{strict}'><w:style w:type='paragraph' w:styleId='a1'><w:name w:val='heading 1'/></w:style></w:styles>"
                    ),
                ),
                (
                    "word/footnotes2.xml",
                    format!(
                        "<w:footnotes xmlns:w='{strict}'><w:footnote w:id='2'><w:p><w:r><w:t>So they say.</w:t></w:r></w:p></w:footnote></w:footnotes>"
                    ),
                ),
            ]),
        );
        // A note that the file has lost doesn't keep the book out.
        assert_eq!(
            chapters_of(&d),
            [(
                "The Door",
                vec!["It was dark.\n\n[footnote 1] So they say.\n\n[footnote 2]"]
            )]
        );
    }

    /// Words in a paragraph, with these properties of their own.
    fn wr(props: &str, text: &str) -> String {
        format!("<w:r><w:rPr>{props}</w:rPr><w:t xml:space='preserve'>{text}</w:t></w:r>")
    }

    #[test]
    fn a_comment_in_word_comes_in_as_a_note() {
        let mark = |id: u8| format!("<w:r><w:commentReference w:id='{id}'/></w:r>");
        let body = [
            format!(
                "<w:p><w:pPr><w:pStyle w:val='Heading1'/></w:pPr>{}{}</w:p>",
                wr("", "The Door"),
                mark(1)
            ),
            format!(
                "<w:p>{}{}{}</w:p>",
                wr("", "It was dark"),
                mark(2),
                wr("", ", and cold. ")
            ),
            format!("<w:p>{}{}</w:p>", wr("", "Chapter Two"), mark(3)),
            wp("She left."),
        ]
        .concat();
        let comments = "
            <w:comment w:id='1' w:author='Ada Quill'><w:p><w:r><w:t>A better name?</w:t></w:r></w:p></w:comment>
            <w:comment w:id='2' w:author='Bo'><w:p><w:r><w:t>How dark? 100%%</w:t></w:r></w:p><w:p><w:r><w:t>Say it.</w:t></w:r></w:p></w:comment>
            <w:comment w:id='3'><w:p><w:r><w:t>Too soon</w:t></w:r></w:p></w:comment>";
        let d = word_with("comments", &body, &[("word/comments.xml", comments)]);
        assert_eq!(d.title, "The Door");
        assert_eq!(
            d.before,
            "%% Ada Quill: A better name? %%\n\nIt was dark %% Bo: How dark? 100% Say it. %%, and cold."
        );
        assert_eq!(
            chapters_of(&d),
            [("Chapter Two", vec!["%% Comment: Too soon %%\n\nShe left."])]
        );
        // They are no words of the story, and the book has them nowhere.
        let story = crate::notes::strip_notes(&d.before);
        assert_eq!(story.trim(), "It was dark, and cold.");
        assert_eq!(d.words(), 5 + 2);
    }

    #[test]
    fn words_that_word_underlines_or_slants_in_a_style_are_in_italics() {
        let body = [
            format!(
                "<w:p>{}{}{}{}</w:p>",
                wr("", "She read "),
                wr("<w:u w:val='single'/>", "The Lamp"),
                wr("<w:u w:val='none'/>", " and "),
                "<w:hyperlink><w:r><w:rPr><w:u w:val='single'/></w:rPr><w:t>lamp.example</w:t></w:r></w:hyperlink>"
            ),
            // A letter that is all in italics, with one word upright.
            format!(
                "<w:p><w:pPr><w:pStyle w:val='letter'/></w:pPr>{}{}{}</w:p>",
                wr("", "Dear Bo, the "),
                wr("<w:rStyle w:val='emph'/>", "Argo"),
                wr("", " is gone.")
            ),
            // One quoted word, and stars that the writer typed.
            format!("<w:p>{}{}</w:p>", wr("<w:i/>", "Never"), wr("", ", he *said*.")),
        ]
        .concat();
        let styles = "
            <w:style w:type='paragraph' w:default='1' w:styleId='plain'><w:name w:val='Normal'/><w:rPr><w:b/></w:rPr></w:style>
            <w:style w:type='paragraph' w:styleId='letter'><w:name w:val='Letter'/><w:basedOn w:val='plain'/><w:rPr><w:i/></w:rPr></w:style>
            <w:style w:type='character' w:styleId='emph'><w:name w:val='Emphasis'/></w:style>";
        let d = word_with("looks", &body, &[("word/styles.xml", styles)]);
        assert_eq!(
            all_text(&d),
            "She read *The Lamp* and lamp.example\n\n*Dear Bo, the* Argo *is gone.*\n\n*Never*, he *said*."
        );
    }

    #[test]
    fn a_line_that_ends_early_in_word_keeps_its_italics_and_its_place() {
        let br = "<w:r><w:br/></w:r>";
        let d = word(
            "soft-lines",
            &[
                // "Chapter One" and its name on two lines of one heading.
                format!(
                    "<w:p><w:pPr><w:pStyle w:val='Heading1'/></w:pPr>{}{br}{}</w:p>",
                    wr("", "Chapter One"),
                    wr("", "The Door")
                ),
                // A verse, all in italics.
                "<w:p><w:r><w:rPr><w:i/></w:rPr><w:t>The lamp</w:t><w:br/><w:t>is out.</w:t></w:r></w:p>"
                    .into(),
                // A draft whose lines all end that way.
                format!(
                    "<w:p>{}{br}{}{br}{br}{}{br}{}</w:p>",
                    wr("<w:b/>", "Chapter Two"),
                    wr("", "She left."),
                    wr("", "* * *"),
                    wr("", "He stayed.")
                ),
            ]
            .concat(),
        );
        assert_eq!(
            chapters_of(&d),
            [(
                "Chapter One: The Door",
                vec![
                    "*The lamp*\n*is out.*\n\n**Chapter Two**\n\nShe left.",
                    "He stayed."
                ]
            ),]
        );
    }

    #[test]
    fn what_word_shows_beside_or_in_the_words_is_there() {
        let math = "xmlns:m='http://schemas.openxmlformats.org/officeDocument/2006/math'";
        let d = word(
            "beside",
            &[
                "<w:p><w:r><w:ruby><w:rubyPr/><w:rt><w:r><w:t>kanji</w:t></w:r></w:rt><w:rubyBase><w:r><w:t>漢字</w:t></w:r></w:rubyBase></w:ruby></w:r><w:r><w:t>, he wrote.</w:t></w:r></w:p>".to_string(),
                format!("<w:p><w:r><w:t>Then </w:t></w:r><m:oMath {math}><m:r><m:t>a+b</m:t></m:r></m:oMath><w:r><w:t xml:space='preserve'> was all.</w:t></w:r></w:p>"),
                "<w:p><w:r><w:t>Fine </w:t></w:r><w:r><w:sym w:font='Wingdings' w:char='F04A'/></w:r></w:p>".to_string(),
                "<w:p><w:r><w:sym w:font='Wingdings' w:char='F09F'/></w:r></w:p>".to_string(),
                wp("It was 100%% dark."),
                wp("# 5 was his."),
                wp("&gt; or less."),
                wp("❦"),
                wp("The end of it."),
            ]
            .concat(),
        );
        let story = &d.shape.parts[0].chapters[0].scenes;
        let bodies: Vec<&str> = story.iter().map(|s| s.body.as_str()).collect();
        assert_eq!(
            bodies[0],
            "漢字(kanji), he wrote.\n\nThen a+b was all.\n\nFine ☺"
        );
        assert_eq!(
            bodies[1],
            "It was 100%\\% dark.\n\n\\# 5 was his.\n\n\\> or less."
        );
        assert_eq!(bodies[2], "The end of it.");
    }

    #[test]
    fn a_word_file_that_cant_be_read_says_why() {
        let why = |name: &str, bytes: &[u8]| {
            let d = std::env::temp_dir()
                .join(format!("grimoire-import-why-{name}-{}", std::process::id()));
            std::fs::write(&d, bytes).unwrap();
            let path = d.with_extension("docx");
            std::fs::rename(&d, &path).unwrap();
            let said = crate::project::short_reason(&read(&path).unwrap_err());
            std::fs::remove_file(&path).unwrap();
            said
        };
        // An old .doc with a new ending, or one with a password.
        let old = why("old", &[0xd0, 0xcf, 0x11, 0xe0, 0xa1, 0xb1, 0x1a, 0xe1]);
        assert!(old.contains("save it as a new .docx"), "{old}");
        assert!(why("text", b"It was dark.").contains("isn't a Word file"));
        let empty = word_file(&[("hello.txt", "Hello.".into())]);
        assert!(why("empty", &empty).contains("no document inside"));
        let cut = word_file(&[("word/document.xml", "<w:document><w:body><w:p>".into())]);
        assert!(why("cut", &cut).contains("damaged"));
    }

    #[test]
    fn chapters_in_words_title_style_are_chapters() {
        let title = |t: &str| wps("<w:pStyle w:val='Title'/>", t);
        let night = "It was dark. ".repeat(30);
        // Every chapter's name in the style that is made for the book's.
        let d = word(
            "titles",
            &[
                title("The Door"),
                wp(night.trim()),
                title("The Ferry"),
                wp("She left."),
            ]
            .concat(),
        );
        assert_eq!(d.title, "Lamp");
        assert_eq!(
            chapters_of(&d),
            [
                ("The Door", vec![night.trim()]),
                ("The Ferry", vec!["She left."])
            ]
        );
        // The book's name first, with a line under it, then its chapters.
        let d = word(
            "titles-and-name",
            &[
                title("The Lamp"),
                wp("by Ada Quill"),
                title("Chapter One"),
                wp("It was dark."),
                title("Chapter Two"),
                wp("She left."),
            ]
            .concat(),
        );
        assert_eq!(
            (d.title.as_str(), d.before.as_str()),
            ("The Lamp", "by Ada Quill")
        );
        assert_eq!(
            chapters_of(&d),
            [
                ("Chapter One", vec!["It was dark."]),
                ("Chapter Two", vec!["She left."])
            ]
        );
        // A name on two lines is one name, with real headings under it.
        let heading = |t: &str| wps("<w:pStyle w:val='Heading1'/>", t);
        let d = word(
            "title-twice",
            &[
                title("The Lamp"),
                title("A Story"),
                heading("One Night"),
                wp("It was dark."),
                heading("One Day"),
                wp("She left."),
            ]
            .concat(),
        );
        assert_eq!(
            (d.title.as_str(), d.before.as_str()),
            ("The Lamp", "A Story")
        );
        assert_eq!(chapters_of(&d)[1], ("One Day", vec!["She left."]));
    }

    /// An old text file breaks its lines at a width, and any word can come to
    /// stand at the start of one.
    #[test]
    fn a_broken_line_that_starts_with_chapter_stays_in_its_paragraph() {
        let story = [
            "It was a long evening, and she had the old book open on her",
            "knees by the fire that the others had let go down. She thought",
            "Chapter Nine the best of them, and it was the one she always",
            "read aloud when there was nobody there to hear her do so. It",
            "was about the sea, and a lamp that somebody had left alight.",
        ];
        let d = txt(&format!(
            "CHAPTER ONE\n\n{}\n\nThen she slept.\n",
            story.join("\n")
        ));
        assert_eq!(
            chapters_of(&d),
            [(
                "Chapter One",
                vec![&*format!("{}\n\nThen she slept.", story.join(" "))]
            )]
        );
    }

    /// The list of chapters at the front of a draft that was saved as text.
    /// Each line of it reads as a chapter with nothing in it.
    #[test]
    fn a_typed_table_of_contents_makes_no_chapters() {
        let story = "It was dark, and she had the lamp with her. ".repeat(20);
        let story = story.trim();
        let d = txt(&format!(
            "The Lamp\n\nContents\n\nChapter One\t1\nChapter Two . . . . 9\n\
             Chapter Three: The Sea ...... 15\n\n\
             Chapter One\n\n{story}\n\nChapter Two\n\n{story}\n\n\
             Chapter Three: The Sea\n\n{story}\n"
        ));
        assert_eq!(
            chapters_of(&d),
            [
                ("Chapter One", vec![story]),
                ("Chapter Two", vec![story]),
                ("Chapter Three: The Sea", vec![story])
            ]
        );
        assert_eq!(
            d.before,
            "The Lamp\n\nContents\n\nChapter One\t1\n\nChapter Two . . . . 9\n\n\
             Chapter Three: The Sea ...... 15"
        );

        // One that begins again at each part, with names the chapters have on
        // a line of their own.
        let d = txt(&format!(
            "CONTENTS\n\nBOOK THE FIRST\n\n  CHAPTER I    The Door\n  CHAPTER II   The Lamp\n\n\
             BOOK THE SECOND\n\n  CHAPTER I    The Sea\n  CHAPTER II   The Boat\n\n\n\
             BOOK THE FIRST\n\nCHAPTER I.\nThe Door\n\n{story}\n\nCHAPTER II.\nThe Lamp\n\n{story}\n\n\
             BOOK THE SECOND\n\nCHAPTER I.\nThe Sea\n\n{story}\n\nCHAPTER II.\nThe Boat\n\n{story}\n"
        ));
        assert_eq!(
            part_titles(&d),
            [Some("Book The First"), Some("Book The Second")]
        );
        assert_eq!(d.chapters(), 4);
        assert_eq!(d.scenes(), 4);
        assert_eq!(count_words(&d.before), 1 + 2 * 3 + 4 * 4);

        // Chapters with next to nothing in them yet are no table of contents.
        let d = txt(
            "Chapter One\n\nShe finds it.\n\nChapter Two\n\nShe loses it.\n\n\
             Chapter One\n\nShe is back.\n\nChapter Two\n\nShe stays.\n",
        );
        assert_eq!(d.chapters(), 4);
        assert_eq!(d.before, "");
    }

    #[test]
    fn a_chapter_has_the_name_that_stands_under_its_number() {
        let d = txt(
            "CHAPTER I.\nThe Door\n\nIt was dark.\n\nChapter Two\nTHE LAMP\n\nShe left.\n\n\
             PROLOGUE\nBefore the Sea\n\nIt rained.\n\n\
             Chapter Three\nShe had it.\n\nIt burned.\n\n\
             Chapter Four: The End\nOf the World\n\nIt was over.\n",
        );
        assert_eq!(
            chapters_of(&d),
            [
                ("Chapter I: The Door", vec!["It was dark."]),
                ("Chapter Two: The Lamp", vec!["She left."]),
                ("Prologue: Before the Sea", vec!["It rained."]),
                ("Chapter Three", vec!["She had it.\n\nIt burned."]),
                (
                    "Chapter Four: The End",
                    vec!["Of the World\n\nIt was over."]
                )
            ]
        );
        // In Word, by its style. The same style elsewhere is a line of words.
        let d = word_with(
            "names",
            &[
                wps("<w:pStyle w:val=\"Heading1\"/>", "Chapter One"),
                wps("<w:pStyle w:val=\"X\"/>", "The Door"),
                wp("It was dark."),
                wps("<w:pStyle w:val=\"X\"/>", "A Letter"),
                wps("<w:pStyle w:val=\"Heading1\"/>", "Chapter Two: The Lamp"),
                wps("<w:pStyle w:val=\"X\"/>", "Midnight"),
                wp("She left."),
            ]
            .concat(),
            &[(
                "word/styles.xml",
                "<w:style w:type=\"paragraph\" w:styleId=\"Heading1\"><w:name w:val=\"heading 1\"/></w:style>\
                 <w:style w:type=\"paragraph\" w:styleId=\"X\"><w:name w:val=\"Chapter Title\"/></w:style>",
            )],
        );
        assert_eq!(
            chapters_of(&d),
            [
                ("Chapter One: The Door", vec!["It was dark.\n\nA Letter"]),
                ("Chapter Two: The Lamp", vec!["Midnight\n\nShe left."])
            ]
        );
        // Or with Shift and Enter between the two.
        let d = word(
            "names-typed",
            &[
                "<w:p><w:r><w:t>Chapter One</w:t><w:br/><w:t>The Door</w:t></w:r></w:p>".into(),
                wp("It was dark."),
                wp("Chapter Two"),
                wp("The Lamp"),
                wp("She left."),
            ]
            .concat(),
        );
        assert_eq!(
            chapters_of(&d),
            [
                ("Chapter One: The Door", vec!["It was dark."]),
                ("Chapter Two", vec!["The Lamp\n\nShe left."])
            ]
        );
    }

    /// A sentence that only starts like a heading is a sentence.
    #[test]
    fn a_sentence_that_starts_with_chapter_or_part_stays_in_the_story() {
        for line in [
            "Part I liked best.",
            "Part one of the plan went well.",
            "Book two of them a room, please.",
            "Act one more time like that, and you go.",
            "Chapter I wrote last, she said.",
            "Chapter nine was a disaster, and she knew it.",
            "Chapter and verse, she had it all!",
            "“Chapter two is the good one,” he said.",
            "Prologue to all that came next was the rain.",
            "Part of it was hers.",
            "Chapter nine, the long one, she had read twice.",
            "Chapter 3 was a disaster.",
        ] {
            let d = txt(&format!(
                "Chapter One\n\nIt was dark.\n\n{line}\n\nChapter Two\n\nShe left."
            ));
            assert_eq!(
                chapters_of(&d),
                [
                    ("Chapter One", vec![&*format!("It was dark.\n\n{line}")]),
                    ("Chapter Two", vec!["She left."])
                ],
                "{line}"
            );
        }
        for (line, title) in [
            ("Chapter 3 the door", "Chapter 3 the door"),
            ("CHAPTER THE THIRD.", "Chapter The Third."),
            ("Chapter Three. the door.", "Chapter Three. the door."),
            ("Chapter three.", "Chapter three."),
            ("Chapter III: what she saw.", "Chapter III: what she saw."),
            ("Chapter 3 - what she saw!", "Chapter 3 - what she saw!"),
            ("Chapter 3 What she saw.", "Chapter 3 What she saw."),
            ("Prologue: the rain.", "Prologue: the rain."),
            ("Chapter 3. One day later.", "Chapter 3. One day later."),
            (
                "Chapter IX, in which she falls.",
                "Chapter IX, in which she falls.",
            ),
        ] {
            let d = txt(&format!(
                "Chapter One\n\nIt was dark.\n\n{line}\n\nShe left."
            ));
            assert_eq!(
                chapters_of(&d),
                [
                    ("Chapter One", vec!["It was dark."]),
                    (title, vec!["She left."])
                ],
                "{line}"
            );
        }
    }

    /// A Word file of anything, in any order, that is made up as it goes.
    #[derive(Default)]
    struct Paper {
        words: usize,
        ids: usize,
        footnotes: String,
        comments: String,
        /// The words of the paragraph before, when its end is deleted.
        joined: Vec<(usize, bool)>,
    }

    impl Paper {
        /// The next one to three words, each of them in the file once.
        fn some(&mut self, d: &mut crate::dice::Dice, into: &mut Vec<usize>) -> String {
            let words: Vec<String> = (0..1 + d.below(3))
                .map(|_| {
                    self.words += 1;
                    into.push(self.words);
                    let (before, after) = *d.pick(&[
                        ("", ""),
                        ("", ""),
                        ("“", "”"),
                        ("", ","),
                        ("*", "*"),
                        ("", "."),
                        ("**", ""),
                    ]);
                    format!("{before}w{}w{after}", self.words)
                })
                .collect();
            words.join(d.pick(&[" ", " ", "-"]))
        }

        fn run(&mut self, d: &mut crate::dice::Dice, into: &mut Vec<usize>) -> String {
            let look = d.pick(&[
                "",
                "",
                "<w:i/>",
                "<w:b/>",
                "<w:i/><w:b/>",
                "<w:u w:val='single'/>",
            ]);
            let between = "<w:br/><w:t> </w:t>|<w:t> </w:t>|<w:tab/>|<w:noBreakHyphen/>|<w:cr/>|<w:t xml:space='preserve'> </w:t><w:br w:type='page'/>";
            let between: Vec<&str> = between.split('|').collect();
            format!(
                "<w:r><w:rPr>{look}</w:rPr><w:t xml:space='preserve'>{}</w:t>{}</w:r>",
                self.some(d, into),
                d.pick(&between)
            )
        }

        fn paragraph(
            &mut self,
            d: &mut crate::dice::Dice,
            deep: usize,
            want: &mut Vec<usize>,
        ) -> String {
            let style = *d.pick(&["", "", "", "", "Heading1", "Heading2", "Title", "Quote"]);
            let mut line = std::mem::take(&mut self.joined);
            let mut after: Vec<usize> = Vec::new();
            let mut boxed: Vec<usize> = Vec::new();
            let mut inside = String::new();
            for _ in 0..d.below(6) {
                let mut here = Vec::new();
                match d.below(16) {
                    0 => inside.push_str("<w:del><w:r><w:delText>gone</w:delText></w:r></w:del>"),
                    1 => inside.push_str("<w:moveFrom><w:r><w:t>gone</w:t></w:r></w:moveFrom>"),
                    2 => inside.push_str("<w:r><w:instrText>gone</w:instrText></w:r>"),
                    3 => {
                        self.ids += 1;
                        let note = self.some(d, &mut after);
                        self.footnotes.push_str(&format!(
                            "<w:footnote w:id='{}'><w:p><w:r><w:footnoteRef/><w:t>{note}</w:t></w:r></w:p></w:footnote>",
                            self.ids
                        ));
                        inside.push_str(&format!(
                            "<w:r><w:footnoteReference w:id='{}'/></w:r>",
                            self.ids
                        ));
                    }
                    4 => {
                        self.ids += 1;
                        let note = self.some(d, &mut here);
                        self.comments.push_str(&format!(
                            "<w:comment w:id='{}' w:author='Bo'><w:p><w:r><w:t>{note}</w:t></w:r></w:p></w:comment>",
                            self.ids
                        ));
                        inside.push_str(&format!(
                            "<w:r><w:commentReference w:id='{}'/></w:r>",
                            self.ids
                        ));
                        line.extend(here.drain(..).map(|w| (w, true)));
                    }
                    5 if deep < 3 => {
                        // In the file twice, for new and for old programs.
                        let around = std::mem::take(&mut self.joined);
                        let text = self.blocks(d, deep + 1, &mut boxed);
                        boxed.extend(self.joined.drain(..).map(|w| w.0));
                        self.joined = around;
                        inside.push_str(&format!("<w:r><mc:AlternateContent><mc:Choice><w:drawing><w:txbxContent>{text}</w:txbxContent></w:drawing></mc:Choice><mc:Fallback><w:pict><w:txbxContent>{text}</w:txbxContent></w:pict></mc:Fallback></mc:AlternateContent></w:r>"));
                    }
                    kind => {
                        let run = self.run(d, &mut here);
                        inside.push_str(&match kind {
                            6 => format!("<w:ins>{run}</w:ins>"),
                            7 => format!("<w:moveTo>{run}</w:moveTo>"),
                            8 => format!("<w:hyperlink>{run}</w:hyperlink>"),
                            9 => format!(
                                "<w:sdt><w:sdtPr/><w:sdtContent>{run}</w:sdtContent></w:sdt>"
                            ),
                            10 => format!("<w:smartTag>{run}</w:smartTag>"),
                            _ => run,
                        });
                    }
                }
                line.extend(here.into_iter().map(|w| (w, false)));
            }
            let (big, gone) = (d.often(4), d.often(4));
            let props = format!(
                "{}{}{}{}",
                if big {
                    "<w:framePr w:dropCap='drop'/>"
                } else {
                    ""
                },
                if d.often(5) {
                    "<w:pBdr><w:bottom w:val='single'/></w:pBdr>"
                } else {
                    ""
                },
                if d.often(5) {
                    "<w:numPr><w:numId w:val='1'/></w:numPr>"
                } else {
                    ""
                },
                if gone { "<w:rPr><w:del/></w:rPr>" } else { "" },
            );
            if big || gone {
                want.append(&mut after);
                want.append(&mut boxed);
                self.joined = line;
            } else {
                // A comment on a heading stands after it.
                if ["Heading1", "Heading2", "Title"].contains(&style) {
                    line.sort_by_key(|w| w.1);
                }
                want.extend(line.into_iter().map(|w| w.0));
                want.append(&mut after);
                want.append(&mut boxed);
            }
            format!("<w:p><w:pPr><w:pStyle w:val='{style}'/>{props}</w:pPr>{inside}</w:p>")
        }

        fn blocks(
            &mut self,
            d: &mut crate::dice::Dice,
            deep: usize,
            want: &mut Vec<usize>,
        ) -> String {
            let mut out = String::new();
            for _ in 0..1 + d.below(if deep == 0 { 12 } else { 3 }) {
                let piece = match d.below(14) {
                    0 if deep < 3 => {
                        want.extend(self.joined.drain(..).map(|w| w.0));
                        let mut cells = String::new();
                        for _ in 0..1 + d.below(3) {
                            let cell = self.blocks(d, deep + 1, want);
                            want.extend(self.joined.drain(..).map(|w| w.0));
                            cells.push_str(&format!("<w:tc>{cell}</w:tc>"));
                        }
                        format!("<w:tbl><w:tr>{cells}</w:tr></w:tbl>")
                    }
                    1 if deep < 3 => format!(
                        "<w:sdt><w:sdtContent>{}</w:sdtContent></w:sdt>",
                        self.blocks(d, deep + 1, want)
                    ),
                    2 | 3 if self.joined.is_empty() => wp(d.pick(&[
                        "* * *",
                        "#",
                        "Chapter One",
                        "CHAPTER TWO",
                        "Part Two",
                        "",
                        "❦",
                        "3",
                    ])),
                    _ => self.paragraph(d, deep, want),
                };
                out.push_str(&piece);
            }
            out
        }
    }

    #[test]
    fn any_word_file_comes_in_with_every_word_once_and_in_order() {
        crate::dice::many(3_000, |seed, d| {
            let mut paper = Paper::default();
            let mut want = Vec::new();
            let mut body = paper.blocks(d, 0, &mut want);
            want.extend(paper.joined.drain(..).map(|w| w.0));
            body.push_str(&wp(&paper.some(d, &mut want)));
            let others = [
                ("word/footnotes.xml", paper.footnotes.as_str()),
                ("word/comments.xml", paper.comments.as_str()),
            ];
            let draft = word_with(&format!("any-{seed}"), &body, &others);
            let (title, inside) = marks_in(&draft);
            let expected: Vec<usize> = (want.iter().copied())
                .filter(|w| !title.contains(w))
                .collect();
            let all = format!(
                "{}\n\n{}\n\n{}",
                draft.title,
                draft.before,
                all_text(&draft)
            );
            assert!(
                inside == expected && !all.contains("gone"),
                "seed {seed}\n{body}\n----\ntitle {title:?}\nis   {inside:?}\nwant {expected:?}\n{all}"
            );
        });
    }

    #[test]
    fn a_scene_break_with_a_comment_or_a_style_is_still_one() {
        let d = word_with(
            "break-with-more",
            &[
                wp("One."),
                format!(
                    "<w:p>{}<w:r><w:commentReference w:id='1'/></w:r></w:p>",
                    wr("", "* * *")
                ),
                wp("Two."),
                wps("<w:pStyle w:val='Heading3'/>", "***"),
                wp("Three."),
                wps("<w:pStyle w:val='Title'/>", "#"),
                wp("Four."),
            ]
            .concat(),
            &[(
                "word/comments.xml",
                "<w:comment w:id='1' w:author='Bo'><w:p><w:r><w:t>Here?</w:t></w:r></w:p></w:comment>",
            )],
        );
        assert_eq!(
            chapters_of(&d),
            [(
                "Chapter One",
                vec!["One.", "%% Bo: Here? %%\n\nTwo.", "Three.", "Four."]
            )]
        );
        let d = md("One.\n\n## \\*\\*\\*\n\nTwo.\n\n### * * *\n\nThree.");
        assert_eq!(
            chapters_of(&d),
            [("Chapter One", vec!["One.", "Two.", "Three."])]
        );
    }

    const WRAPPED: &str = "\
She had read the letter so often that the paper was as soft as cloth, and
she knew each word before her eyes came to the place where it stood:
> Dear Mara, I have not much time, and the boat will not wait for me. The
> lamp that you left on the stair is still there, and I have not put out
> the light.
>
> Come home before the ice does. Bring the key with you, and bring Tom as
> well, if he will come.

She folded it along the old lines and put it back in the tin with the rest
of them, where the mice could not get at it.
";

    #[test]
    fn a_letter_in_a_hard_wrapped_draft_loses_no_line_and_no_sign_stays_in_it() {
        for d in [md(WRAPPED), txt(WRAPPED)] {
            assert_eq!(
                all_text(&d),
                "She had read the letter so often that the paper was as soft as cloth, and she knew each word before her eyes came to the place where it stood:\n\
                > Dear Mara, I have not much time, and the boat will not wait for me. The lamp that you left on the stair is still there, and I have not put out the light.\n\
                >\n\
                > Come home before the ice does. Bring the key with you, and bring Tom as well, if he will come.\n\
                \n\
                She folded it along the old lines and put it back in the tin with the rest of them, where the mice could not get at it."
            );
        }
        // The first line has the sign, and the rest of the paragraph has none.
        let lazy = WRAPPED.replace("> lamp that", "lamp that");
        assert_eq!(all_text(&md(&lazy)), all_text(&md(WRAPPED)));
        let twice = WRAPPED.replace("\n> ", "\n> > ").replace("\n>\n", "\n>>\n");
        assert_eq!(all_text(&md(&twice)), all_text(&md(WRAPPED)));
    }

    #[test]
    fn a_quoted_line_with_a_backslash_in_it_stays_a_quote() {
        let d = md("She read.\n\n> Come home\\!\n> > Tom \\- your Tom\n> \\> no quote\n");
        assert_eq!(
            all_text(&d),
            "She read.\n\n> Come home!\n> > Tom - your Tom\n> \\> no quote"
        );
    }

    #[test]
    fn a_line_that_markdown_breaks_on_purpose_stays_a_line() {
        let text = "\
Nobody had sung it since the winter that the harbour froze from wall to wall,
and Mara had to look for the words, one after the other, like dropped pins in
the dark. Her mother had known every verse of it, and so had her mother before
her, and between the two of them they had sung it to half of the children who
were born on that side of the water, in the years when there were children on
that side of the water, and when somebody still lit the lamp above the door at
six, and carried the news down to the boats, and carried the bread up again.

> The lamp is low,  
> the tide is high,\\
> and no one on the stair
> replies.

The board above the door had been painted by somebody who did not like guests:\\
KEEP OUT  
and under that, in chalk and in a much smaller hand, somebody had added please.
";
        assert_eq!(
            all_text(&md(text)),
            "Nobody had sung it since the winter that the harbour froze from wall to wall, and Mara had to look for the words, one after the other, like dropped pins in the dark. Her mother had known every verse of it, and so had her mother before her, and between the two of them they had sung it to half of the children who were born on that side of the water, in the years when there were children on that side of the water, and when somebody still lit the lamp above the door at six, and carried the news down to the boats, and carried the bread up again.\n\n\
            > The lamp is low,\n\
            > the tide is high,\n\
            > and no one on the stair replies.\n\n\
            The board above the door had been painted by somebody who did not like guests:\n\
            KEEP OUT\n\
            and under that, in chalk and in a much smaller hand, somebody had added please."
        );
        // In plain text the signs are only what they are.
        let plain = all_text(&txt(text));
        assert!(plain.contains("the tide is high,\\ and no one"), "{plain}");
    }

    /// The styles of a word processor that speaks German: only the names of
    /// its own styles are the same everywhere.
    const QUOTE_STYLES: &str = "<w:style w:type='paragraph' w:default='1' w:styleId='plain'><w:name w:val='Normal'/></w:style>\
        <w:style w:type='paragraph' w:styleId='Zitat'><w:name w:val='Quote'/><w:basedOn w:val='plain'/></w:style>\
        <w:style w:type='paragraph' w:styleId='lied'><w:name w:val='Lied'/><w:basedOn w:val='Zitat'/></w:style>\
        <w:style w:type='paragraph' w:styleId='vers'><w:name w:val='Verse'/><w:basedOn w:val='plain'/></w:style>";

    /// Paragraphs of a Word file in the style `id`: one for each line.
    fn styled(id: &str, lines: &[&str]) -> String {
        let props = format!("<w:pStyle w:val='{id}'/>");
        lines.iter().map(|l| wps(&props, l)).collect()
    }

    #[test]
    fn a_quote_in_a_word_draft_comes_in_as_a_quote() {
        let verses = ["The lamp is low,", "the tide is high.", "", "Nobody comes."];
        for id in ["Zitat", "lied", "vers"] {
            let body = format!(
                "{}{}{}{}{}",
                wp("She read it out."),
                styled(id, &verses),
                wp("Then she put it away."),
                styled(id, &["Come home."]),
                ["That was all.", "It rained.", "She slept."]
                    .map(wp)
                    .concat(),
            );
            let d = word_with(
                &format!("quote-{id}"),
                &body,
                &[("word/styles.xml", QUOTE_STYLES)],
            );
            assert_eq!(
                all_text(&d),
                "She read it out.\n\n\
                > The lamp is low,\n\
                > the tide is high.\n\n\
                > Nobody comes.\n\n\
                Then she put it away.\n\n\
                > Come home.\n\n\
                That was all.\n\n\
                It rained.\n\n\
                She slept."
            );
        }
        // A file with no list of styles: their ids are all there is.
        let body = wp("She read.")
            + &styled("Quote", &verses)
            + &["Then she slept.", "It rained."].map(wp).concat();
        let d = word_with("quote-no-styles", &body, &[]);
        assert_eq!(
            all_text(&d),
            "She read.\n\n> The lamp is low,\n> the tide is high.\n\n> Nobody comes.\n\nThen she slept.\n\nIt rained."
        );
    }

    #[test]
    fn the_lines_of_a_quoted_paragraph_stay_together_and_two_of_them_apart() {
        let verse = |a: &str, b: &str| {
            format!(
                "<w:p><w:pPr><w:pStyle w:val='Zitat'/></w:pPr><w:r><w:t>{a}</w:t><w:br/><w:t>{b}</w:t></w:r></w:p>"
            )
        };
        let body = [
            wp("She sang."),
            verse("The lamp is low,", "the tide is high."),
            verse("Nobody comes,", "and nobody goes."),
            wp("It was late. She sat down on the stair and she waited."),
        ];
        let styles = [("word/styles.xml", QUOTE_STYLES)];
        let d = word_with("quote-verses", &body.concat(), &styles);
        assert_eq!(
            all_text(&d),
            "She sang.\n\n\
            > The lamp is low,\n> the tide is high.\n\n\
            > Nobody comes,\n> and nobody goes.\n\n\
            It was late. She sat down on the stair and she waited."
        );
    }

    #[test]
    fn a_style_for_quotes_hides_no_chapter_and_no_break() {
        let styles = [("word/styles.xml", QUOTE_STYLES)];
        let body = [
            wp("Chapter One"),
            wp("One."),
            styled("Zitat", &["***"]),
            wp("Two."),
            styled("Zitat", &["Chapter Two"]),
            wp("Three."),
            wp("Four."),
        ];
        let d = word_with("quote-chapter", &body.concat(), &styles);
        assert_eq!(
            chapters_of(&d),
            [
                ("Chapter One", vec!["One.", "Two."]),
                ("Chapter Two", vec!["Three.\n\nFour."]),
            ]
        );
        // Somebody wrote the whole book in it: then it's how the book looks.
        let body = styled("Zitat", &["One.", "Two.", "Three."]) + &wp("Four.");
        let d = word_with("quote-whole-book", &body, &styles);
        assert_eq!(all_text(&d), "One.\n\nTwo.\n\nThree.\n\nFour.");
    }
}
