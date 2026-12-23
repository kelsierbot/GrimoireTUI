//! Export for readers: what to make, what goes in and how it looks, and then
//! what was written. The boxes behind "How it looks" are in `pages.rs`.

use super::*;
use crate::app::click::Hit;
use crate::text::{count, pad, size, tail, thousands, width};
use grimoire_core::export::{ExportOptions, Scope};
use grimoire_core::export_print::Trim;
use grimoire_core::project::EbookMeta;
use grimoire_core::{export, export_print, made, manuscript, pdf};

const FORMATS: usize = 5;
const PDF: usize = 1;
/// The paperback's row: ←/→ there change its page size.
const PAPERBACK: usize = 2;
const NAMES: [&str; FORMATS] = [
    "Word document",
    "PDF",
    "Paperback",
    "Ebook (EPUB)",
    "Markdown",
];
/// The same five on the Export button.
const MADE: [&str; FORMATS] = ["Word document", "PDF", "paperback", "ebook", "Markdown"];

/// Where a row's note starts: after the mark, the tick and the name.
const NOTE: usize = 24;

/// The rows under the formats and the acts, each by its number.
struct Places {
    how_much: usize,
    look: usize,
    paperback: usize,
    ebook: usize,
    author: usize,
    button: usize,
}

impl Places {
    fn after(acts: usize) -> Self {
        let how_much = FORMATS + acts;
        Places {
            how_much,
            look: how_much + 1,
            paperback: how_much + 2,
            ebook: how_much + 3,
            author: how_much + 4,
            button: how_much + 5,
        }
    }
}

/// How much of the book goes in: all of it, or the sample somebody asked for.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct HowMuch {
    /// 0 is the whole book, and then what [`Self::KINDS`] says.
    kind: usize,
    /// The number or the range typed for it.
    text: String,
    /// It's the usual one, and typing replaces it.
    fresh: bool,
}

impl HowMuch {
    /// The number each kind starts with: the first chapters, chapters from
    /// one to another, the first words.
    const KINDS: [&str; 4] = ["", "3", "1-3", "10000"];
    const CHAPTERS: usize = 1;
    const RANGE: usize = 2;
    const WORDS: usize = 3;

    fn usual(kind: usize) -> Self {
        HowMuch {
            kind,
            text: Self::KINDS[kind].into(),
            fresh: true,
        }
    }

    /// ←/→ go round the kinds, and a number or a range is typed over the one
    /// that's there. False for a key that has nothing to do with it.
    fn press(&mut self, key: Key) -> bool {
        let kinds = Self::KINDS.len();
        match key {
            Key::Right => *self = Self::usual((self.kind + 1) % kinds),
            Key::Left => *self = Self::usual((self.kind + kinds - 1) % kinds),
            // "10,000" is typed the way it's shown.
            Key::Char(',') => {}
            Key::Char('-') if self.kind == Self::WORDS => {}
            // From "the first 2" to "chapters 2-".
            Key::Char('-') if self.kind != Self::RANGE => {
                let from = std::mem::take(&mut self.text);
                *self = if self.fresh || from.is_empty() {
                    Self::usual(Self::RANGE)
                } else {
                    HowMuch {
                        kind: Self::RANGE,
                        text: from + "-",
                        fresh: false,
                    }
                };
            }
            Key::Char(c) if c.is_ascii_digit() || c == '-' => {
                if self.kind == 0 {
                    *self = Self::usual(Self::CHAPTERS);
                }
                if std::mem::take(&mut self.fresh) {
                    self.text.clear();
                }
                if self.text.len() < 9 {
                    self.text.push(c);
                }
            }
            Key::Backspace => {
                self.fresh = false;
                self.text.pop();
            }
            _ => return false,
        }
        true
    }

    /// The words before the number, the number, and the words after it.
    fn words(&self) -> (&'static str, String, &'static str) {
        let one = self.text.trim() == "1";
        match self.kind {
            Self::CHAPTERS if one => ("the first ", self.text.clone(), " chapter"),
            Self::CHAPTERS => ("the first ", self.text.clone(), " chapters"),
            Self::RANGE => ("chapters ", self.text.clone(), ""),
            Self::WORDS => ("the first ", line::in_threes(&self.text), " words"),
            _ => ("the whole book", String::new(), ""),
        }
    }

