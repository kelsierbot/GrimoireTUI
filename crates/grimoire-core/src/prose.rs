//! What the marks in a scene mean to a reader: `*italics*` and `**bold**`,
//! a `[[link]]`, a scene break. Every export asks here, so a book reads the
//! same in each of them.

use std::borrow::Cow;

/// One styled stretch of a paragraph.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Run {
    pub text: String,
    pub italic: bool,
    pub bold: bool,
}

/// Stars or underscores side by side, and what became of them.
struct Marks {
    at: usize,
    c: char,
    len: usize,
    /// The ones that mark nothing (yet): they're printed as typed.
    left: usize,
    opens: bool,
    closes: bool,
    /// There's a letter on both sides: `un*real*ly`, and `f**k`, too.
    inside: bool,
    /// How many spaces come before: marks with the same number are in the
    /// same word.
    spaces: usize,
    /// The italics that ended earlier in this word go on here:
    /// `*She was un*real*ly good*`.
    again: bool,
    /// How many italics and bolds it closes, and then how many it opens.
    closed: [usize; 2],
    opened: [usize; 2],
}

/// What stands beside a mark.
#[derive(Clone, Copy, PartialEq)]
enum Side {
    Space,
    Letter,
    /// Something that comes before words: `(`, `“`.
    Before,
    /// Something that comes after them: `)`, `”`, `,`, `?`.
    After,
    Other,
}

fn side(c: Option<char>) -> Side {
    let Some(c) = c else {
        return Side::Space;
    };
    match c {
        c if c.is_whitespace() => Side::Space,
        c if c.is_alphanumeric() => Side::Letter,
        '(' | '[' | '{' | '“' | '‘' | '„' | '‚' | '«' | '‹' | '¿' | '¡' | '「' | '『' | '（'
        | '《' | '〈' | '【' => Side::Before,
        ')' | ']' | '}' | '”' | '’' | '»' | '›' | ',' | '.' | ';' | ':' | '!' | '?' | '…'
        | '」' | '』' | '）' | '》' | '〉' | '】' | '、' | '。' | '，' | '；' | '：' | '！'
        | '？' => Side::After,
        _ => Side::Other,
    }
}

/// Is there a syllable in here? `real` is one, and the `st` of `b*st*rd`
/// isn't: there the stars stand for what the writer won't spell out.
fn syllable(chars: &[char]) -> bool {
    chars.iter().any(|&c| {
        c.is_alphanumeric()
            && !"bcdfghjklmnpqrstvwxzбвгджзйклмнпрстфхцчшщъь"
                .contains(c.to_lowercase().next().unwrap_or(c))
    })
}

/// How far back a closing mark looks for the one that opens. Nobody leaves
/// this many open in one paragraph.
const FAR: usize = 64;

/// Inline Markdown to runs: `*x*` and `_x_` italic, `**x**` and `__x__` bold,
/// backslash escapes. A mark with nothing to pair with stays as typed, an
/// underscore inside a word is just an underscore, and so are the stars of a
/// word that isn't spelled out (`f**k`).
pub(crate) fn inline(s: &str) -> Vec<Run> {
    read(&s.chars().collect::<Vec<_>>(), |_| PLAIN)
}

/// Words from a program with italics of its own, in which some are also typed
/// the old way, `*like this*`. The marks go, and the words are in italics.
pub(crate) fn typed_marks(runs: &[Run]) -> Vec<Run> {
    let (mut chars, mut styles) = (Vec::new(), Vec::new());
    for r in runs {
        chars.extend(r.text.chars());
        styles.resize(chars.len(), [r.italic, r.bold]);
    }
    // A backslash there is only a backslash, and the sign after it a sign.
    let mut i = 0;
    while i < chars.len() {
        if is_escape(&chars, i) {
            for at in [i, i + 2] {
                chars.insert(at, '\\');
                styles.insert(at, styles[at]);
            }
            i += 3;
        }
        i += 1;
    }
    read(&chars, |i| styles[i])
}

