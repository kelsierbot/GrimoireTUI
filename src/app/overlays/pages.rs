//! The boxes behind Export for readers, each of them in the menu and in
//! Ctrl-K too: how the manuscript looks, how the paperback looks, what a
//! shop wants to know about the ebook, and who wrote it. Esc saves in all
//! four, and goes back to where the box was opened from.

use super::*;
use crate::books::typed_path;
use chrono::NaiveDate;
use grimoire_core::export_print::{self, Trim};
use grimoire_core::project::{EbookMeta, PaperbackMeta, Project, ProjectMeta};
use grimoire_core::submission::{Choice, Contact};
use grimoire_core::{days, export, novel_toml};
use std::path::PathBuf;

const W: u16 = 76;
const SAVES: &str = "save and close";

/// The rows of the manuscript's look, and what's said about each.
const LOOK: [(&str, &str); 8] = [
    (
        "Format",
        "Modern has real italics. Classic looks typewritten, with its italics underlined.",
    ),
    (
        "Paper",
        "US Letter in North America, A4 nearly everywhere else.",
    ),
    (
        "Line spacing",
        "Double leaves an editor room to write between the lines.",
    ),
    (
        "Chapter headings",
        "What stands at the top of a chapter's first page.",
    ),
    (
        "First paragraph",
        "The one right after a chapter heading or a scene break.",
    ),
    ("At the end", "What stands under the last line of the book."),
    (
        "A spaced hyphen",
        "What a hyphen typed between two spaces turns into.",
    ),
    (
        "Header keyword",
        "In the top corner of every page, after your name. Empty, it's the title's first real word.",
    ),
];
/// The one row of them that's typed.
pub(super) const KEYWORD: usize = 7;

/// The rows of the paperback's look, and what's said about each.
const PAPER: [(&str, &str); 5] = [
    (
        "Page size",
        "6 × 9 is the usual one for a novel. The smaller ones suit a short book.",
    ),
    (
        "Font",
        "Any font on this computer. It has to be there when the PDF is made.",
    ),
    (
        "Text size",
        "11 is the usual one. Bigger is easier on the eyes, and makes a thicker book.",
    ),
    (
        "Between scenes",
        "What stands in the gap. Three stars, unless you like something else better.",
    ),
    (
        "Chapters open with",
        "The first words in small capitals, or one big first letter.",
    ),
];
const FONT: usize = 1;
const ORNAMENT: usize = 3;

/// The rows of the paperback's look that are typed.
pub(super) fn typed_on_paper(sel: usize) -> bool {
    matches!(sel, FONT | ORNAMENT)
}

/// The rows of the ebook's details, and what's in one that's empty.
const EBOOK: [(&str, &str); 10] = [
    ("Description", "the words for the back of the book"),
    ("Cover", "cover.jpg"),
    ("Subjects", "Fantasy, Sea stories"),
    ("Series", "none"),
    ("Number in it", ""),
    ("Publisher", "none"),
    ("ISBN", "none"),
    ("Published", "2027, or March 1, 2027"),
    ("Rights", "All rights reserved."),
    ("Language", "en"),
];
const DESCRIPTION: usize = 0;
const COVER: usize = 1;
const NUMBER: usize = 4;
const ISBN: usize = 6;
const PUBLISHED: usize = 7;

fn today() -> NaiveDate {
    chrono::Local::now().date_naive()
}

/// The paperback's settings with the usual ones where there's nothing.
fn pages(look: &PaperbackMeta) -> export_print::Layout {
    export_print::Layout::from_meta(look)
}

fn ebook_fields(e: &EbookMeta) -> Vec<String> {
    vec![
        e.description.clone(),
        e.cover.clone(),
        e.subjects.join(", "),
        e.series.clone(),
        e.series_number.map_or(String::new(), |n| n.to_string()),
        e.publisher.clone(),
        e.isbn.clone(),
        e.published.clone(),
        e.rights.clone(),
        e.language.clone(),
    ]
}