    fn scope(&self) -> Result<Scope, String> {
        let number = |s: &str| s.trim().parse::<usize>().ok().filter(|&n| n > 0);
        match self.kind {
            Self::CHAPTERS => number(&self.text)
                .map(Scope::first)
                .ok_or_else(|| "how many chapters? type a number".into()),
            Self::RANGE => {
                let (from, to) = self
                    .text
                    .split_once('-')
                    .unwrap_or((&self.text, &self.text));
                match (number(from), number(to)) {
                    (Some(from), Some(to)) if from <= to => Ok(Scope::Chapters { from, to }),
                    _ => Err("which chapters? type them like 1-3".into()),
                }
            }
            Self::WORDS => number(&self.text)
                .map(Scope::Words)
                .ok_or_else(|| "how many words? type a number".into()),
            _ => Ok(Scope::Whole),
        }
    }

    /// "◂ the first 10,000 words ▸", with the caret on the number.
    fn draw(&self, f: &mut Frame, app: &App, at: Rect, (i, on): (usize, bool), t: &Theme) {
        let look = Style::default().fg(if on { t.accent } else { t.text });
        let arrow = Style::default().fg(if on { t.accent } else { t.dim });
        let (before, number, after) = self.words();
        let mut spans = vec![Span::styled("◂ ", arrow), Span::styled(before, look)];
        let after = format!("{after} ▸");
        if on && self.kind > 0 && !self.fresh {
            // The caret stands on the space that follows the number.
            spans.push(Span::styled(number, look));
            spans.push(Span::styled(" ", Style::default().bg(t.accent)));
            spans.push(Span::styled(after.trim_start().to_string(), look));
        } else {
            let picked = crate::ui::chip(t).remove_modifier(Modifier::BOLD);
            spans.push(Span::styled(number, if on { picked } else { look }));
            spans.push(Span::styled(after, look));
        }
        let line = Line::from(spans);
        let w = (line.width() as u16).min(at.width);
        f.render_widget(line, at);
        let arrows = [
            (at.x, KeyCode::Left),
            ((at.x + w).saturating_sub(2), KeyCode::Right),
        ];
        for (x, key) in arrows {
            app.lands(Rect::new(x, at.y, w.min(2), 1), Hit::On(i, key, 1));
        }
    }
}

/// A PDF still to be made, and what to call it.
type PdfJob = (
    &'static str,
    Box<dyn FnOnce() -> anyhow::Result<PathBuf> + Send>,
);

/// How a line about a PDF ends until LibreOffice is done with it.
const BEING_MADE: &str = " is being made by LibreOffice";

impl App {
    pub fn open_export(&mut self) {
        self.flush();
        if self.office.is_none() {
            self.office = Some(pdf::find());
        }
        let parts = export::parts(&self.project)
            .into_iter()
            .map(|(i, title)| (self.project.nodes[i].path.clone(), title, true))
            .collect();
        self.overlay = Overlay::Export {
            formats: [true, false, false, true, false],
            trim: export_print::Layout::from_meta(&self.project.meta.paperback).trim,
            parts,
            sample: HowMuch::default(),
            sel: 0,
            tks: None,
            done: None,
        };
    }

    /// Whether this machine can make a PDF.
    pub fn has_office(&self) -> bool {
        matches!(self.office, Some(Some(_)))
    }

