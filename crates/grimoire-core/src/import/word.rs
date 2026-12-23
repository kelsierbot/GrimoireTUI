//! Reading a Word file: its paragraphs in order, with the headings, scene
//! breaks, italics, footnotes and comments that are in it.

use super::{Block, decode, is_break, is_heading_line, name_the_heading, named, one_line};
use crate::prose::{Run, typed_marks, written};
use anyhow::{Context, Result, anyhow, bail};
use roxmltree::Document;
use std::collections::HashMap;
use std::io::Read;
use std::path::Path;

type Xml<'a, 'i> = roxmltree::Node<'a, 'i>;
/// Italic, bold.
type Look = [bool; 2];

const WORD: [&str; 2] = [
    "http://schemas.openxmlformats.org/wordprocessingml/2006/main",
    // "Strict Open XML Document", the other kind of .docx Word can save.
    "http://purl.oclc.org/ooxml/wordprocessingml/main",
];

/// The paragraphs of the Word file at `path`.
pub(super) fn blocks(path: &Path) -> Result<Vec<Block>> {
    let mut package = Package::open(path)?;
    let Some((main, xml)) = package.main()? else {
        bail!("{} has no document inside it", path.display());
    };
    let doc = Document::parse(&xml)
        .map_err(|_| anyhow!("{} is damaged, so it can't be read", path.display()))?;
    let parts = package.parts_of(&main);
    let text = |package: &mut Package, kind: &str| {
        let named = parts.get(kind).and_then(|p| package.text(p).ok().flatten());
        let usual = || package.text(&beside(&main, &format!("{kind}.xml"))).ok()?;
        named.or_else(usual).unwrap_or_default()
    };
    // Only the book itself has to be there. Without its styles, or with a
    // footnote gone, all the other words still come in.
    let styles = text(&mut package, "styles");
    let lists = text(&mut package, "numbering");
    let kinds = ["footnotes", "endnotes", "comments"].map(|kind| text(&mut package, kind));
    let [footnotes, endnotes, comments] = kinds.each_ref().map(|xml| Document::parse(xml).ok());
    let mut reader = Reader {
        styles: Document::parse(&styles).map_or_else(|_| Styles::default(), |d| Styles::read(&d)),
        lists: Document::parse(&lists).map_or_else(|_| HashMap::new(), |d| read_lists(&d)),
        footnotes: by_id(footnotes.as_ref(), "footnote"),
        endnotes: by_id(endnotes.as_ref(), "endnote"),
        comments: by_id(comments.as_ref(), "comment"),
        counted: HashMap::new(),
        noted: [0; 2],
        carried: Vec::new(),
        quotes: false,
        quoted: None,
        out: Vec::new(),
    };
    reader.quotes = reader.styles.quote_some_of(&doc);
    reader.blocks(doc.root_element());
    reader.finish_paragraph(None, false, Found::default());
    if reader.out.is_empty() && doc.descendants().any(|n| word(n) == "altChunk") {
        bail!(
            "its words are in a form that only Word can read. Open it in Word, save it there, and bring it in again"
        );
    }
    Ok(reader.out)
}

// ---- The package ----------------------------------------------------------

/// No book has this much in one file. A broken zip can say it has.
const MOST: u64 = 1 << 29;

/// A .docx is a zip with files in it that point at each other.
struct Package {
    zip: zip::ZipArchive<std::fs::File>,
    /// The name of each file, as it is looked for and as it is.
    names: HashMap<String, String>,
}

/// Some programs write `Word\Document.xml`.
fn looked_for(name: &str) -> String {
    name.replace('\\', "/")
        .trim_start_matches('/')
        .to_lowercase()
}

/// The path of `target`, as the file `from` in the package says it.
fn beside(from: &str, target: &str) -> String {
    let mut path: Vec<&str> = match target.starts_with('/') {
        true => Vec::new(),
        false => from.split('/').rev().skip(1).collect(),
    };
    path.reverse();
    for piece in target.split('/') {
        match piece {
            "" | "." => {}
            ".." => {
                path.pop();
            }
            _ => path.push(piece),
        }
    }
    path.join("/")
}