/// "2027" and "2027-03", which are dates enough for a shop.
fn roughly(typed: &str) -> bool {
    NaiveDate::parse_from_str(&format!("{typed}-01-01"), "%Y-%m-%d").is_ok()
        || NaiveDate::parse_from_str(&format!("{typed}-01"), "%Y-%m-%d").is_ok()
}

/// The date the way a shop wants it, 2027-03-01. What doesn't read as one
/// stays as it was typed.
fn as_published(typed: &str, today: NaiveDate) -> String {
    if roughly(typed) {
        return typed.to_string();
    }
    days::read_date(typed, today).map_or_else(
        || typed.to_string(),
        |date| date.format("%Y-%m-%d").to_string(),
    )
}

/// What the cover's row says: which picture the ebook gets, as things are.
fn cover_says(project: &Project, typed: &str) -> String {
    let Some(from) = typed_path(&project.root, typed) else {
        return match export::cover_file(project, "") {
            Some(file) => format!(
                "It takes {} from the book's folder.",
                file.file_name().unwrap_or_default().to_string_lossy()
            ),
            None => "None yet. Type where a JPEG or a PNG is, or drop the picture on this window."
                .into(),
        };
    };
    if !from.is_file() {
        "There's no picture there.".into()
    } else if !export::is_cover(&from) {
        "That isn't a JPEG or a PNG, the two kinds an e-reader shows.".into()
    } else if from.starts_with(&project.root) {
        "There it is, in the book's folder.".into()
    } else {
        "There it is. A copy goes in the book's folder when you save.".into()
    }
}

fn ebook_about(row: usize, fields: &[String], cover: &str, today: NaiveDate) -> String {
    let typed = fields.get(row).map_or("", |v| v.trim());
    match row {
        DESCRIPTION => "What a shop's page says about the book. Paste it here from anywhere.",
        COVER => cover,
        2 => "What it's shelved under. Put commas between them.",
        3 => "The name of the series, if the book is part of one.",
        NUMBER => "Which book of the series this is.",
        5 => "Your own name will do. The paperback's copyright page says it too.",
        ISBN => {
            return export::isbn_trouble(typed).unwrap_or_else(|| {
                "Thirteen digits, if the book has one. An ebook can go without.".into()
            });
        }
        PUBLISHED if typed.is_empty() || roughly(typed) => {
            "The day it comes out, or came out. A year alone is fine."
        }
        PUBLISHED => {
            return days::read_date(typed, today).map_or_else(
                || "That doesn't read as a date. Try 2027, or March 1, 2027.".into(),
                |date| date.format("That's %B %-d, %Y.").to_string(),
            );
        }
        8 => "The paperback's copyright page says it too.",
        _ => "A short code: en, en-GB, fr, de. An e-reader picks its dictionary by it.",
    }
    .to_string()
}

/// Each row of the author's details: its name, what's in an empty one, and
/// what's said about it.
fn author_rows(rows: usize, address: usize) -> Vec<(&'static str, &'static str, &'static str)> {
    let mut out = vec![
        (
            "Byline",
            "the name on the cover",
            "The name the book comes out under. A pen name is fine.",
        ),
        (
            "Legal name",
            "if it's another one",
            "The name for the contract, at the top of the title page.",
        ),
    ];
    for i in 0..address {
        out.push((
            if i == 0 { "Address" } else { "" },
            ["street", "town", "country"].get(i).copied().unwrap_or(""),
            "Under your name at the top of the title page, where editors look for it.",
        ));
    }
    for name in ["Phone", "Email"] {
        out.push((name, "", "How an agent or an editor gets back to you."));
    }
    for i in 0..rows.saturating_sub(out.len()) {
        out.push((
            if i == 0 { "Agent" } else { "" },
            ["name", "agency"].get(i).copied().unwrap_or(""),
            "If somebody represents you. Leave it empty if nobody does yet.",
        ));
    }
    out
}

/// "Garamond · 11 pt · * * *", for the export box.
pub(super) fn paperback_summary(look: &PaperbackMeta) -> String {
    let look = pages(look);
    format!("{} · {} pt · {}", look.font, look.size, look.ornament)
}