    pub(super) fn on_export_key(&mut self, key: Key) {
        let Overlay::Export {
            formats,
            trim,
            parts,
            sample,
            sel,
            tks,
            done,
        } = &mut self.overlay
        else {
            return;
        };
        if done.is_some() {
            // The files are made: `o` shows them in the computer's own
            // file manager, and the list stays up to read.
            if matches!(key, Key::Char('o' | 'O')) {
                let dir = self.project.root.join("exports");
                self.open_external(&dir.to_string_lossy(), "opening the exports folder");
            } else {
                self.overlay = Overlay::None;
            }
            return;
        }
        let at = Places::after(parts.len());
        // Whatever is changed after the word about TKs has it said again.
        if *sel == at.how_much && sample.press(key) {
            *tks = None;
            return;
        }
        if list_nav(key, sel, at.button + 1, LIST) {
            return;
        }
        match key {
            Key::Esc => self.overlay = Overlay::None,
            Key::Char('x' | 'X') => self.export_pressed(),
            Key::Char('t' | 'T') if tks.is_some() => self.open_marks(),
            Key::Left | Key::Right | Key::Char('h' | 'l') if *sel == PAPERBACK => {
                // Choosing a size is asking for a paperback.
                *trim = match key {
                    Key::Right | Key::Char('l') => trim.next(),
                    _ => trim.prev(),
                };
                formats[PAPERBACK] = true;
                *tks = None;
            }
            Key::Enter if *sel == at.how_much => *sel = at.button,
            Key::Enter | Key::Char(' ') => {
                let opens = |i: usize| (at.look..at.button).contains(&i);
                match *sel {
                    i if i < FORMATS => formats[i] = !formats[i],
                    i if i < at.how_much => parts[i - FORMATS].2 = !parts[i - FORMATS].2,
                    i if opens(i) => {
                        *tks = None;
                        let back = Some(Box::new(self.overlay.clone()));
                        match i {
                            i if i == at.look => self.open_look(back),
                            i if i == at.paperback => self.open_paperback(back),
                            i if i == at.ebook => self.open_ebook(back),
                            _ => self.open_author(back),
                        }
                        return;
                    }
                    i if i == at.button => return self.export_pressed(),
                    _ => return,
                }
                *tks = None;
            }
            _ => {}
        }
    }

    /// The export the box describes, or why it can't run.
    fn export_options(
        &self,
        formats: [bool; FORMATS],
        trim: Trim,
        parts: &[(PathBuf, String, bool)],
        sample: &HowMuch,
    ) -> Result<ExportOptions, String> {
        if !formats.iter().any(|&f| f) {
            return Err("nothing is ticked yet: choose what to make first".into());
        }
        if !parts.is_empty() && !parts.iter().any(|p| p.2) {
            let part = self.project.meta.part_noun();
            return Err(format!("nothing goes in yet: tick at least one {part}"));
        }
        let chosen: Vec<usize> = parts
            .iter()
            .filter(|(_, _, on)| *on)
            .filter_map(|(p, _, _)| self.project.nodes.iter().position(|n| &n.path == p))
            .collect();
        let whole = parts.is_empty() || chosen.len() == parts.len();
        Ok(ExportOptions {
            // A PDF is made from the manuscript, so it comes with one. PDFs
            // are made off the main thread (see `run_export`), not by export.
            docx: formats[0] || formats[PDF],
            pdf: false,
            paperback: formats[PAPERBACK],
            paperback_pdf: false,
            trim: Some(trim),
            epub: formats[3],
            markdown: formats[4],
            parts: if whole { None } else { Some(chosen) },
            scope: sample.scope()?,
        })
    }

    /// Export, or first say what TKs are still in: pressed again, it goes.
    fn export_pressed(&mut self) {
        let Overlay::Export {
            formats,
            trim,
            parts,
            sample,
            tks,
            ..
        } = &self.overlay
        else {
            return;
        };
        let (with_pdf, warned) = (formats[PDF], tks.is_some());
        let opts = match self.export_options(*formats, *trim, parts, sample) {
            Ok(o) => o,
            Err(why) => {
                self.msg = why;
                return;
            }
        };
        self.commit_saves();
        if !warned
            && let Ok(found) = export::tks(&self.project, &opts)
            && !found.is_empty()
        {
            if let Overlay::Export { tks, .. } = &mut self.overlay {
                *tks = Some(found);
            }
            return;
        }
        let lines = self.run_export(&opts, with_pdf);
        if let Overlay::Export { done, .. } = &mut self.overlay {
            *done = Some(lines);
        }
    }