impl Package {
    fn open(path: &Path) -> Result<Package> {
        let mut file =
            std::fs::File::open(path).with_context(|| format!("opening {}", path.display()))?;
        let mut start = [0; 4];
        let old = file.read(&mut start).is_ok() && start == [0xd0, 0xcf, 0x11, 0xe0];
        let name = path.display();
        if old {
            bail!(
                "{name} is an old Word file, or one with a password. Open it in Word, save it as a new .docx without a password, and bring that in"
            );
        }
        let zip = zip::ZipArchive::new(file)
            .map_err(|_| anyhow!("{name} isn't a Word file Grimoire can open"))?;
        let names = zip
            .file_names()
            .map(|n| (looked_for(n), n.to_string()))
            .collect();
        Ok(Package { zip, names })
    }

    fn text(&mut self, name: &str) -> Result<Option<String>> {
        let Some(name) = self.names.get(&looked_for(name)) else {
            return Ok(None);
        };
        let mut raw = Vec::new();
        self.zip
            .by_name(name)
            .and_then(|file| Ok(file.take(MOST).read_to_end(&mut raw)?))
            .map_err(|_| anyhow!("this Word file is damaged, so it can't be read"))?;
        Ok(Some(decode(&raw)))
    }

    /// The file with the book in it: its name and its words.
    fn main(&mut self) -> Result<Option<(String, String)>> {
        let named = self.parts_of("").remove("officeDocument");
        for name in named.into_iter().chain(["word/document.xml".into()]) {
            if let Some(xml) = self.text(&name)? {
                return Ok(Some((name, xml)));
            }
        }
        Ok(None)
    }

    /// The files that `name` points at, by their kind: "styles".
    fn parts_of(&mut self, name: &str) -> HashMap<String, String> {
        let file = name.rsplit('/').next().unwrap_or_default();
        let list = beside(name, &format!("_rels/{file}.rels"));
        let xml = self.text(&list).ok().flatten().unwrap_or_default();
        let Ok(doc) = Document::parse(&xml) else {
            return HashMap::new();
        };
        doc.root_element()
            .children()
            .filter(|r| r.attribute("TargetMode") != Some("External"))
            .filter_map(|r| {
                let kind = r.attribute("Type")?.rsplit('/').next()?;
                Some((kind.to_string(), beside(name, r.attribute("Target")?)))
            })
            .collect()
    }
}

// ---- Words for its XML ----------------------------------------------------

/// The name of an element of Word's own, or "" for one of another kind.
fn word<'a>(n: Xml<'a, '_>) -> &'a str {
    match n.tag_name().namespace() {
        Some(space) if WORD.contains(&space) => n.tag_name().name(),
        _ => "",
    }
}

fn child<'a, 'i>(n: Xml<'a, 'i>, name: &str) -> Option<Xml<'a, 'i>> {
    n.children().find(|c| word(*c) == name)
}

fn attr<'a>(n: Xml<'a, '_>, name: &str) -> Option<&'a str> {
    n.attributes()
        .find(|a| a.name() == name && a.namespace().is_none_or(|space| WORD.contains(&space)))
        .map(|a| a.value())
}

/// What the child `name` says: `<w:pStyle w:val="Heading1"/>`.
fn val<'a>(n: Xml<'a, '_>, name: &str) -> Option<&'a str> {
    attr(child(n, name)?, "val")
}

fn number<T: std::str::FromStr>(n: Xml, name: &str) -> Option<T> {
    val(n, name)?.trim().parse().ok()
}

/// Whether `<w:i/>` and its like are on, off or not there.
fn switch(props: Option<Xml>, name: &str) -> Option<bool> {
    let n = child(props?, name)?;
    Some(!matches!(
        attr(n, "val"),
        Some("0" | "false" | "off" | "none")
    ))
}

fn by_id<'a, 'i>(doc: Option<&'a Document<'i>>, name: &str) -> HashMap<&'a str, Xml<'a, 'i>> {
    doc.into_iter()
        .flat_map(|d| d.descendants())
        .filter(|n| word(*n) == name)
        .filter_map(|n| Some((attr(n, "id")?, n)))
        .collect()
}

// ---- Styles and lists -----------------------------------------------------

#[derive(Default)]
struct Style {
    /// Word translates a style's id, but never its name: "heading 1".
    name: String,
    based_on: Option<String>,
    outline: Option<u8>,
    look: [Option<bool>; 2],
    list: ListRef,
}

/// The list that numbers a paragraph, and its level in it.
#[derive(Default, Clone)]
struct ListRef {
    id: Option<String>,
    level: Option<u8>,
}