/// The words of `chars`, with the style that the marks in them give, or that
/// they have already.
fn read(chars: &[char], has: impl Fn(usize) -> Style) -> Vec<Run> {
    let marks = pair_up(chars);
    let mut runs: Vec<Run> = Vec::new();
    let mut put = |from: usize, len: usize, italic: bool, bold: bool| {
        for (i, c) in chars.iter().enumerate().skip(from).take(len) {
            let [italic, bold] = [has(i)[0] || italic, has(i)[1] || bold];
            match runs.last_mut() {
                Some(r) if r.italic == italic && r.bold == bold => r.text.push(*c),
                _ => runs.push(Run {
                    text: c.to_string(),
                    italic,
                    bold,
                }),
            }
        }
    };

    let (mut italic, mut bold) = (0, 0);
    let mut marks = marks.iter().peekable();
    let mut i = 0;
    while i < chars.len() {
        if let Some(m) = marks.next_if(|m| m.at == i) {
            italic -= m.closed[0];
            bold -= m.closed[1];
            put(i, m.left, italic > 0, bold > 0);
            italic += m.opened[0];
            bold += m.opened[1];
            i += m.len;
            continue;
        }
        i += usize::from(is_escape(chars, i));
        put(i, 1, italic > 0, bold > 0);
        i += 1;
    }
    runs
}

/// A backslash that only says the next character is meant as it's typed.
fn is_escape(chars: &[char], i: usize) -> bool {
    chars[i] == '\\' && chars.get(i + 1).is_some_and(char::is_ascii_punctuation)
}

/// Where the marks are, and which of them open and close what.
fn pair_up(chars: &[char]) -> Vec<Marks> {
    let mut all: Vec<Marks> = Vec::new();
    let (mut i, mut spaces) = (0, 0);
    while i < chars.len() {
        let c = chars[i];
        if c != '*' && c != '_' {
            spaces += usize::from(c.is_whitespace());
            i += if is_escape(chars, i) { 2 } else { 1 };
            continue;
        }
        let len = chars[i..].iter().take_while(|&&d| d == c).count();
        let before = i.checked_sub(1).map(|k| chars[k]);
        let after = chars.get(i + len).copied();
        let (was, comes) = (side(before), side(after));
        let digit = |c: Option<char>| c.is_some_and(|c| c.is_ascii_digit());
        // 5*3 is a sum, **** a word nobody says, and "___" one to fill in.
        let none =
            len > 3 || (digit(before) && digit(after)) || (before == after && was == Side::Other);
        // An underscore between two letters belongs to the word.
        let word = |s: Side| c == '_' && s == Side::Letter;
        let starts = matches!(was, Side::Space | Side::Before);
        let ends = comes == Side::After
            || (comes == Side::Other && matches!(was, Side::Letter | Side::After));
        all.push(Marks {
            at: i,
            c,
            len,
            left: len,
            opens: !none && comes != Side::Space && (starts || !ends) && !word(was),
            closes: !none && !starts && !word(comes),
            inside: was == Side::Letter && comes == Side::Letter,
            spaces,
            again: false,
            closed: [0; 2],
            opened: [0; 2],
        });
        i += len;
    }

    // How long is the next end that isn't inside a word, if one comes before
    // the next beginning? What's open may be waiting for that one.
    let mut ahead = vec![0; all.len()];
    let mut next = [0; 2];
    for k in (0..all.len()).rev() {
        let m = &all[k];
        let kind = usize::from(m.c == '_');
        ahead[k] = next[kind];
        if !m.inside && (m.opens || m.closes) {
            next[kind] = if m.opens { 0 } else { m.len };
        }
    }

    let mut open: Vec<usize> = Vec::new();
    for k in 0..all.len() {
        while all[k].closes && all[k].left > 0 {
            let Some(at) = opener(chars, &all, &open, k, ahead[k]) else {
                break;
            };
            let o = open[at];
            if all[k].inside && !all[o].inside && part_follows(chars, &all, k) {
                all[k + 1].again = true;
            }
            let two = usize::from(all[o].left >= 2 && all[k].left >= 2);
            all[o].left -= two + 1;
            all[o].opened[two] += 1;
            all[k].left -= two + 1;
            all[k].closed[two] += 1;
            // What was opened in between and never closed stays as typed.
            open.truncate(at + usize::from(all[o].left > 0));
        }
        if all[k].opens && all[k].left > 0 {
            open.push(k);
        }
    }
    all
}

/// Do two marks have a part of one word between them, the `real` of
/// `un*real*ly`?
fn is_part(chars: &[char], a: &Marks, b: &Marks) -> bool {
    a.c == b.c && a.spaces == b.spaces && a.left == b.left && syllable(&chars[a.at + a.len..b.at])
}