/// Who wrote it and how to reach them, for the export box, and whether that's
/// enough for a title page.
pub(super) fn author_summary(meta: &ProjectMeta) -> (String, bool) {
    let first = |all: [&String; 2]| {
        let mut all = all.into_iter().map(|s| s.trim());
        all.find(|s| !s.is_empty()).map(str::to_string)
    };
    let c = &meta.contact;
    match (
        first([&c.legal_name, &meta.author]),
        first([&c.email, &c.phone]),
    ) {
        (Some(who), Some(reach)) => (format!("{who} · {reach}"), true),
        (Some(who), None) => (format!("{who}, no email yet"), false),
        (None, _) => ("the title page wants a name and an email".into(), false),
    }
}

impl App {
    pub(crate) fn open_look(&mut self, back: Option<Box<Overlay>>) {
        let look = self.project.meta.manuscript.clone();
        self.caret = None;
        self.overlay = Overlay::Look { sel: 0, look, back };
    }

    pub(crate) fn open_paperback(&mut self, back: Option<Box<Overlay>>) {
        let mut look = self.project.meta.paperback.clone();
        // From the export box, with the page size that's picked there.
        if let Some(Overlay::Export { trim, .. }) = back.as_deref()
            && pages(&look).trim != *trim
        {
            look.trim = trim.key().to_string();
        }
        self.caret = None;
        self.overlay = Overlay::Paperback { sel: 0, look, back };
    }

    pub(crate) fn open_ebook(&mut self, back: Option<Box<Overlay>>) {
        let fields = ebook_fields(&self.project.meta.ebook);
        let cover = cover_says(&self.project, &fields[COVER]);
        self.caret = None;
        self.overlay = Overlay::Ebook {
            sel: 0,
            fields,
            cover,
            back,
        };
    }

    pub(crate) fn open_author(&mut self, back: Option<Box<Overlay>>) {
        let contact = self.project.meta.contact.clone();
        // Every line that's there has its row, and there's one more to add.
        let lines = |mut all: Vec<String>, least: usize| {
            all.resize((all.len() + 1).max(least), String::new());
            all
        };
        let (address, agent) = (lines(contact.address, 3), lines(contact.agent, 2));
        let rows = address.len();
        let mut fields = vec![self.project.meta.author.clone(), contact.legal_name];
        fields.extend(address);
        fields.extend([contact.phone, contact.email]);
        fields.extend(agent);
        self.caret = None;
        self.overlay = Overlay::Author {
            sel: 0,
            fields,
            address: rows,
            back,
        };
    }

    /// Write what's different in `now` into novel.toml, and take it up.
    /// False, with a message, when the file couldn't be changed.
    pub(crate) fn save_meta(&mut self, now: ProjectMeta) -> bool {
        match novel_toml::save(&self.project.root, &self.project.meta, &now) {
            Ok(()) => {
                self.project.meta = now;
                true
            }
            Err(e) => {
                self.msg = format!("{e:#}");
                false
            }
        }
    }

    /// Save what the box holds and go back to where it was opened from. When
    /// novel.toml can't be written the box stays, with everything in it, and
    /// the same key once more leaves without saving: nobody is shut in.
    fn keep_and_go_back(&mut self, now: ProjectMeta, said: &str) {
        if now != self.project.meta {
            if self.stuck_on.as_ref() == Some(&now) {
                self.msg = "closed without saving".into();
            } else if self.save_meta(now.clone()) {
                self.msg = said.into();
            } else {
                self.msg.push_str(". Esc again closes without saving");
                self.stuck_on = Some(now);
                return;
            }
        }
        self.stuck_on = None;
        self.caret = None;
        let back = match &mut self.overlay {
            Overlay::Look { back, .. }
            | Overlay::Paperback { back, .. }
            | Overlay::Ebook { back, .. }
            | Overlay::Author { back, .. } => back.take(),
            _ => None,
        };
        self.overlay = back.map_or(Overlay::None, |b| *b);
    }