impl ListRef {
    fn read(props: Option<Xml>) -> ListRef {
        let list = props.and_then(|p| child(p, "numPr"));
        ListRef {
            id: list.and_then(|n| val(n, "numId")).map(String::from),
            level: list.and_then(|n| number(n, "ilvl")),
        }
    }
}

#[derive(Default)]
struct Styles {
    by_id: HashMap<String, Style>,
    /// The style of a paragraph that names none. How it looks is how the
    /// whole book looks, so it is no sign of anything.
    usual: String,
}

impl Styles {
    fn read(doc: &Document) -> Styles {
        let mut out = Styles::default();
        for s in doc.descendants().filter(|n| word(*n) == "style") {
            let Some(id) = attr(s, "styleId") else {
                continue;
            };
            let kind = attr(s, "type").unwrap_or("paragraph");
            if kind == "paragraph" && matches!(attr(s, "default"), Some("1" | "true" | "on")) {
                out.usual = id.to_string();
            }
            let name = val(s, "name").unwrap_or("").to_lowercase();
            let (props, para) = (child(s, "rPr"), child(s, "pPr"));
            let named = |means: &str| (kind == "character" && name == means).then_some(true);
            let style = Style {
                based_on: val(s, "basedOn").map(String::from),
                outline: para.and_then(|p| number(p, "outlineLvl")),
                look: [
                    switch(props, "i").or(named("emphasis")),
                    switch(props, "b").or(named("strong")),
                ],
                list: ListRef::read(para),
                name,
            };
            out.by_id.insert(id.to_string(), style);
        }
        out
    }

    /// The style `id` and the ones it is based on.
    fn chain<'s>(&'s self, id: &str) -> impl Iterator<Item = (&'s str, &'s Style)> {
        let find = |id: &str| self.by_id.get_key_value(id).map(|(id, s)| (id.as_str(), s));
        std::iter::successors(find(id), move |(_, s)| find(s.based_on.as_deref()?)).take(20)
    }

    /// Whether `id` is a heading, and how deep: 0 is the book's title.
    fn level(&self, id: &str) -> Option<u8> {
        if !self.by_id.contains_key(id) {
            return usual_heading(id);
        }
        for (at, (_, s)) in self.chain(id).enumerate() {
            if s.name == "title" {
                return (at == 0).then_some(0);
            }
            let level = s.name.strip_prefix("heading ");
            if let Some(level) = level.and_then(|n| n.trim().parse().ok()) {
                return Some(level);
            }
            if let Some(outline) = s.outline {
                return (outline < 9).then_some(outline + 1);
            }
        }
        None
    }

    /// Whether `id` is what Grimoire and others call the line with a chapter's
    /// name, under its number.
    fn names_a_chapter(&self, id: &str) -> bool {
        let name = self.by_id.get(id).map_or(id, |s| &s.name);
        name.replace(' ', "").eq_ignore_ascii_case("chaptertitle")
    }

    /// Whether `id` is a style for what stands apart from the story: a letter
    /// that somebody reads, a song.
    fn sets_apart(&self, id: &str) -> bool {
        const WORDS: [&str; 5] = ["verse", "poem", "poetry", "epigraph", "extract"];
        let apart = |name: &str| {
            name.contains("quot")
                || name.replace(' ', "") == "blocktext"
                || name.split_whitespace().any(|w| WORDS.contains(&w))
        };
        if self.by_id.contains_key(id) {
            self.chain(id).any(|(_, s)| apart(&s.name))
        } else {
            apart(&id.to_lowercase())
        }
    }

    /// Whether such a style says anything in this file. One that most of the
    /// book is written in is only how the book looks.
    fn quote_some_of(&self, doc: &Document) -> bool {
        let (mut apart, mut all) = (0, 0);
        for p in doc.descendants().filter(|n| word(*n) == "p") {
            let says = |n: Xml| word(n) == "t" && n.text().is_some_and(|t| !t.trim().is_empty());
            if p.descendants().any(says) {
                let style = child(p, "pPr").and_then(|p| val(p, "pStyle"));
                apart += usize::from(style.is_some_and(|id| self.sets_apart(id)));
                all += 1;
            }
        }
        apart * 2 <= all
    }

    fn look(&self, id: Option<&str>) -> Look {
        [0, 1].map(|kind| {
            self.chain(id.unwrap_or_default())
                .filter(|(id, _)| *id != self.usual)
                .find_map(|(_, s)| s.look[kind])
                .unwrap_or(false)
        })
    }

    fn list(&self, id: Option<&str>) -> ListRef {
        let chain = || self.chain(id.unwrap_or_default()).map(|(_, s)| &s.list);
        ListRef {
            id: chain().find_map(|l| l.id.clone()),
            level: chain().find_map(|l| l.level),
        }
    }
}