    /// "✓ The-Archive.epub  84 KB"
    fn made(&self, file: &Path) -> String {
        let bytes = std::fs::metadata(file).map(|m| m.len()).unwrap_or(0);
        let name = file.file_name().unwrap_or(file.as_os_str());
        format!("✓ {}  {}", name.to_string_lossy(), size(bytes))
    }

    fn run_export(&mut self, opts: &ExportOptions, with_pdf: bool) -> Vec<String> {
        let done = match export::export(&self.project, opts) {
            Ok(done) => done,
            Err(e) => return vec![format!("couldn't export: {e}")],
        };
        let mut lines: Vec<String> = done.files.iter().map(|f| self.made(f)).collect();
        // One that somebody worked in since the last export stays.
        let mut kept = done.kept.clone();
        let root = self.project.root.clone();
        let mut make_room = |pdf: &Path| kept.extend(made::step_aside(&root, pdf).ok().flatten());
        // The PDFs LibreOffice makes, off the main thread: the manuscript's
        // from its DOCX, the paperback's from its layout.
        let mut jobs: Vec<PdfJob> = Vec::new();
        let office = self.office.clone().flatten();
        if with_pdf {
            let docx = done.files.iter().find(|f| {
                f.extension().is_some_and(|e| e == "docx")
                    && !f.to_string_lossy().ends_with("_Paperback.docx")
            });
            if let (Some(office), Some(docx)) = (office.clone(), docx.cloned()) {
                make_room(&docx.with_extension("pdf"));
                jobs.push(("PDF", Box::new(move || pdf::convert(&office, &docx))));
            }
        }
        if let Some((document, path)) = done.paperback_document.clone()
            && office.is_some()
        {
            make_room(&path);
            jobs.push((
                "paperback PDF",
                Box::new(move || export_print::to_pdf(&document, &path)),
            ));
        }
        if office.is_none() && (with_pdf || done.paperback_document.is_some()) {
            lines.push(
                "couldn't make the PDF: that takes LibreOffice, which isn't on this computer. \
                 It's free, at libreoffice.org."
                    .into(),
            );
        }
        lines.extend(kept.iter().map(|old| made::kept_line(old)));
        lines.extend(done.notes.iter().cloned());
        if !jobs.is_empty() {
            for (label, _) in &jobs {
                lines.push(format!("… the {label}{BEING_MADE}"));
            }
            let (tx, rx) = std::sync::mpsc::channel();
            std::thread::spawn(move || {
                for (label, job) in jobs {
                    let _ = tx.send((label, job().map_err(|e| format!("{e:#}"))));
                }
            });
            self.pdf_job = Some(rx);
        }
        lines.push(String::new());
        // Shunn rounds, which makes a short book "about 100 words".
        let words = match manuscript::rounded_words(done.words) {
            0 => count(done.words, "word"),
            about => format!("about {} words", thousands(about)),
        };
        lines.push(format!(
            "{} · {words} · {}",
            count(done.chapters, "chapter"),
            count(done.pages, "manuscript page"),
        ));
        match done.empty {
            0 => {}
            1 => lines.push("1 empty scene, chapter or part was left out".into()),
            n => lines.push(format!("{n} empty scenes, chapters or parts were left out")),
        }
        match done.tks.len() {
            0 => {}
            1 => lines.push("1 TK is left in the text".into()),
            n => lines.push(format!("{n} TKs are left in the text")),
        }
        self.msg = format!(
            "exported {} to the exports folder",
            count(done.files.len(), "file")
        );
        lines
    }

