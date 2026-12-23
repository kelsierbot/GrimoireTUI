//! What a submission needs that the book's files don't say: who an agent
//! writes back to, and how the manuscript should look.
//!
//! Both live in `novel.toml`, in tables of their own:
//!
//! ```toml
//! author = "Avery Marlowe"          # the byline, as before
//!
//! [contact]                         # the title page's top-left block
//! legal_name = "Jane Q. Smith"
//! address = ["12 Harbour Road", "Portland, ME 04101"]
//! phone = "555-0100"
//! email = "jane@example.com"
//! agent = ["Represented by Sam Lee", "Lee Literary"]
//!
//! [manuscript]                      # how the manuscript looks
//! format = "modern"                 # or "classic" (Courier, underlines)
//! paper = "letter"                  # or "a4"
//! spacing = "double"                # or "1.5"
//! chapter_heading = "words"         # Chapter One / caps / digits / number / title
//! first_paragraph = "indented"      # or "flush"
//! ending = "END"                    # or "THE END", "none"
//! header_keyword = ""               # empty: the title's first real word
//! spaced_hyphen = "em"              # or "en"
//! ```
//!
//! The byline stays the top-level `author` string rather than moving into a
//! table: older copies of Grimoire, and the phone, read `author` as a string,
//! and a book synced between them must keep opening everywhere.
//!
//! Reading is forgiving: a value it doesn't know is the default, never an
//! error that would stop the book opening. [`crate::novel_toml`] saves what
//! changes.

use crate::novel_toml::{items, words};
use crate::typeset::SpacedHyphen;

/// The contact block on a novel's title page.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Contact {
    /// The name on the contract. Falls back to the byline.
    pub legal_name: String,
    pub address: Vec<String>,
    pub phone: String,
    pub email: String,
    /// Lines for an agent's block, if there is one.
    pub agent: Vec<String>,
}

impl Contact {
    pub fn is_empty(&self) -> bool {
        self.legal_name.trim().is_empty()
            && self.address.iter().all(|l| l.trim().is_empty())
            && self.phone.trim().is_empty()
            && self.email.trim().is_empty()
            && self.agent.iter().all(|l| l.trim().is_empty())
    }
}

/// Modern (Shunn): Times New Roman, italics, smart quotes. Classic ("Shunn
/// Classic"): Courier New, underlines for italics, straight quotes and `--`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Format {
    #[default]
    Modern,
    Classic,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Paper {
    /// US Letter, one-inch margins.
    #[default]
    Letter,
    /// A4, 2.54 cm margins — UK and European agents.
    A4,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Spacing {
    #[default]
    Double,
    /// Some UK agents accept it; Shunn never does.
    OneAndHalf,
}

/// How a numbered chapter is headed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ChapterHeading {
    /// Chapter One
    #[default]
    Words,
    /// CHAPTER ONE
    Caps,
    /// Chapter 1
    Digits,
    /// 1
    Number,
    /// The folder's own title alone.
    Title,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FirstParagraph {
    /// Shunn: indent every paragraph alike.
    #[default]
    Indented,
    /// CMOS and published books: flush after a heading or a break.
    Flush,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Ending {
    #[default]
    End,
    TheEnd,
    None,
}

impl Ending {
    pub fn text(self) -> Option<&'static str> {
        match self {
            Ending::End => Some("END"),
            Ending::TheEnd => Some("THE END"),
            Ending::None => None,
        }
    }
}

/// The look of the submission manuscript. The defaults are Shunn's modern
/// novel format.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Manuscript {
    pub format: Format,
    pub paper: Paper,
    pub spacing: Spacing,
    pub chapter_heading: ChapterHeading,
    pub first_paragraph: FirstParagraph,
    pub ending: Ending,
    /// The running header's title word. Empty: the title's first real word.
    pub header_keyword: String,
    pub spaced_hyphen: SpacedHyphen,
}

impl Manuscript {
    /// Smart quotes and real dashes: yes, unless it's the classic format.
    pub fn typography(&self) -> bool {
        self.format == Format::Modern
    }