/// What Word and web word processors call their headings, for a file with no
/// list of styles.
fn usual_heading(id: &str) -> Option<u8> {
    if id.eq_ignore_ascii_case("title") {
        return Some(0);
    }
    id.strip_prefix("Heading")
        .and_then(|n| n.parse::<u8>().ok())
        .filter(|n| (1..=9).contains(n))
}

/// What a list writes before its paragraphs at one level: "Chapter %1", and
/// the kind of number that takes the place of `%1`.
struct ListLevel {
    /// Lists that count on from each other have this in common.
    counter: String,
    text: String,
    kind: String,
}

fn read_lists(doc: &Document) -> HashMap<(String, u8), ListLevel> {
    let mut out = HashMap::new();
    for list in doc.descendants().filter(|n| word(*n) == "num") {
        let (Some(id), Some(plan)) = (attr(list, "numId"), val(list, "abstractNumId")) else {
            continue;
        };
        let plan_node = doc
            .descendants()
            .find(|n| word(*n) == "abstractNum" && attr(*n, "abstractNumId") == Some(plan));
        for level in plan_node.into_iter().flat_map(|n| n.children()) {
            if word(level) != "lvl" {
                continue;
            }
            let Some(at) = attr(level, "ilvl").and_then(|n| n.parse().ok()) else {
                continue;
            };
            let level = ListLevel {
                counter: plan.to_string(),
                text: val(level, "lvlText").unwrap_or("").to_string(),
                kind: val(level, "numFmt").unwrap_or("decimal").to_string(),
            };
            out.insert((id.to_string(), at), level);
        }
    }
    out
}

/// `n` as a list writes it.
fn counted_as(kind: &str, n: usize) -> String {
    match kind {
        "upperRoman" => crate::export::to_roman(n),
        "cardinalText" => crate::manuscript::numbered("", n).trim().to_string(),
        _ => n.to_string(),
    }
}

// ---- The words ------------------------------------------------------------

/// What stands in a paragraph, in the order it is read.
enum Piece {
    Words(Run),
    /// A new line, or a new page.
    Line,
    /// A line drawn across the page.
    Rule,
    /// An ornament from a font of pictures.
    Ornament,
    Comment(String),
}

/// What was found in a paragraph, and what comes after it.
#[derive(Default)]
struct Found<'a, 'i> {
    pieces: Vec<Piece>,
    /// Whether its style sets it apart from the story.
    apart: bool,
    /// Text boxes that hang on it.
    boxes: Vec<Xml<'a, 'i>>,
    notes: Vec<String>,
}

/// How the words in this place look.
#[derive(Clone, Copy, Default)]
struct Place {
    paragraph: Look,
    here: Look,
    in_a_link: bool,
}

struct Reader<'a, 'i> {
    styles: Styles,
    lists: HashMap<(String, u8), ListLevel>,
    footnotes: HashMap<&'a str, Xml<'a, 'i>>,
    endnotes: HashMap<&'a str, Xml<'a, 'i>>,
    comments: HashMap<&'a str, Xml<'a, 'i>>,
    /// How far each list has counted, level by level.
    counted: HashMap<String, [usize; 9]>,
    /// Footnotes and endnotes so far.
    noted: [usize; 2],
    /// The start of the next paragraph: a big first letter that Word keeps in
    /// a frame of its own, or words whose Enter was deleted.
    carried: Vec<Piece>,
    /// Whether this file's styles for quotes are used for quotes.
    quotes: bool,
    /// Where the next line of a quote would go: `out` had this many blocks
    /// when the last one was read.
    quoted: Option<usize>,
    out: Vec<Block>,
}