    pub(super) fn on_look_key(&mut self, key: Key) {
        let Overlay::Look { sel, look, .. } = &mut self.overlay else {
            return;
        };
        if kit::next_row(key, sel, LOOK.len(), &mut self.caret) {
            return;
        }
        match key {
            Key::Enter | Key::Esc => {
                let manuscript = look.clone();
                let now = ProjectMeta {
                    manuscript,
                    ..self.project.meta.clone()
                };
                self.keep_and_go_back(now, "manuscript look saved");
            }
            _ if *sel == KEYWORD => {
                line::edit(&mut look.header_keyword, &mut self.caret, key, 40, |_| true);
            }
            Key::Left | Key::Right | Key::Char(' ') => {
                let on = key != Key::Left;
                match *sel {
                    0 => look.format = look.format.step(on),
                    1 => look.paper = look.paper.step(on),
                    2 => look.spacing = look.spacing.step(on),
                    3 => look.chapter_heading = look.chapter_heading.step(on),
                    4 => look.first_paragraph = look.first_paragraph.step(on),
                    5 => look.ending = look.ending.step(on),
                    _ => look.spaced_hyphen = look.spaced_hyphen.step(on),
                }
            }
            _ => {}
        }
    }

    pub(super) fn on_paperback_key(&mut self, key: Key) {
        let Overlay::Paperback { sel, look, .. } = &mut self.overlay else {
            return;
        };
        if kit::next_row(key, sel, PAPER.len(), &mut self.caret) {
            return;
        }
        match (*sel, key) {
            (_, Key::Enter | Key::Esc) => {
                let paperback = look.clone();
                let now = ProjectMeta {
                    paperback,
                    ..self.project.meta.clone()
                };
                self.keep_and_go_back(now, "paperback look saved");
                let saved = pages(&self.project.meta.paperback).trim;
                if let Overlay::Export { trim, .. } = &mut self.overlay {
                    *trim = saved;
                }
            }
            (FONT, _) => {
                line::edit(&mut look.font, &mut self.caret, key, 60, |_| true);
            }
            (ORNAMENT, _) => {
                line::edit(&mut look.ornament, &mut self.caret, key, 20, |_| true);
            }
            (row, Key::Left | Key::Right | Key::Char(' ')) => {
                let on = key != Key::Left;
                match row {
                    0 => {
                        let now = pages(look).trim;
                        let next = if on { now.next() } else { now.prev() };
                        look.trim = next.key().to_string();
                    }
                    2 => {
                        let half = if on { 0.5 } else { -0.5 };
                        let now = (size_of(look) * 2.0).round() / 2.0;
                        look.size = (now + half).clamp(8.0, 16.0);
                    }
                    _ => look.drop_cap = !look.drop_cap,
                }
            }
            _ => {}
        }
    }

    pub(super) fn on_ebook_key(&mut self, key: Key) {
        let Overlay::Ebook {
            sel, fields, cover, ..
        } = &mut self.overlay
        else {
            return;
        };
        let rows = fields.len();
        if kit::next_row(key, sel, rows, &mut self.caret) {
            return;
        }
        match key {
            Key::Enter if *sel + 1 < rows => {
                *sel += 1;
                self.caret = None;
            }
            Key::Enter | Key::Esc => self.save_ebook(),
            _ => {
                let row = *sel;
                let most = if row == DESCRIPTION { 4000 } else { 300 };
                let dotted = fields[row].contains('.');
                let takes = |c: char| row != NUMBER || c.is_ascii_digit() || (c == '.' && !dotted);
                if line::edit(&mut fields[row], &mut self.caret, key, most, takes) && row == COVER {
                    *cover = cover_says(&self.project, &fields[COVER]);
                }
            }
        }
    }