    /// One line for a box: "Times New Roman · US Letter · double-spaced".
    pub fn summary(&self) -> String {
        let font = match self.format {
            Format::Modern => "Times New Roman",
            Format::Classic => "Courier",
        };
        format!("{font} · {} · {}", self.paper.label(), self.spacing.label())
    }
}

// ── labels and values, for the dialog and for novel.toml ──────────────

/// A setting with a fixed set of choices: how it reads, how novel.toml spells
/// it, and the choice after it (for ←/→ in a dialog).
pub trait Choice: Sized + Copy + PartialEq + 'static {
    const ALL: &'static [Self];
    fn label(self) -> &'static str;
    fn key(self) -> &'static str;
    /// By its key or its label: exactly first ("CHAPTER ONE" is the capitals
    /// style, not "Chapter One"), then ignoring case.
    fn from_key(s: &str) -> Option<Self> {
        let s = s.trim();
        let all = Self::ALL.iter().copied();
        all.clone()
            .find(|c| c.key() == s || c.label() == s)
            .or_else(|| {
                all.clone()
                    .find(|c| c.key().eq_ignore_ascii_case(s) || c.label().eq_ignore_ascii_case(s))
            })
    }
    fn step(self, forward: bool) -> Self {
        let all = Self::ALL;
        let i = all.iter().position(|&c| c == self).unwrap_or(0);
        let n = all.len();
        all[if forward {
            (i + 1) % n
        } else {
            (i + n - 1) % n
        }]
    }
}

impl Choice for Format {
    const ALL: &'static [Self] = &[Format::Modern, Format::Classic];
    fn label(self) -> &'static str {
        match self {
            Format::Modern => "Modern (Times New Roman)",
            Format::Classic => "Classic (Courier)",
        }
    }
    fn key(self) -> &'static str {
        match self {
            Format::Modern => "modern",
            Format::Classic => "classic",
        }
    }
}

impl Choice for Paper {
    const ALL: &'static [Self] = &[Paper::Letter, Paper::A4];
    fn label(self) -> &'static str {
        match self {
            Paper::Letter => "US Letter",
            Paper::A4 => "A4",
        }
    }
    fn key(self) -> &'static str {
        match self {
            Paper::Letter => "letter",
            Paper::A4 => "a4",
        }
    }
}

impl Choice for Spacing {
    const ALL: &'static [Self] = &[Spacing::Double, Spacing::OneAndHalf];
    fn label(self) -> &'static str {
        match self {
            Spacing::Double => "double-spaced",
            Spacing::OneAndHalf => "1.5-spaced",
        }
    }
    fn key(self) -> &'static str {
        match self {
            Spacing::Double => "double",
            Spacing::OneAndHalf => "1.5",
        }
    }
}

impl Choice for ChapterHeading {
    const ALL: &'static [Self] = &[
        ChapterHeading::Words,
        ChapterHeading::Caps,
        ChapterHeading::Digits,
        ChapterHeading::Number,
        ChapterHeading::Title,
    ];
    fn label(self) -> &'static str {
        match self {
            ChapterHeading::Words => "Chapter One",
            ChapterHeading::Caps => "CHAPTER ONE",
            ChapterHeading::Digits => "Chapter 1",
            ChapterHeading::Number => "1",
            ChapterHeading::Title => "the chapter's title",
        }
    }
    fn key(self) -> &'static str {
        match self {
            ChapterHeading::Words => "words",
            ChapterHeading::Caps => "caps",
            ChapterHeading::Digits => "digits",
            ChapterHeading::Number => "number",
            ChapterHeading::Title => "title",
        }
    }
}

impl Choice for FirstParagraph {
    const ALL: &'static [Self] = &[FirstParagraph::Indented, FirstParagraph::Flush];
    fn label(self) -> &'static str {
        match self {
            FirstParagraph::Indented => "indented, like the rest",
            FirstParagraph::Flush => "flush after a heading or break",
        }
    }
    fn key(self) -> &'static str {
        match self {
            FirstParagraph::Indented => "indented",
            FirstParagraph::Flush => "flush",
        }
    }
}