impl<'a, 'i> Reader<'a, 'i> {
    /// Read the paragraphs in `n`, in tables and frames too.
    fn blocks(&mut self, n: Xml<'a, 'i>) {
        let mut rest = n.children().filter(|c| c.is_element()).peekable();
        while let Some(c) = rest.next() {
            match word(c) {
                "p" => {
                    let next = rest
                        .peek()
                        .is_some_and(|n| word(*n) == "p" && line_under(*n));
                    self.paragraph(c, !next);
                }
                "del" | "moveFrom" => {}
                "tbl" => {
                    self.finish_paragraph(None, false, Found::default());
                    self.blocks(c);
                }
                "tc" => self.inside(c),
                _ => self.blocks(chosen(c)),
            }
        }
    }

    /// The same for a cell or a text box: its last words don't run on in
    /// the text around it.
    fn inside(&mut self, n: Xml<'a, 'i>) {
        let carried = std::mem::take(&mut self.carried);
        self.blocks(n);
        self.finish_paragraph(None, false, Found::default());
        self.carried = carried;
    }

    fn paragraph(&mut self, p: Xml<'a, 'i>, last_of_its_kind: bool) {
        let props = child(p, "pPr");
        let style = props.and_then(|p| val(p, "pStyle"));
        let look = self.styles.look(style);
        let mut found = Found {
            apart: self.quotes && style.is_some_and(|id| self.styles.sets_apart(id)),
            ..Found::default()
        };
        let place = Place {
            paragraph: look,
            here: look,
            in_a_link: false,
        };
        self.words(p, place, &mut found);

        let mark = props.and_then(|p| child(p, "rPr"));
        let joined = ["del", "moveFrom"].map(|gone| mark.and_then(|m| child(m, gone)));
        let big_letter = props
            .and_then(|p| child(p, "framePr"))
            .and_then(|f| attr(f, "dropCap"))
            .is_some_and(|kind| kind != "none");
        if big_letter || joined.iter().any(Option::is_some) {
            self.carried.append(&mut found.pieces);
            if found.boxes.is_empty() && found.notes.is_empty() {
                return;
            }
            let pieces = std::mem::take(&mut self.carried);
            self.finish_paragraph(None, false, found);
            self.carried = pieces;
            return;
        }

        let level = match props.and_then(|p| number::<u8>(p, "outlineLvl")) {
            Some(outline) => (outline < 9).then_some(outline + 1),
            None => style.and_then(|id| self.styles.level(id)),
        };
        let heading = level.map(|level| {
            let own = ListRef::read(props);
            let styled = self.styles.list(style);
            let list = own.id.or(styled.id).filter(|id| id != "0");
            let at = own
                .level
                .or(styled.level)
                .unwrap_or(level.saturating_sub(1));
            (level, list.map(|id| self.count(id, at)))
        });
        let before = self.out.len();
        self.finish_paragraph(heading, last_of_its_kind && line_under(p), found);
        if style.is_some_and(|id| self.styles.names_a_chapter(id)) {
            self.name_the_chapter(before);
        }
    }

    /// The one line that was read since `before` is the name of the chapter
    /// whose number stands right above it.
    fn name_the_chapter(&mut self, before: usize) {
        if let Some((Block::Heading(_, number), [Block::Para(name)])) =
            (self.out.split_at_mut_checked(before))
                .and_then(|(above, new)| Some((above.last_mut()?, new)))
            && let Some(whole) = one_line(name).and_then(|name| named(number, &name))
        {
            *number = whole;
            self.out.truncate(before);
        }
    }

    /// The next number of the list `id` at its level `at`, as Word writes it
    /// before the paragraph: "Chapter 3".
    fn count(&mut self, id: String, at: u8) -> String {
        let at = at.min(8);
        let level = |at: u8| self.lists.get(&(id.clone(), at));
        let counter = level(at).map_or(&id, |l| &l.counter).clone();
        let counts = self.counted.entry(counter).or_default();
        counts[at as usize] += 1;
        counts[at as usize + 1..].fill(0);
        let Some(this) = self.lists.get(&(id.clone(), at)) else {
            return counts[at as usize].to_string();
        };
        let mut text = this.text.clone();
        for k in 0..=at {
            let kind = self.lists.get(&(id.clone(), k)).map_or("", |l| &l.kind);
            let n = counts[k as usize].max(1);
            text = text.replace(&format!("%{}", k + 1), &counted_as(kind, n));
        }
        text.trim().trim_end_matches([':', '.', ')']).to_string()
    }