    fn save_ebook(&mut self) {
        let Overlay::Ebook { fields, .. } = &self.overlay else {
            return;
        };
        let was = &self.project.meta.ebook;
        let before = ebook_fields(was);
        let mut now = was.clone();
        // Only what was changed: the rest stays the way it's written.
        for (i, typed) in fields.iter().enumerate() {
            if *typed == before[i] {
                continue;
            }
            let typed = typed.trim().to_string();
            match i {
                DESCRIPTION => now.description = typed,
                COVER => now.cover = typed,
                2 => {
                    now.subjects = typed
                        .split(',')
                        .map(|s| s.trim().to_string())
                        .filter(|s| !s.is_empty())
                        .collect();
                }
                3 => now.series = typed,
                NUMBER => now.series_number = typed.parse().ok(),
                5 => now.publisher = typed,
                ISBN => now.isbn = typed,
                PUBLISHED => now.published = as_published(&typed, today()),
                8 => now.rights = typed,
                _ => now.language = typed,
            }
        }
        let mut said = "ebook details saved".to_string();
        let new: Option<PathBuf> = (now.cover != was.cover)
            .then(|| typed_path(&self.project.root, &now.cover))
            .flatten();
        if let Some(from) = new {
            if !from.is_file() {
                said = format!("saved, but there's no picture at {}", now.cover);
            } else {
                match export::bring_cover(&self.project.root, &from) {
                    Ok(name) => now.cover = name,
                    Err(e) => said = format!("saved, but the cover isn't in the book: {e:#}"),
                }
            }
        }
        let now = ProjectMeta {
            ebook: now,
            ..self.project.meta.clone()
        };
        self.keep_and_go_back(now, &said);
    }

    pub(super) fn on_author_key(&mut self, key: Key) {
        let Overlay::Author { sel, fields, .. } = &mut self.overlay else {
            return;
        };
        let rows = fields.len();
        if kit::next_row(key, sel, rows, &mut self.caret) {
            return;
        }
        match key {
            Key::Enter if *sel + 1 < rows => {
                *sel += 1;
                self.caret = None;
            }
            Key::Enter | Key::Esc => self.save_author(),
            _ => {
                line::edit(&mut fields[*sel], &mut self.caret, key, 120, |_| true);
            }
        }
    }

    fn save_author(&mut self) {
        let Overlay::Author {
            fields, address, ..
        } = &self.overlay
        else {
            return;
        };
        let one = |i: usize| fields[i].trim().to_string();
        let some = |rows: std::ops::Range<usize>| -> Vec<String> {
            rows.map(one).filter(|l| !l.is_empty()).collect()
        };
        let phone = 2 + address;
        let contact = Contact {
            legal_name: one(1),
            address: some(2..phone),
            phone: one(phone),
            email: one(phone + 1),
            agent: some(phone + 2..fields.len()),
        };
        let now = ProjectMeta {
            author: one(0),
            contact,
            ..self.project.meta.clone()
        };
        self.keep_and_go_back(now, "author details saved");
    }
}

/// The text size, or the usual one for a size no book has.
fn size_of(look: &PaperbackMeta) -> f64 {
    if (8.0..=16.0).contains(&look.size) {
        look.size
    } else {
        11.0
    }
}

/// All there is to choose from, and which of them it is now.
fn choices<C: Choice>(now: C) -> (Vec<&'static str>, Option<usize>) {
    (
        C::ALL.iter().map(|c| c.label()).collect(),
        C::ALL.iter().position(|c| *c == now),
    )
}

pub(super) fn draw_look(f: &mut Frame, app: &App, area: Rect, t: &Theme) {
    let Overlay::Look { sel, look, .. } = &app.overlay else {
        return;
    };
    let all = [
        choices(look.format),
        choices(look.paper),
        choices(look.spacing),
        choices(look.chapter_heading),
        choices(look.first_paragraph),
        choices(look.ending),
        choices(look.spaced_hyphen),
    ];
    let rows = (0..LOOK.len())
        .map(|i| kit::Row {
            label: LOOK[i].0,
            value: match all.get(i) {
                Some((labels, now)) => kit::Value::OneOf(labels, *now),
                None => kit::Value::words(&look.header_keyword, "the title's first real word"),
            },
            about: LOOK[i].1,
        })
        .collect();
    kit::Form {
        title: "MANUSCRIPT LOOK",
        says: "How the pages look that you send to agents and editors.",
        rows,
        sel: *sel,
        enter: "",
        esc: SAVES,
        width: W,
    }
    .draw(f, app, area, t);
}