/// Is there such a part right after the marks at `k`?
fn part_follows(chars: &[char], all: &[Marks], k: usize) -> bool {
    all.get(k + 1)
        .is_some_and(|m| m.inside && is_part(chars, &all[k], m))
}

/// Which of the `open` marks the ones at `k` close: the nearest that fits,
/// and one before a word sooner than one inside a word. In doubt none: a star
/// too many in a book is seen, and a letter too few in a word isn't.
fn opener(chars: &[char], all: &[Marks], open: &[usize], k: usize, ahead: usize) -> Option<usize> {
    let shut = &all[k];
    let near = |inside: bool| {
        open.iter()
            .enumerate()
            .rev()
            .take(FAR)
            .map(|(at, &o)| (at, &all[o]))
            .filter(move |(_, o)| o.c == shut.c && o.inside == inside)
    };
    // Markdown's own rule for telling ** from two *.
    let pair = |o: &Marks| {
        let both = (o.opens && o.closes) || (shut.opens && shut.closes);
        !both || !(o.len + shut.len).is_multiple_of(3) || o.len.is_multiple_of(3)
    };

    if shut.inside
        && let Some((at, _)) = near(true).find(|(_, o)| is_part(chars, o, shut))
    {
        return Some(at);
    }
    let total: usize = near(false).map(|(_, o)| o.left).sum();
    if ahead > 0 && ahead == total {
        // In "*What the f**k*" and "*Mr. D** said*" the stars in the middle
        // are the word's own: the end that fits is still to come.
        let its_own = if shut.inside {
            !part_follows(chars, all, k)
        } else {
            shut.left != total
        };
        if its_own {
            return None;
        }
    }
    near(false)
        .find(|(_, o)| {
            // Many languages put an ending right after the marked words:
            // "*Die Zeit*s". Not so in "*sshole said f*ck".
            let word = chars[..shut.at]
                .iter()
                .rposition(|c| c.is_whitespace())
                .map_or(0, |n| n + 1);
            pair(o)
                && (!shut.inside
                    || o.spaces == shut.spaces
                    || syllable(&chars[word..shut.at])
                    || chars[word..shut.at].iter().all(|c| c.is_uppercase()))
        })
        .or_else(|| {
            near(true).find(|(_, o)| {
                // Some have no spaces, and no capitals either.
                let was = chars[o.at - 1];
                let glued = was.is_alphabetic() && !was.is_lowercase() && !was.is_uppercase();
                pair(o) && (glued || o.again || is_part(chars, o, shut))
            })
        })
        .map(|(at, _)| at)
}

/// The words of a paragraph, without its marks.
pub(crate) fn plain(s: &str) -> String {
    inline(s).into_iter().map(|r| r.text).collect()
}

/// These runs as a line of Markdown: the opposite of [`inline`], for words
/// that come from a program with real italics. Every letter is kept. Where
/// marks can't say what is in italics (a comma, three letters of a word),
/// they say the nearest thing they can.
pub(crate) fn written(runs: &[Run]) -> String {
    let mut line = Styled::of(runs);
    let mut escaped = false;
    // Each turn mends one place, so this ends; a page of odd places is given
    // up all at once.
    for _ in 0..64 {
        let out = line.marked(escaped);
        let Some(at) = line.misread(&out) else {
            return out;
        };
        if !escaped && line.chars.iter().any(|c| matches!(c.0, '*' | '_')) {
            escaped = true;
        } else if !line.mend(at) {
            break;
        }
    }
    for c in &mut line.chars {
        c.1 = PLAIN;
    }
    line.marked(true)
}

/// Italic, bold.
type Style = [bool; 2];
const PLAIN: Style = [false; 2];

/// A line, letter by letter.
struct Styled {
    chars: Vec<(char, Style)>,
}