    /// A PDF finished (or failed) off the main thread: say so, and add it to
    /// the export box if that's still up.
    pub fn tick_pdf(&mut self) {
        let Some(rx) = &self.pdf_job else {
            return;
        };
        let mut said: Vec<(String, String)> = Vec::new();
        let mut finished = false;
        loop {
            let (label, line) = match rx.try_recv() {
                Ok((label, Ok(path))) => {
                    let line = self.made(&path);
                    let rel = path.strip_prefix(&self.project.root).unwrap_or(&path);
                    self.msg = format!("the {label} is ready: {}", rel.display());
                    (label, line)
                }
                Ok((label, Err(why))) => {
                    let line = format!("couldn't make the {label}: {why}");
                    self.msg = line.clone();
                    (label, line)
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => break,
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    finished = true;
                    break;
                }
            };
            said.push((format!("… the {label}{BEING_MADE}"), line));
        }
        if finished {
            self.pdf_job = None;
        }
        if let Overlay::Export {
            done: Some(lines), ..
        } = &mut self.overlay
        {
            for (waiting, line) in said {
                match lines.iter_mut().find(|l| **l == waiting) {
                    Some(slot) => *slot = line,
                    None => lines.insert(0, line),
                }
            }
            if finished {
                // One that never answered (LibreOffice gone): say so.
                for l in lines.iter_mut() {
                    let what = l
                        .strip_prefix("… ")
                        .and_then(|l| l.strip_suffix(BEING_MADE));
                    if let Some(what) = what {
                        *l = format!("couldn't make {what}: LibreOffice stopped");
                    }
                }
            }
        }
    }
}

/// What's filled in of what a shop asks about an ebook.
fn ebook_so_far(e: &EbookMeta) -> String {
    let filled = [
        ("cover", !e.cover.trim().is_empty()),
        ("description", !e.description.trim().is_empty()),
        ("subjects", !e.subjects.is_empty()),
        ("series", !e.series.trim().is_empty()),
        ("publisher", !e.publisher.trim().is_empty()),
        ("ISBN", !e.isbn.trim().is_empty()),
        ("date", !e.published.trim().is_empty()),
        ("rights", !e.rights.trim().is_empty()),
    ];
    let filled: Vec<&str> = filled
        .iter()
        .filter(|(_, on)| *on)
        .map(|(w, _)| *w)
        .collect();
    if filled.is_empty() {
        "the cover, a description, an ISBN".into()
    } else {
        format!("so far: {}", filled.join(", "))
    }
}