pub(super) fn draw_paperback(f: &mut Frame, app: &App, area: Rect, t: &Theme) {
    let Overlay::Paperback { sel, look, .. } = &app.overlay else {
        return;
    };
    let sizes: Vec<&str> = Trim::ALL.iter().map(|s| s.label()).collect();
    let now = pages(look).trim;
    let value = |i: usize| match i {
        0 => kit::Value::OneOf(&sizes, Trim::ALL.iter().position(|s| *s == now)),
        FONT => kit::Value::words(&look.font, "Garamond"),
        2 => kit::Value::Pick(format!("{} pt", size_of(look))),
        ORNAMENT => kit::Value::words(&look.ornament, "* * *"),
        _ => kit::Value::yes_no(!look.drop_cap, &["small capitals", "a drop cap"]),
    };
    let rows = (0..PAPER.len())
        .map(|i| kit::Row {
            label: PAPER[i].0,
            value: value(i),
            about: PAPER[i].1,
        })
        .collect();
    kit::Form {
        title: "PAPERBACK LOOK",
        says: "How the pages of the printed book look.",
        rows,
        sel: *sel,
        enter: "",
        esc: SAVES,
        width: W,
    }
    .draw(f, app, area, t);
}

pub(super) fn draw_ebook(f: &mut Frame, app: &App, area: Rect, t: &Theme) {
    let Overlay::Ebook {
        sel, fields, cover, ..
    } = &app.overlay
    else {
        return;
    };
    // One letter for one, so that the caret stays where it is.
    let shown: Vec<String> = fields.iter().map(|v| v.replace('\n', "¶")).collect();
    let about = ebook_about(*sel, fields, cover, today());
    let rows = shown
        .iter()
        .enumerate()
        .map(|(i, buf)| kit::Row {
            label: EBOOK[i].0,
            value: if i == NUMBER {
                kit::Value::number(buf, "")
            } else {
                kit::Value::words(buf, EBOOK[i].1)
            },
            about: &about,
        })
        .collect();
    kit::Form {
        title: "EBOOK DETAILS",
        says: "What a shop shows about the ebook. Any row can stay empty.",
        rows,
        sel: *sel,
        enter: if *sel + 1 < fields.len() {
            "next"
        } else {
            "save"
        },
        esc: SAVES,
        width: W,
    }
    .draw(f, app, area, t);
}

pub(super) fn draw_author(f: &mut Frame, app: &App, area: Rect, t: &Theme) {
    let Overlay::Author {
        sel,
        fields,
        address,
        ..
    } = &app.overlay
    else {
        return;
    };
    let rows = author_rows(fields.len(), *address)
        .into_iter()
        .zip(fields)
        .map(|((label, ghost, about), buf)| kit::Row {
            label,
            value: kit::Value::words(buf, ghost),
            about,
        })
        .collect();
    kit::Form {
        title: "AUTHOR DETAILS",
        says: "Who wrote the book and how to reach you, for the title page.",
        rows,
        sel: *sel,
        enter: if *sel + 1 < fields.len() {
            "next"
        } else {
            "save"
        },
        esc: SAVES,
        width: W,
    }
    .draw(f, app, area, t);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn day() -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, 12, 23).unwrap()
    }

    #[test]
    fn a_date_is_kept_the_way_a_shop_reads_it() {
        let kept = |typed: &str| as_published(typed, day());
        assert_eq!(kept("March 1, 2027"), "2027-03-01");
        assert_eq!(kept("2027"), "2027", "a year alone is fine");
        assert_eq!(kept("2027-03"), "2027-03");
        assert_eq!(kept("some day"), "some day", "not thrown away");
    }

    #[test]
    fn a_slip_in_a_date_or_an_isbn_is_said() {
        let about = |row: usize, typed: &str| {
            let mut fields = vec![String::new(); EBOOK.len()];
            fields[row] = typed.into();
            ebook_about(row, &fields, "", day())
        };
        assert_eq!(about(PUBLISHED, "2027"), about(PUBLISHED, ""));
        assert!(about(PUBLISHED, "soon").contains("doesn't read as a date"));
        assert_eq!(about(ISBN, "978-0-306-40615-7"), about(ISBN, ""));
        assert_ne!(about(ISBN, "978-0-306-40615-8"), about(ISBN, ""));
    }
}
