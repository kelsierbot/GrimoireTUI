//! Fitting words into columns. A terminal gives a letter like 山 two columns
//! and an accent on its own none, so everything here counts columns, never
//! letters: a title in Japanese lines up like one in English.

use unicode_segmentation::UnicodeSegmentation;
use unicode_width::UnicodeWidthStr;

/// How many columns `s` takes on the screen.
pub(crate) fn width(s: &str) -> usize {
    UnicodeWidthStr::width(s)
}

/// `s` in `room` columns, with … at the end if some of it had to go.
pub(crate) fn truncate(s: &str, room: usize) -> String {
    if width(s) <= room {
        return s.to_string();
    }
    let mut out = head(s, room.saturating_sub(1));
    // "Chapter One …" reads as a slip; "Chapter One…" reads as more to come.
    out.truncate(out.trim_end().len());
    if room > 0 {
        out.push('…');
    }
    out
}

/// The start of `s`, as much as `room` columns hold.
fn head(s: &str, room: usize) -> String {
    let mut out = String::new();
    let mut used = 0;
    for g in s.graphemes(true) {
        used += width(g);
        if used > room {
            break;
        }
        out.push_str(g);
    }
    out
}

/// The end of `s`, with … in front if some of it had to go: for a path,
/// where the end is what tells two apart.
pub(crate) fn tail(s: &str, room: usize) -> String {
    if width(s) <= room {
        return s.to_string();
    }
    let mut out: Vec<&str> = Vec::new();
    let mut used = 1;
    for g in s.graphemes(true).rev() {
        used += width(g);
        if used > room {
            break;
        }
        out.push(g);
    }
    out.push("…");
    out.reverse();
    out.concat()
}

/// `s` cut or filled with spaces to exactly `room` columns.
pub(crate) fn pad(s: &str, room: usize) -> String {
    let mut out = truncate(s, room);
    let short = room.saturating_sub(width(&out));
    out.extend(std::iter::repeat_n(' ', short));
    out
}

/// Words over as many lines as they need, broken between words.
pub(crate) fn wrap_words(s: &str, room: usize) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut line = String::new();
    for word in s.split_whitespace() {
        if !line.is_empty() && width(&line) + 1 + width(word) > room {
            out.push(std::mem::take(&mut line));
        }
        if !line.is_empty() {
            line.push(' ');
        }
        line.push_str(word);
    }
    if !line.is_empty() {
        out.push(line);
    }
    out.into_iter().map(|l| truncate(&l, room)).collect()
}

/// 12,345.
pub(crate) fn thousands(n: usize) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// "84 KB", "1.2 MB".
pub(crate) fn size(bytes: u64) -> String {
    match bytes {
        b if b >= 1_048_576 => format!("{:.1} MB", b as f64 / 1_048_576.0),
        b if b >= 1024 => format!("{} KB", b / 1024),
        b => format!("{b} bytes"),
    }
}

/// "1 word", "2,345 words", "no scenes" is up to the caller.
pub(crate) fn count(n: usize, one: &str) -> String {
    let s = if n == 1 {
        ""
    } else if ["ch", "sh", "s", "x"].iter().any(|e| one.ends_with(e)) {
        "es"
    } else {
        "s"
    };
    format!("{} {one}{s}", thousands(n))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_cut_counts_columns_not_letters() {
        assert_eq!(truncate("The Lamp", 8), "The Lamp");
        assert_eq!(truncate("The Lamp", 7), "The La…");
        assert_eq!(truncate("The Lamp", 5), "The…", "no gap before the dots");
        assert_eq!(truncate("The Lamp", 0), "");
        // Two columns each: three fit in seven with the dots, not six.
        assert_eq!(truncate("山山山山山", 7), "山山山…");
        assert_eq!(width(&truncate("山山山山山", 6)), 5);
        // An accent typed as a mark of its own stays on its letter.
        assert_eq!(truncate("cafe\u{301}s at night", 5), "cafe\u{301}…");
        assert_eq!(tail("~/Documents/Books/Gravel", 11), "…oks/Gravel");
        assert_eq!(pad("山", 4), "山  ");
        assert_eq!(width(&pad("a longer name", 6)), 6);
    }

    #[test]
    fn a_line_breaks_between_words_and_never_runs_over() {
        assert_eq!(wrap_words("one two three", 7), ["one two", "three"]);
        assert_eq!(wrap_words("", 7), Vec::<String>::new());
        for room in 1..30 {
            for l in wrap_words("a lamp 山の家 was lit, at last, unquestionably", room) {
                assert!(width(&l) <= room, "{l:?} in {room}");
            }
        }
    }

    #[test]
    fn numbers_read_like_words_around_them() {
        assert_eq!(thousands(0), "0");
        assert_eq!(thousands(1234567), "1,234,567");
        assert_eq!(count(1, "word"), "1 word");
        assert_eq!(count(0, "word"), "0 words");
        assert_eq!(count(2500, "scene"), "2,500 scenes");
        assert_eq!(count(2, "match"), "2 matches");
    }
}