impl Styled {
    fn of(runs: &[Run]) -> Styled {
        let mut chars: Vec<(char, Style)> = runs
            .iter()
            .flat_map(|r| r.text.chars().map(|c| (c, [r.italic, r.bold])))
            .collect();
        // Nobody sees a space or a comma in italics. They go with the word
        // before them if the one after is the same, or if they touch it.
        let letter = |c: char| c.is_alphanumeric();
        let mut i = 0;
        while i < chars.len() {
            if letter(chars[i].0) {
                i += 1;
                continue;
            }
            let end = (i..chars.len())
                .find(|&k| letter(chars[k].0))
                .unwrap_or(chars.len());
            let before = i.checked_sub(1).map_or(PLAIN, |k| chars[k].1);
            let after = chars.get(end).map_or(PLAIN, |c| c.1);
            for kind in [0, 1] {
                let both = before[kind] && after[kind];
                // The signs that touch the word before, and those that touch
                // the word after, keep what the writer gave them.
                let left = (i..end)
                    .take_while(|&k| {
                        before[kind] && chars[k].1[kind] && !chars[k].0.is_whitespace()
                    })
                    .last();
                let right = (i..end)
                    .rev()
                    .take_while(|&k| after[kind] && chars[k].1[kind] && !chars[k].0.is_whitespace())
                    .last();
                // One plain sign between two words in italics ends the first.
                let apart = (i..end).any(|k| !chars[k].1[kind] && !chars[k].0.is_whitespace());
                for (k, c) in chars[i..end]
                    .iter_mut()
                    .enumerate()
                    .map(|(n, c)| (i + n, c))
                {
                    c.1[kind] = (both && !apart)
                        || left.is_some_and(|l| k <= l)
                        || right.is_some_and(|r| k >= r);
                }
            }
            i = end;
        }
        Styled { chars }
    }

    /// The line with its marks, and with a backslash before the stars that
    /// aren't marks when they are `escaped`.
    fn marked(&self, escaped: bool) -> String {
        let mut out = String::new();
        // What is open, the outer one first: 0 italic, 1 bold.
        let mut open: Vec<usize> = Vec::new();
        const MARKS: [&str; 2] = ["*", "**"];
        for (i, &(c, style)) in self.chars.iter().enumerate() {
            while open.iter().any(|&k| !style[k]) {
                out.push_str(MARKS[open.pop().unwrap()]);
            }
            // No mark opens at a space: the word after it opens it again.
            let mut begin: Vec<usize> = (0..2)
                .filter(|k| style[*k] && !open.contains(k) && !c.is_whitespace())
                .collect();
            // The one that goes on for longer goes around the other.
            let lasts = |k: usize| self.chars[i..].iter().take_while(|c| c.1[k]).count();
            begin.sort_by_key(|&k| (std::cmp::Reverse(lasts(k)), std::cmp::Reverse(k)));
            for k in begin {
                out.push_str(MARKS[k]);
                open.push(k);
            }
            let next = self.chars.get(i + 1);
            let sign_next = next.is_some_and(|n| n.0.is_ascii_punctuation() || n.1 != style)
                || (next.is_none() && !open.is_empty());
            // Two of these would begin a note, and hide the rest of the line.
            let note = c == '%' && i > 0 && self.chars[i - 1].0 == '%';
            if (c == '\\' && sign_next) || (escaped && matches!(c, '*' | '_')) || note {
                out.push('\\');
            }
            out.push(c);
        }
        while let Some(k) = open.pop() {
            out.push_str(MARKS[k]);
        }
        // "# 5 was alive" is no heading here, and "> 5" is no quotation.
        let start = out.len() - out.trim_start().len();
        let hashes = out[start..].bytes().take_while(|&b| b == b'#').count();
        let heading = (1..=6).contains(&hashes) && out[start + hashes..].starts_with(' ');
        if heading || out[start..].starts_with('>') {
            out.insert(start, '\\');
        }
        out
    }

    /// The first letter that `line` doesn't show as it is here.
    fn misread(&self, line: &str) -> Option<usize> {
        let read = inline(line);
        let mut read = read
            .iter()
            .flat_map(|r| r.text.chars().map(|c| (c, [r.italic, r.bold])));
        for (i, &(c, style)) in self.chars.iter().enumerate() {
            let same = |r: (char, Style)| r.0 == c && (r.1 == style || c.is_whitespace());
            if !read.next().is_some_and(same) {
                return Some(i);
            }
        }
        read.next().map(|_| self.chars.len().saturating_sub(1))
    }