    /// Put a paragraph that was read in the draft. `heading` is its level and
    /// what a list writes before it; `ruled` says that a line is drawn under
    /// it.
    fn finish_paragraph(
        &mut self,
        heading: Option<(u8, Option<String>)>,
        ruled: bool,
        found: Found<'a, 'i>,
    ) {
        let mut pieces = std::mem::take(&mut self.carried);
        pieces.extend(found.pieces);
        let before = self.out.len();
        let under_a_quote = self.quoted.take() == Some(before);
        match heading {
            Some((level, number)) => self.heading(level, number, pieces),
            None => {
                if ruled {
                    pieces.push(Piece::Rule);
                }
                self.lines(pieces);
                if found.apart {
                    self.quote(before, under_a_quote);
                }
            }
        }
        for note in found.notes {
            self.out.push(Block::Para(note));
        }
        for text in found.boxes {
            self.inside(text);
        }
    }

    fn heading(&mut self, level: u8, number: Option<String>, pieces: Vec<Piece>) {
        let mut text = String::new();
        let mut ruled = false;
        let mut comments = Vec::new();
        for piece in pieces {
            match piece {
                Piece::Words(run) => text.push_str(&run.text),
                // "Chapter One" and "The Door" on two lines of one heading.
                Piece::Line if !text.trim().is_empty() => {
                    let end = text.trim_end().len();
                    text.truncate(end);
                    let sign = text.ends_with(|c: char| !c.is_alphanumeric());
                    text.push_str(if sign { " " } else { ": " });
                }
                Piece::Line | Piece::Ornament => {}
                Piece::Rule => ruled = true,
                Piece::Comment(note) => comments.push(note),
            }
        }
        let words = text.trim().trim_end_matches(':').trim_end();
        let text = match number {
            _ if !words.is_empty() => words.split_whitespace().collect::<Vec<_>>().join(" "),
            Some(number) => number,
            None => String::new(),
        };
        if !text.is_empty() {
            self.out.push(match level {
                0 => Block::Title(text),
                _ => Block::Heading(level, text),
            });
        } else if ruled {
            self.out.push(Block::Break);
        }
        self.out.extend(comments.into_iter().map(Block::Para));
    }

    /// The lines of a paragraph. In a scene each of them is a paragraph, so
    /// each has its own marks, and one that is a scene break or a chapter
    /// stands alone.
    fn lines(&mut self, pieces: Vec<Piece>) {
        let several = pieces.iter().any(|p| matches!(p, Piece::Line));
        let before = self.out.len();
        let mut para: Vec<String> = Vec::new();
        let mut line: Vec<Piece> = Vec::new();
        for piece in pieces.into_iter().chain([Piece::Line]) {
            if !matches!(piece, Piece::Line | Piece::Rule) {
                line.push(piece);
                continue;
            }
            let read = Line::of(std::mem::take(&mut line));
            let alone = read.is_break || (is_heading_line(&read.words) && (several || read.noted));
            if alone || read.text.is_empty() {
                self.push(&mut para);
            }
            match read {
                Line {
                    is_break: true,
                    comments,
                    ..
                } => {
                    self.out.push(Block::Break);
                    self.out.extend(comments.into_iter().map(Block::Para));
                }
                read if alone => {
                    self.out.push(Block::Para(read.marked));
                    self.out.extend(read.comments.into_iter().map(Block::Para));
                }
                read if !read.text.is_empty() => para.push(read.text),
                _ => {}
            }
            if matches!(piece, Piece::Rule) {
                self.push(&mut para);
                self.out.push(Block::Break);
            }
        }
        if self.out.len() == before + 1 {
            name_the_heading(&mut self.out, &mut para);
        }
        self.push(&mut para);
    }

    /// What was read since `before` is a quote, or one line of it: a song has
    /// a paragraph for each line, and an empty one between two verses.
    fn quote(&mut self, before: usize, goes_on: bool) {
        for block in &mut self.out[before..] {
            if let Block::Para(text) = block
                && !one_line(text).is_some_and(|t| is_heading_line(&t))
            {
                *text = format!("> {}", text.replace('\n', "\n> "));
            }
        }
        // A paragraph with more lines is a verse of its own.
        let (read, new) = self.out.split_at_mut(before);
        let [Block::Para(line)] = new else { return };
        if !line.starts_with("> ") || line.contains('\n') {
            return;
        }
        if let Some(Block::Para(above)) = read.last_mut()
            && goes_on
            && above.starts_with("> ")
        {
            above.push('\n');
            above.push_str(line);
            self.out.truncate(before);
        }
        self.quoted = Some(self.out.len());
    }