impl Choice for Ending {
    const ALL: &'static [Self] = &[Ending::End, Ending::TheEnd, Ending::None];
    fn label(self) -> &'static str {
        match self {
            Ending::End => "END",
            Ending::TheEnd => "THE END",
            Ending::None => "nothing",
        }
    }
    fn key(self) -> &'static str {
        match self {
            Ending::End => "END",
            Ending::TheEnd => "THE END",
            Ending::None => "none",
        }
    }
}

impl Choice for SpacedHyphen {
    const ALL: &'static [Self] = &[SpacedHyphen::Em, SpacedHyphen::En];
    fn label(self) -> &'static str {
        match self {
            SpacedHyphen::Em => "em dash, closed up (US)",
            SpacedHyphen::En => "en dash, spaced (UK)",
        }
    }
    fn key(self) -> &'static str {
        match self {
            SpacedHyphen::Em => "em",
            SpacedHyphen::En => "en",
        }
    }
}

// ── reading ──────────────────────────────────────────────────────────

fn choice<C: Choice + Default>(v: &toml::Value, key: &str) -> C {
    words(v, key)
        .and_then(|key| C::from_key(&key))
        .unwrap_or_default()
}

impl Contact {
    pub fn from_value(v: &toml::Value) -> Contact {
        let one = |key| words(v, key).unwrap_or_default();
        Contact {
            legal_name: one("legal_name"),
            address: items(v, "address", '\n'),
            phone: one("phone"),
            email: one("email"),
            agent: items(v, "agent", '\n'),
        }
    }
}

impl Manuscript {
    pub fn from_value(v: &toml::Value) -> Manuscript {
        Manuscript {
            format: choice(v, "format"),
            paper: choice(v, "paper"),
            spacing: choice(v, "spacing"),
            chapter_heading: choice(v, "chapter_heading"),
            first_paragraph: choice(v, "first_paragraph"),
            ending: choice(v, "ending"),
            header_keyword: words(v, "header_keyword").unwrap_or_default(),
            spaced_hyphen: choice(v, "spaced_hyphen"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn value(s: &str) -> toml::Value {
        toml::from_str::<toml::Table>(s)
            .map(toml::Value::Table)
            .unwrap()
    }

    #[test]
    fn a_missing_or_strange_value_is_the_default_never_an_error() {
        let m = Manuscript::from_value(&value("format = \"typewriter\"\npaper = 3\n"));
        assert_eq!(m, Manuscript::default());
        let m = Manuscript::from_value(&value(
            "format = \"classic\"\npaper = \"A4\"\nspacing = 1.5\nchapter_heading = \"CHAPTER ONE\"\nending = \"the end\"\n",
        ));
        assert_eq!(m.format, Format::Classic);
        assert_eq!(m.paper, Paper::A4);
        assert_eq!(m.spacing, Spacing::OneAndHalf);
        assert_eq!(m.chapter_heading, ChapterHeading::Caps);
        assert_eq!(m.ending, Ending::TheEnd);
    }

    #[test]
    fn contact_lines_may_be_a_list_or_one_string() {
        let c = Contact::from_value(&value(
            "legal_name = \"Jane Smith\"\naddress = \"12 Road\\nTown\"\nagent = [\"Sam\"]\n",
        ));
        assert_eq!(c.address, ["12 Road", "Town"]);
        assert_eq!(c.agent, ["Sam"]);
        assert!(!c.is_empty());
        assert!(Contact::default().is_empty());
    }

    #[test]
    fn choices_step_round() {
        assert_eq!(Paper::Letter.step(true), Paper::A4);
        assert_eq!(Paper::A4.step(true), Paper::Letter);
        assert_eq!(ChapterHeading::Words.step(false), ChapterHeading::Title);
    }
}