    /// Give the styled letters nearest to `at` a style that marks can say:
    /// their whole word, or none. False when there are none left.
    fn mend(&mut self, at: usize) -> bool {
        let styled = |c: &(char, Style)| c.1 != PLAIN;
        let Some(near) = (at..self.chars.len())
            .find(|&k| styled(&self.chars[k]))
            .into_iter()
            .chain((0..at).rev().find(|&k| styled(&self.chars[k])))
            .min_by_key(|k| k.abs_diff(at))
        else {
            return false;
        };
        let style = self.chars[near].1;
        let start = (0..near)
            .rev()
            .find(|&k| self.chars[k].1 != style)
            .map_or(0, |k| k + 1);
        let end = (near..self.chars.len())
            .find(|&k| self.chars[k].1 != style)
            .unwrap_or(self.chars.len());
        let gap = |c: &(char, Style)| !c.0.is_alphanumeric();
        let from = (0..start)
            .rev()
            .find(|&k| gap(&self.chars[k]))
            .map_or(0, |k| k + 1);
        let to = (end..self.chars.len())
            .find(|&k| gap(&self.chars[k]))
            .unwrap_or(self.chars.len());
        let whole = from == start && to == end;
        let words = self.chars[start..end].iter().any(|c| c.0.is_alphanumeric());
        for c in &mut self.chars[from..to] {
            c.1 = if whole || !words { PLAIN } else { style };
        }
        true
    }
}

/// The level and the words of a Markdown heading. `## The Door ##` is The
/// Door, and `# A Song in C#` keeps its last sign.
pub(crate) fn heading(line: &str) -> Option<(u8, &str)> {
    let t = line.trim();
    let level = t.bytes().take_while(|&b| b == b'#').count();
    if !(1..=6).contains(&level) || !t[level..].starts_with(' ') {
        return None;
    }
    let text = t[level..].trim();
    let open = text.trim_end_matches('#');
    let text = if open.is_empty() || open.ends_with(' ') {
        open.trim_end()
    } else {
        text
    };
    Some((level as u8, text))
}

/// A line that only says "here the scene ends": `#` (how a manuscript does
/// it), `***`, `* * *`, `---`, `~`, `§`, `⁂` and the like. A few on a line are
/// always a break; one dash alone could be the start of a list or of a line
/// of dialogue.
pub fn is_scene_break(line: &str) -> bool {
    // Other programs write a lone `#` or `*` as `\#`, `\*`.
    let marks = || line.chars().filter(|c| !c.is_whitespace() && *c != '\\');
    let (mut count, mut hashes) = (0, 0);
    for c in marks() {
        match c {
            '#' => hashes += 1,
            '*' | '~' | '_' | '§' | '⁂' | '•' | '·' | '-' | '–' | '—' | '=' => {}
            _ => return false,
        }
        count += 1;
    }
    match count {
        0 => false,
        1 => !marks().all(|c| matches!(c, '_' | '•' | '·' | '-' | '–' | '—' | '=')),
        _ => count >= 3 || hashes == count,
    }
}