    fn push(&mut self, para: &mut Vec<String>) {
        if !para.is_empty() {
            self.out.push(Block::Para(para.join("\n")));
            para.clear();
        }
    }

    /// Everything that is read in `n`, a paragraph or a piece of one.
    fn words(&mut self, n: Xml<'a, 'i>, place: Place, found: &mut Found<'a, 'i>) {
        let say = |found: &mut Found, text: &str| {
            found.pieces.push(Piece::Words(Run {
                text: text.to_string(),
                italic: place.here[0],
                bold: place.here[1],
            }));
        };
        for c in n.children().filter(|c| c.is_element()) {
            match word(c) {
                // Words that tracked changes deleted, or moved elsewhere.
                "del" | "moveFrom" => {}
                "pPr" | "rPr" | "sdtPr" | "instrText" | "delText" => {}
                "r" => {
                    let here = self.look_of(c, place);
                    self.words(c, Place { here, ..place }, found);
                }
                "hyperlink" => {
                    let in_a_link = true;
                    self.words(c, Place { in_a_link, ..place }, found);
                }
                "t" => {
                    let text = c.text().unwrap_or("").replace(['\n', '\r', '\t'], " ");
                    // Letters of a font of pictures.
                    let picture = |c: char| ('\u{f000}'..='\u{f0ff}').contains(&c);
                    if text.contains(picture) {
                        found.pieces.push(Piece::Ornament);
                    }
                    say(found, &text.replace(picture, ""));
                }
                "tab" | "ptab" => say(found, " "),
                "br" | "cr" => found.pieces.push(Piece::Line),
                "noBreakHyphen" => say(found, "-"),
                "sym" => match attr(c, "char").and_then(sign) {
                    Some(sign) => say(found, sign),
                    None => found.pieces.push(Piece::Ornament),
                },
                // How a word is said, in small letters above it.
                "ruby" => {
                    let part = |name: &str| child(c, name);
                    if let Some(base) = part("rubyBase") {
                        self.words(base, place, found);
                    }
                    if let Some(above) = part("rt") {
                        say(found, "(");
                        self.words(above, place, found);
                        say(found, ")");
                    }
                }
                "footnoteReference" => self.note(0, c, found),
                "endnoteReference" => self.note(1, c, found),
                "commentReference" => self.comment(c, found),
                "txbxContent" => found.boxes.push(c),
                "" if c.tag_name().name() == "t" && is_math(c) => {
                    say(found, c.text().unwrap_or(""));
                }
                "" if c.tag_name().name() == "rect" && is_rule(c) => {
                    found.pieces.push(Piece::Rule);
                }
                _ => self.words(chosen(c), place, found),
            }
        }
    }

    fn look_of(&self, run: Xml, place: Place) -> Look {
        let props = child(run, "rPr");
        let style = self.styles.look(props.and_then(|p| val(p, "rStyle")));
        // Italics in a letter that is all in italics stand upright.
        let look = |kind: usize, name: &str| {
            switch(props, name).unwrap_or(place.paragraph[kind] != style[kind])
        };
        // A typescript has a line under the words that a book has in italics.
        let underlined = !place.in_a_link && switch(props, "u").unwrap_or(false);
        [look(0, "i") || underlined, look(1, "b")]
    }

    /// The words of a footnote come in as a paragraph after this one.
    fn note(&mut self, kind: usize, at: Xml, found: &mut Found) {
        self.noted[kind] += 1;
        let (name, notes) = match kind {
            0 => ("footnote", &mut self.footnotes),
            _ => ("endnote", &mut self.endnotes),
        };
        let words = attr(at, "id").and_then(|id| notes.remove(id));
        let words = words.map_or(String::new(), |n| self.apart(n).join("\n\n"));
        let note = format!("[{name} {}] {words}", self.noted[kind]);
        found.notes.push(note.trim_end().to_string());
    }