pub(super) fn draw_export(f: &mut Frame, app: &App, area: Rect, t: &Theme) {
    let Overlay::Export {
        formats,
        trim,
        parts,
        sample,
        sel,
        tks,
        done,
    } = &app.overlay
    else {
        return;
    };
    if let Some(lines) = done {
        return draw_made(f, app, area, lines, t);
    }
    let sel = *sel;
    let at = Places::after(parts.len());
    let (dim, warn) = (Style::default().fg(t.dim), Style::default().fg(t.warn));
    let (office, meta) = (app.has_office(), &app.project.meta);

    // The mark, the tick if it has one, the name, and a word about it.
    let row = |i: usize, ticked: Option<bool>, name: &str, note: String, look: Style| {
        let on = i == sel;
        let mut spans = vec![kit::mark(on, t)];
        spans.extend(ticked.map(|yes| kit::tick(yes, t)));
        let room = NOTE - 2 - 4 * spans.len().saturating_sub(1);
        spans.push(Span::styled(pad(name, room), kit::name_style(on, t)));
        spans.push(Span::styled(truncate(&note, WIDE - NOTE), look));
        (Some(i), Line::from(spans).style(kit::picked(on, t)))
    };
    let air = || (None, Line::default());

    let mut rows = vec![(None, kit::heading("What to make", t))];
    for (i, name) in NAMES.iter().enumerate() {
        let on = formats[i];
        let missing = if on && !office { warn } else { dim };
        let (note, look) = match i {
            0 => ("laid out the way agents and editors ask for".into(), dim),
            PDF if office => ("the same pages, made by LibreOffice".into(), dim),
            PDF => ("needs LibreOffice, free at libreoffice.org".into(), missing),
            // After the page size, which is drawn over the row.
            PAPERBACK => {
                let gap = " ".repeat(width(trim.label()) + 6);
                if office {
                    (format!("{gap}a Word file and a PDF"), dim)
                } else {
                    (format!("{gap}its PDF needs LibreOffice"), missing)
                }
            }
            3 => ("for phones, tablets and e-readers".into(), dim),
            _ => ("the whole text in one plain file".into(), dim),
        };
        rows.push(row(i, Some(on), name, note, look));
    }
    rows.extend([air(), (None, kit::heading("What goes in", t))]);
    for (n, (_, title, included)) in parts.iter().enumerate() {
        let i = FORMATS + n;
        let on = i == sel;
        let line = Line::from(vec![
            kit::mark(on, t),
            kit::tick(*included, t),
            Span::styled(truncate(title, WIDE - 6), kit::name_style(on, t)),
        ]);
        rows.push((Some(i), line.style(kit::picked(on, t))));
    }
    rows.push(row(at.how_much, None, "How much", String::new(), dim));
    rows.extend([air(), (None, kit::heading("How it looks", t))]);
    let look = meta.manuscript.summary();
    rows.push(row(at.look, None, "Manuscript look…", look, dim));
    let paper = pages::paperback_summary(&meta.paperback);
    rows.push(row(at.paperback, None, "Paperback look…", paper, dim));
    let ebook = ebook_so_far(&meta.ebook);
    rows.push(row(at.ebook, None, "Ebook details…", ebook, dim));
    let (who, look) = pages::author_summary(meta);
    let look = if look { dim } else { warn };
    rows.push(row(at.author, None, "Author details…", who, look));
    rows.push(air());
    let chosen: Vec<&str> = (0..FORMATS)
        .filter(|&i| formats[i])
        .map(|i| MADE[i])
        .collect();
    let words = if chosen.is_empty() {
        " Tick something to make first ".to_string()
    } else {
        format!(" Export: {} ", chosen.join(", "))
    };
    let on = sel == at.button;
    let look = match (on, chosen.is_empty()) {
        (true, _) => crate::ui::chip(t),
        (false, true) => dim,
        (false, false) => Style::default().fg(t.accent).bg(t.sel),
    };
    let button = vec![kit::mark(on, t), Span::styled(words, look)];
    rows.push((Some(at.button), Line::from(button)));

    // What's still marked as missing in the text, said before the foot.
    let mut said: Vec<Line> = Vec::new();
    if let Some(found) = tks {
        let is = match found.len() {
            1 => "1 TK is still in the text: a gap you left to fill in.".to_string(),
            n => format!("{n} TKs are still in the text: gaps you left to fill in."),
        };
        said.extend([Line::default(), Line::styled(is, warn)]);
        let shown = if found.len() > 3 { 2 } else { found.len() };
        for l in &found[..shown] {
            said.push(Line::styled(format!("  {}", truncate(l, WIDE - 2)), dim));
        }
        if shown < found.len() {
            let more = found.len() - shown;
            said.push(Line::styled(format!("  and {more} more"), dim));
        }
    }

    let foot = match sel {
        _ if tks.is_some() => "x export anyway   t show them   Esc close",
        PAPERBACK => "Space tick   ←→ page size   x export   Esc close",
        i if i < at.how_much => "Space tick   x export   Esc close",
        i if i == at.how_much => "←→ choose   type a number   x export   Esc close",
        i if i == at.button => "Enter export   Esc close",
        _ => "Enter open   x export   Esc close",
    };
    let body = kit::Sheet {
        title: "EXPORT FOR READERS",
        says: "Tick what you want. The files go in the book's exports folder.",
        foot,
        width: WIDE as u16 + kit::EDGES,
        rows: (rows.len() + said.len()) as u16,
    }
    .open(f, app, area, t);
    let [list, note] =
        Layout::vertical([Constraint::Min(1), Constraint::Length(said.len() as u16)]).areas(body);
    // A click does what Enter does, except where it's a number that's wanted.
    let click = |i: usize| match i {
        i if i == at.how_much => Hit::Go(i),
        i => Hit::Choose(i),
    };
    for (i, place) in kit::groups(f, app, list, sel, rows, click, t) {
        let x = (place.x + NOTE as u16).min(place.right());
        let value = Rect::new(x, place.y, place.right() - x, 1);
        if i == PAPERBACK {
            let trim = kit::Value::Pick(trim.label().into());
            trim.draw(f, app, value, (i, i == sel), false, t);
        } else if i == at.how_much {
            sample.draw(f, app, value, (i, i == sel), t);
        }
    }
    f.render_widget(Paragraph::new(said), note);
}

/// How wide the rows of the box are.
const WIDE: usize = 72;