/// `text` with only the words of its `[[links]]`, as a reader sees it: what
/// the writer put after the bar, or the `name` of what the link leads to.
pub fn without_links<'t>(text: &'t str, name: impl Fn(&str) -> String) -> Cow<'t, str> {
    let mut out = String::new();
    let mut done = 0;
    let mut from = 0;
    while let Some(start) = text[from..].find("[[").map(|n| from + n) {
        from = start + 2;
        // Not past the end of the line, and the innermost pair of brackets.
        let line = text[from..].find('\n').map_or(text.len(), |n| from + n);
        let Some(end) = text[from..line].find("]]").map(|n| from + n) else {
            continue;
        };
        if let Some(n) = text[from..end].rfind("[[") {
            from += n;
            continue;
        }
        let (target, label) = text[from..end]
            .split_once('|')
            .unwrap_or((&text[from..end], ""));
        let place = target.split('#').next().unwrap_or_default().trim();
        let shown = match label.trim() {
            "" if place.is_empty() => continue,
            "" => name(place.strip_suffix(".md").unwrap_or(place)),
            label => label.to_string(),
        };
        // `![[…]]` puts a picture there in other programs: not a link.
        let picture = text[..start]
            .strip_suffix('!')
            .is_some_and(|t| t.is_empty() || t.ends_with(char::is_whitespace));
        if picture {
            continue;
        }
        out.push_str(&text[done..start]);
        out.push_str(&shown);
        done = end + 2;
        from = done;
    }
    if done == 0 {
        return Cow::Borrowed(text);
    }
    out.push_str(&text[done..]);
    Cow::Owned(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dice::many;

    /// The runs, with tags a person can read.
    fn shown(s: &str) -> String {
        inline(s)
            .into_iter()
            .map(|r| match (r.italic, r.bold) {
                (false, false) => r.text,
                (true, false) => format!("<i>{}</i>", r.text),
                (false, true) => format!("<b>{}</b>", r.text),
                (true, true) => format!("<bi>{}</bi>", r.text),
            })
            .collect()
    }

    #[test]
    fn italics_and_bold_as_people_type_them() {
        for (typed, want) in [
            (
                "a *b* _c_ **d** __e__",
                "a <i>b</i> <i>c</i> <b>d</b> <b>e</b>",
            ),
            ("***both***", "<bi>both</bi>"),
            (
                "**bold *and italic* too**",
                "<b>bold </b><bi>and italic</bi><b> too</b>",
            ),
            (
                "*italic **and bold** too*",
                "<i>italic </i><bi>and bold</bi><i> too</i>",
            ),
            ("**bold *and italic***", "<b>bold </b><bi>and italic</bi>"),
            ("**bold***italic*", "<b>bold</b><i>italic</i>"),
            ("*One.* *Two.*_Three._", "<i>One.</i> <i>Two.Three.</i>"),
            ("*a *b* c*", "<i>a b c</i>"),
            // Quotes, dashes and brackets on either side.
            ("“*Now*,” she said", "“<i>Now</i>,” she said"),
            ("*“Now,”* she said", "<i>“Now,”</i> she said"),
            ("\"*Now,*\" and '*no*'", "\"<i>Now,</i>\" and '<i>no</i>'"),
            ("*\"Now,\"* and *'no'*", "<i>\"Now,\"</i> and <i>'no'</i>"),
            (
                "»*Hallo,*« sagte er, »**Hallo**«",
                "»<i>Hallo,</i>« sagte er, »<b>Hallo</b>«",
            ),
            ("(*sic*) *(sic)*", "(<i>sic</i>) <i>(sic)</i>"),
            ("He—*never*—and *no—*", "He—<i>never</i>—and <i>no—</i>"),
            ("*—No* … *…and then*", "<i>—No</i> … <i>…and then</i>"),
            (
                "(*…and then*) “*…and then*”",
                "(<i>…and then</i>) “<i>…and then</i>”",
            ),
            (
                "*’Tis true*, rock *’n’* roll",
                "<i>’Tis true</i>, rock <i>’n’</i> roll",
            ),
            (
                "l’*amour*, the *Times*’s, *A*/*B*",
                "l’<i>amour</i>, the <i>Times</i>’s, <i>A</i>/<i>B</i>",
            ),
            // Part of a word, and an ending after the marked words.
            ("un*fucking*believable", "un<i>fucking</i>believable"),
            ("*un*believable, she said", "<i>un</i>believable, she said"),
            (
                "It's un*real*! Ab*so*lutely.",
                "It's un<i>real</i>! Ab<i>so</i>lutely.",
            ),
            (
                "*She was un*real*ly good*",
                "<i>She was un</i>real<i>ly good</i>",
            ),
            (
                "*Lusitania*s, *Die Zeit*s, *GQ*s",
                "<i>Lusitania</i>s, <i>Die Zeit</i>s, <i>GQ</i>s",
            ),
            (
                "*Sota ja rauha*ssa on *hyvä*",
                "<i>Sota ja rauha</i>ssa on <i>hyvä</i>",
            ),
            (
                "他说*你好*吧，*很 好*！",
                "他说<i>你好</i>吧，<i>很 好</i>！",
            ),
            ("今天*很 好*吧", "今天<i>很 好</i>吧"),
            // Marks that aren't there to mark anything.
            ("5 * 3 = 15, 5*3 and 2*3*4", "5 * 3 = 15, 5*3 and 2*3*4"),
            ("an *unclosed star", "an *unclosed star"),
            ("an unopened* one", "an unopened* one"),
            (
                "the king* and *his* queen*",
                "the king* and <i>his</i> queen*",
            ),
            (
                "snake_case_name _snake_case_",
                "snake_case_name <i>snake_case</i>",
            ),
            (r"\*not\* italic", "*not* italic"),
            (
                "Mr. ___, “___” and \"___\" and \"___\"",
                "Mr. ___, “___” and \"___\" and \"___\"",
            ),
            ("* a list, * of * two *", "* a list, * of * two *"),
            ("** and ****", "** and ****"),
        ] {
            assert_eq!(shown(typed), want, "{typed}");
        }
    }

    /// A word that isn't spelled out is printed the way it's typed.
    #[test]
    fn stars_that_stand_for_letters_stay() {
        for typed in [
            "What the f**k, you f**king idiot",
            "f**k this sh**",
            "G*d and h*ll",
            "a b***h and a b*stard",
            "B*st*rd! M*th*rf*ck*r! A**h*le! Sh*t*",
            "D**n it, said Mr. B**** of ****shire",
            "He was a *sshole, that f*cking man",
        ] {
            assert_eq!(shown(typed), typed);
        }
        for (typed, want) in [
            (
                "*What the f**k*, he thought",
                "<i>What the f**k</i>, he thought",
            ),
            (
                "**What the f**k**, he thought",
                "<b>What the f**k</b>, he thought",
            ),
            (
                "*What the f***, he thought*",
                "<i>What the f***, he thought</i>",
            ),
            ("*What the f***!*", "<i>What the f***!</i>"),
            ("*F**k you*, *f*ck you*", "<i>F**k you</i>, <i>f*ck you</i>"),
            ("*F*ck this sh*t*", "<i>F*ck this sh*t</i>"),
            ("*That b*st*rd did it*", "<i>That b*st*rd did it</i>"),
            ("*Oh sh*t*, he said", "<i>Oh sh*t</i>, he said"),
            ("_Mr. D__ said_ no", "<i>Mr. D__ said</i> no"),
            (r"*What the f\*\*k*", "<i>What the f**k</i>"),
        ] {
            assert_eq!(shown(typed), want, "{typed}");
        }
    }

    #[test]
    fn a_line_of_marks_is_a_scene_break() {
        for line in [
            "#",
            "\\#",
            "##",
            "###",
            "# # #",
            "***",
            "* * *",
            "\\* \\* \\*",
            "*",
            "---",
            "- - -",
            "___",
            "~",
            "~~~",
            "~ ~ ~",
            "§",
            "§ § §",
            "⁂",
            "• • •",
            "· · ·",
            "— — —",
            "=====",
            "----------------------------------------",
            "  * * *  ",
            "*\u{a0}*\u{a0}*",
            "~*~",
        ] {
            assert!(is_scene_break(line), "{line:?}");
        }
        for line in [
            "", " ", "-", "—", "--", "...", "…", "?!", "\"—\"", "# A", "* A line", "- - no", "\\",
            "_", "•", "=", "**", "__", "1.", "* 1 *",
        ] {
            assert!(!is_scene_break(line), "{line:?}");
        }
    }

    fn run(text: &str, style: &str) -> Run {
        Run {
            text: text.into(),
            italic: style.contains('i'),
            bold: style.contains('b'),
        }
    }

    #[test]
    fn marks_typed_in_a_word_file_become_what_they_say() {
        let run = |text: &str, italic, bold| Run {
            text: text.to_string(),
            italic,
            bold,
        };
        let plain = |text: &str| run(text, false, false);
        for (runs, want) in [
            // Typed the old way, in a program that has italics of its own.
            (
                vec![plain("Say *no* now.")],
                vec![plain("Say "), run("no", true, false), plain(" now.")],
            ),
            // Across two pieces, one of them bold already.
            (
                vec![plain("*Say "), run("no", false, true), plain("* now.")],
                vec![
                    run("Say ", true, false),
                    run("no", true, true),
                    plain(" now."),
                ],
            ),
            // These are only signs.
            (vec![plain("5 * 3 * 2")], vec![plain("5 * 3 * 2")]),
            (
                vec![plain("f**k, C:\\*.txt")],
                vec![plain("f**k, C:\\*.txt")],
            ),
            (vec![plain("\\*no\\*")], vec![plain("\\*no\\*")]),
            (vec![run("so", true, false)], vec![run("so", true, false)]),
        ] {
            assert_eq!(typed_marks(&runs), want, "{runs:?}");
        }
    }

    #[test]
    fn styled_words_get_the_marks_that_say_it() {
        let cases: [(&[(&str, &str)], &str); 27] = [
            (
                &[("It was ", ""), ("very ", "i"), ("late.", "")],
                "It was *very* late.",
            ),
            (&[("Yes,", "i"), ("” she said", "")], "*Yes,*” she said"),
            (&[("Yes", "i"), (",” she said", "")], "*Yes*,” she said"),
            // Nobody sees these in italics.
            (
                &[("Yes", ""), (",", "i"), (" she said", "")],
                "Yes, she said",
            ),
            (&[("Yes", ""), (" ", "i"), ("no", "")], "Yes no"),
            (&[("…", "b")], "…"),
            // A program cuts one stretch in many.
            (&[("a", "i"), (" ", ""), ("b", "i"), (" c", "i")], "*a b c*"),
            (&[("a ", "i"), ("— ", ""), ("b", "i")], "*a* — *b*"),
            (
                &[("bold ", "b"), ("both", "bi"), (" bold", "b")],
                "**bold *both* bold**",
            ),
            (&[("both", "bi"), (" italic", "i")], "***both** italic*"),
            (&[("both", "bi"), (" bold", "b")], "***both* bold**"),
            (&[("un", ""), ("real", "i"), ("ly", "")], "un*real*ly"),
            (&[("s", "i"), ("tring", "")], "*s*tring"),
            // Marks can't say this, so they say the whole word.
            (&[("le", ""), ("t", "i"), ("ter", "")], "*letter*"),
            // Stars of the writer's own.
            (&[("f**k ", ""), ("him", "i")], "f**k *him*"),
            (&[("*sigh*", "")], "\\*sigh\\*"),
            (&[("5*3 and a_b_c", "")], "5*3 and a_b_c"),
            (&[("C:\\Lamps\\ and \\!", "")], "C:\\Lamps\\ and \\\\!"),
            (&[("back\\", "i"), (" slash", "")], "*back\\\\* slash"),
            (&[("", "i")], ""),
            // One stretch begins before the other ends.
            (
                &[("bold ", "b"), ("both, ", "bi"), ("italic", "i")],
                "**bold *both,*** *italic*",
            ),
            (
                &[("italic ", "i"), ("both ", "bi"), ("bold.", "b")],
                "*italic **both*** **bold.**",
            ),
            // Not a note, not a heading, not a quotation.
            (&[("100%% sure", "")], "100%\\% sure"),
            (&[("# 5 was alive", "")], "\\# 5 was alive"),
            (&[("> 5", "")], "\\> 5"),
            (&[("#5 was alive", "")], "#5 was alive"),
            (&[("漢字", "i"), ("です", "")], "*漢字*です"),
        ];
        for (runs, want) in cases {
            let runs: Vec<Run> = runs.iter().map(|(t, s)| run(t, s)).collect();
            assert_eq!(written(&runs), want);
        }
    }

    #[test]
    fn styled_words_read_back_as_they_were() {
        const BITS: [&str; 29] = [
            "lamp", "a", "Oren", "st", "ly", "ü", "漢", "7", " ", " ", " ", ",", ".", "“", "”",
            "’", "—", "…", "!", "*", "**", "_", "\\", "(", ")", "-", "%", "#", ">",
        ];
        many(100_000, |seed, d| {
            let mut runs: Vec<Run> = (0..1 + d.below(6))
                .map(|_| {
                    let text = (0..1 + d.below(5))
                        .map(|_| *d.pick(&BITS))
                        .collect::<String>();
                    run(&text, d.pick(&["", "", "i", "b", "bi"]))
                })
                .collect();
            let words: String = runs.iter().map(|r| r.text.as_str()).collect();
            let line = written(&runs);
            assert_eq!(plain(&line), words, "seed {seed}: {runs:?} became {line:?}");
            assert!(
                !line.contains("%%"),
                "seed {seed}: {runs:?} became {line:?}"
            );
            // Whole words with nothing odd in them keep every style.
            for r in &mut runs {
                r.text = (0..1 + d.below(3))
                    .map(|_| *d.pick(&["Oren ", "lamp, ", "der ", "7 "]))
                    .collect();
            }
            let line = written(&runs);
            let styles = |runs: &[Run]| -> Vec<(char, bool, bool)> {
                runs.iter()
                    .flat_map(|r| r.text.chars().map(|c| (c, r.italic, r.bold)))
                    .filter(|c| c.0.is_alphanumeric())
                    .collect()
            };
            assert_eq!(
                styles(&inline(&line)),
                styles(&runs),
                "seed {seed}: {runs:?} became {line:?}"
            );
        });
    }
}