    /// A comment is a note, in the place where it was made.
    fn comment(&mut self, at: Xml, found: &mut Found) {
        let Some(comment) = attr(at, "id").and_then(|id| self.comments.remove(id)) else {
            return;
        };
        let words = self.apart(comment).join(" ").replace('\n', " ");
        if words.trim().is_empty() {
            return;
        }
        let who = attr(comment, "author").unwrap_or("").trim();
        let who = if who.is_empty() { "Comment" } else { who };
        let words = format!("{who}: {words}")
            .replace("%\\%", "%")
            .replace("%%", "%");
        found.pieces.push(Piece::Comment(format!(
            "%% {} %%",
            words.trim().trim_end_matches('%')
        )));
    }

    /// The paragraphs in `n`, which isn't a part of the text around it.
    fn apart(&mut self, n: Xml<'a, 'i>) -> Vec<String> {
        let out = std::mem::take(&mut self.out);
        self.inside(n);
        std::mem::replace(&mut self.out, out)
            .into_iter()
            .filter_map(|b| match b {
                Block::Title(t) | Block::Heading(_, t) | Block::Para(t) => Some(t),
                Block::Break => None,
            })
            .collect()
    }
}

/// One line of a paragraph.
struct Line {
    /// Its words, with no marks.
    words: String,
    /// The same with marks, and without the comments.
    marked: String,
    /// All of it, as it goes in a scene.
    text: String,
    comments: Vec<String>,
    noted: bool,
    is_break: bool,
}

impl Line {
    fn of(pieces: Vec<Piece>) -> Line {
        let mut text = String::new();
        let mut comments = Vec::new();
        let mut ornament = false;
        let mut all: Vec<Run> = Vec::new();
        let mut runs: Vec<Run> = Vec::new();
        for piece in pieces {
            match piece {
                Piece::Words(run) => runs.push(run),
                Piece::Ornament => ornament = true,
                Piece::Comment(note) => {
                    text.push_str(&marked(&runs));
                    all.append(&mut runs);
                    let gap = !text.is_empty() && !text.ends_with(' ');
                    text.push_str(if gap { " " } else { "" });
                    text.push_str(&note);
                    comments.push(note);
                }
                Piece::Line | Piece::Rule => {}
            }
        }
        text.push_str(&marked(&runs));
        all.append(&mut runs);
        let words: String = all.iter().map(|r| r.text.as_str()).collect();
        let words = words.trim().to_string();
        Line {
            is_break: is_break(&words) || (words.is_empty() && ornament),
            marked: marked(&all).trim().to_string(),
            text: text.trim().to_string(),
            noted: !comments.is_empty(),
            words,
            comments,
        }
    }
}

fn marked(runs: &[Run]) -> String {
    written(&typed_marks(runs))
}

/// Of words that a file has twice, for new and for old programs, the first.
fn chosen<'a, 'i>(n: Xml<'a, 'i>) -> Xml<'a, 'i> {
    if !word(n).is_empty() || n.tag_name().name() != "AlternateContent" {
        return n;
    }
    let has_words = |n: &Xml| n.descendants().any(|d| word(d) == "t");
    let kinds = || n.children().filter(|c| c.is_element());
    kinds()
        .find(has_words)
        .or_else(|| kinds().next())
        .unwrap_or(n)
}

/// Word makes a line under the paragraph above of `***` and Enter. One that
/// belongs to a style, or a box, is only how the page looks.
fn line_under(p: Xml) -> bool {
    let Some(borders) = child(p, "pPr").and_then(|p| child(p, "pBdr")) else {
        return false;
    };
    let drawn = |side: &str| switch(Some(borders), side).unwrap_or(false);
    let empty = !p.descendants().any(|n| word(n) == "t");
    (drawn("bottom") || (empty && drawn("top"))) && !drawn("left") && !drawn("right")
}

/// The line across the page that web word processors draw.
fn is_rule(n: Xml) -> bool {
    n.attributes()
        .any(|a| a.name() == "hr" && matches!(a.value(), "t" | "true" | "1"))
}

fn is_math(n: Xml) -> bool {
    n.tag_name()
        .namespace()
        .is_some_and(|s| s.ends_with("/math"))
}

/// The signs that Word makes of what is typed: `:)` and `-->`.
fn sign(code: &str) -> Option<&'static str> {
    Some(match code.to_uppercase().trim_start_matches("F0") {
        "4A" => "☺",
        "4B" => "😐",
        "4C" => "☹",
        "DF" => "←",
        "E0" => "→",
        "E7" => "⇐",
        "E8" => "⇒",
        "F3" => "⇔",
        _ => return None,
    })
}