/// What came of it: the files that were made, and what was left out.
fn draw_made(f: &mut Frame, app: &App, area: Rect, lines: &[String], t: &Theme) {
    let files = lines.iter().filter(|l| l.starts_with(['✓', '…'])).count();
    let mut rows: Vec<(bool, Line)> = Vec::new();
    for line in lines {
        // A file: its tick, its name, and its size at the right.
        if let Some((name, size)) = line.strip_prefix("✓ ").and_then(|l| l.rsplit_once("  ")) {
            let room = WIDE - 2 - width(size) - 2;
            rows.push((
                true,
                Line::from(vec![
                    Span::styled("✓ ", Style::default().fg(t.accent)),
                    Span::styled(
                        pad(&tail(name, room), room + 2),
                        Style::default().fg(t.text),
                    ),
                    Span::styled(size.to_string(), Style::default().fg(t.dim)),
                ]),
            ));
            continue;
        }
        if line.is_empty() {
            rows.push((false, Line::default()));
        }
        let look = Style::default().fg(match line {
            l if l.starts_with("couldn't") => t.warn,
            _ => t.dim,
        });
        for (n, part) in wrap_words(line, WIDE - 2).into_iter().enumerate() {
            let part = if n == 0 { part } else { format!("  {part}") };
            rows.push((false, Line::styled(part, look)));
        }
    }
    let body = kit::Sheet {
        title: "EXPORT FOR READERS",
        says: match files {
            0 => "Nothing was made. Your book is just as it was.",
            1 => "Done. You'll find it in the book's exports folder.",
            _ => "Done. You'll find them in the book's exports folder.",
        },
        foot: if files == 0 {
            "Esc close"
        } else {
            "o open the folder   Esc close"
        },
        width: WIDE as u16 + kit::EDGES,
        rows: rows.len() as u16,
    }
    .open(f, app, area, t);
    for (n, (made, line)) in rows.into_iter().enumerate().take(body.height as usize) {
        let place = kit::line_of(body, n as u16);
        f.render_widget(line, place);
        if made {
            app.lands(place, kit::press(KeyCode::Char('o')));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn typed(keys: &str) -> HowMuch {
        let mut much = HowMuch::default();
        for c in keys.chars() {
            let key = match c {
                '>' => Key::Right,
                '<' => Key::Left,
                '\u{8}' => Key::Backspace,
                c => Key::Char(c),
            };
            assert!(much.press(key));
        }
        much
    }

    fn said(much: &HowMuch) -> String {
        let (before, number, after) = much.words();
        format!("{before}{number}{after}")
    }

    /// The usual number goes at the first digit, and only then: "30" starts
    /// with the 3 that's already there, and "10000" is on the way to 100,000.
    #[test]
    fn a_number_that_starts_like_the_usual_one_can_be_typed() {
        assert_eq!(said(&typed("30")), "the first 30 chapters");
        assert_eq!(said(&typed(">>1-30")), "chapters 1-30");
        assert_eq!(said(&typed(">>>100000")), "the first 100,000 words");
        assert_eq!(said(&typed(">>>50,000")), "the first 50,000 words");
        assert_eq!(said(&typed("1")), "the first 1 chapter");
    }

    #[test]
    fn a_dash_after_a_number_makes_it_a_range() {
        assert_eq!(said(&typed("2-4")), "chapters 2-4");
        assert_eq!(typed("2-4").scope(), Ok(Scope::Chapters { from: 2, to: 4 }));
        assert_eq!(said(&typed("-")), "chapters 1-3");
        assert_eq!(said(&typed(">>>-")), "the first 10,000 words");
        assert!(typed(">>4-2").scope().is_err());
        assert_eq!(typed(">>4").scope(), Ok(Scope::Chapters { from: 4, to: 4 }));
    }

    #[test]
    fn nothing_typed_is_asked_for_instead_of_guessed() {
        let mut much = typed(">\u{8}");
        assert_eq!(said(&much), "the first  chapters");
        assert!(much.scope().is_err());
        assert!(!much.press(Key::Enter), "that's for the box");
        assert_eq!(typed("<>").scope(), Ok(Scope::Whole));
    }
}
