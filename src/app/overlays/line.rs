//! One-line boxes: the keys they all take the same way, and the caret they
//! draw. A name, a synopsis or a search can be mended in the middle instead
//! of rubbed out from the end.

use super::*;

/// What a box does with a key. `caret` is the place in `buf`, counted in
/// characters; `None` is the end, where typing starts. True when the key was
/// one of the box's own (typing, `←` `→`, `Home`, `End`, `Backspace`,
/// `Delete`), whether or not it changed anything.
pub(crate) fn edit(
    buf: &mut String,
    caret: &mut Option<usize>,
    key: Key,
    cap: usize,
    takes: impl Fn(char) -> bool,
) -> bool {
    let len = buf.chars().count();
    let at = caret.unwrap_or(len).min(len);
    let byte = |s: &str, i: usize| s.char_indices().nth(i).map_or(s.len(), |(b, _)| b);
    let to = match key {
        Key::Char(c) if !c.is_control() && takes(c) => {
            if len < cap {
                buf.insert(byte(buf, at), c);
                at + 1
            } else {
                at
            }
        }
        Key::Backspace if at > 0 => {
            buf.remove(byte(buf, at - 1));
            at - 1
        }
        Key::Delete if at < len => {
            buf.remove(byte(buf, at));
            at
        }
        Key::Backspace | Key::Delete => at,
        Key::Left => at.saturating_sub(1),
        Key::Right => (at + 1).min(len),
        Key::Home => 0,
        Key::End => len,
        _ => return false,
    };
    *caret = (to < buf.chars().count()).then_some(to);
    true
}

/// A number typed on a row, kept in threes as it grows ("80,000"), with the
/// caret between the same digits. The first digit typed on a `fresh` one takes
/// its place, the way typing over something picked does.
pub(crate) fn number(
    buf: &mut String,
    caret: &mut Option<usize>,
    key: Key,
    most: usize,
    fresh: &mut bool,
) -> bool {
    if *fresh && matches!(key, Key::Char(c) if c.is_ascii_digit()) {
        buf.clear();
        *caret = None;
    }
    let chars: Vec<char> = buf.chars().collect();
    let at = caret.unwrap_or(chars.len()).min(chars.len());
    // The commas come and go, so the place is kept as the digits after it.
    let mut after = chars[at..].iter().filter(|c| c.is_ascii_digit()).count();
    let mut digits: String = chars.iter().filter(|c| c.is_ascii_digit()).collect();
    let here = digits.len() - after;
    match key {
        Key::Char(c) if c.is_ascii_digit() => {
            if digits.len() < most {
                digits.insert(here, c);
            }
        }
        Key::Backspace if here > 0 => {
            digits.remove(here - 1);
        }
        Key::Delete if after > 0 => {
            digits.remove(here);
            after -= 1;
        }
        Key::Backspace | Key::Delete => {}
        Key::Left => after = (after + 1).min(digits.len()),
        Key::Right => after = after.saturating_sub(1),
        Key::Home => after = digits.len(),
        Key::End => after = 0,
        _ => return false,
    }
    *fresh = false;
    *buf = in_threes(&digits);
    *caret = buf
        .char_indices()
        .rev()
        .filter(|(_, c)| c.is_ascii_digit())
        .take(after)
        .last()
        .map(|(i, _)| i);
    true
}

/// "80000" as "80,000"; anything that isn't a plain number stays as it is.
pub(crate) fn in_threes(buf: &str) -> String {
    figure(buf).map_or_else(|| buf.to_string(), crate::text::thousands)
}

/// The number in a field, commas and all; `None` when there isn't one.
pub(crate) fn figure(buf: &str) -> Option<usize> {
    buf.replace(',', "").trim().parse().ok()
}

/// The box's words with the caret drawn in them, in at most `room` columns:
/// the view slides along so the caret always shows. At the end the caret is
/// the block it always was; inside the words it sits on its letter.
pub(crate) fn spans(
    buf: &str,
    caret: Option<usize>,
    room: usize,
    words: Style,
    t: &Theme,
) -> Vec<Span<'static>> {
    use unicode_segmentation::UnicodeSegmentation;
    let groups: Vec<_> = buf.graphemes(true).collect();
    let byte = caret
        .and_then(|i| buf.char_indices().nth(i))
        .map_or(buf.len(), |(b, _)| b);
    let at = buf
        .grapheme_indices(true)
        .position(|(b, g)| byte < b + g.len())
        .unwrap_or(groups.len());
    let current = groups.get(at).copied().unwrap_or("█");
    let mut used = Span::raw(current).width();
    if used > room || room == 0 {
        return vec![Span::styled(
            "█".repeat(room.min(1)),
            Style::default().fg(t.accent),
        )];
    }
    let mut start = at;
    while start > 0 {
        let width = Span::raw(groups[start - 1]).width();
        if used + width > room {
            break;
        }
        used += width;
        start -= 1;
    }
    let mut end = (at + 1).min(groups.len());
    while end < groups.len() {
        let width = Span::raw(groups[end]).width();
        if used + width > room {
            break;
        }
        used += width;
        end += 1;
    }
    let mut out = vec![Span::styled(groups[start..at].concat(), words)];
    if at == groups.len() {
        out.push(Span::styled("█", Style::default().fg(t.accent)));
    } else {
        out.push(Span::styled(
            current.to_owned(),
            Style::default().fg(t.sel).bg(t.accent),
        ));
        out.push(Span::styled(groups[at + 1..end].concat(), words));
    }
    out
}

/// For a box whose words wrap over several rows: the same words with the
/// caret marked in them, a thin bar before its letter or the block at the end.
pub(crate) fn marked(buf: &str, caret: Option<usize>) -> String {
    let len = buf.chars().count();
    match caret.filter(|&at| at < len) {
        Some(at) => {
            let cut = buf.char_indices().nth(at).map_or(buf.len(), |(b, _)| b);
            format!("{}▏{}", &buf[..cut], &buf[cut..])
        }
        None => format!("{buf}█"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn typed(start: &str, keys: &[Key]) -> (String, Option<usize>) {
        let (mut buf, mut caret) = (start.to_string(), None);
        for k in keys {
            edit(&mut buf, &mut caret, *k, 60, |_| true);
        }
        (buf, caret)
    }

    #[test]
    fn a_number_keeps_its_commas_and_the_caret_its_place() {
        use Key::{Backspace, Char, Delete, End, Home, Left, Right};
        let (mut buf, mut caret, mut fresh) = ("80,000".to_string(), None, true);
        let mut press = |keys: &[Key]| {
            for &k in keys {
                number(&mut buf, &mut caret, k, 7, &mut fresh);
            }
            let mut shown = buf.clone();
            shown.insert(caret.unwrap_or(buf.len()), '|');
            shown
        };
        assert_eq!(press(&[Left]), "80,00|0", "an arrow keeps what's there");
        assert_eq!(press(&[Char('5')]), "800,05|0");
        assert_eq!(press(&[Left, Left, Backspace]), "80,|050");
        assert_eq!(press(&[Home, Delete]), "|50", "no noughts in front");
        assert_eq!(press(&[Right, Char('1'), Char('2'), Char('3')]), "51,23|0");
        assert_eq!(press(&[End, Char('4'), Char('5')]), "5,123,045|");
        assert_eq!(press(&[Char('6'), Char('x')]), "5,123,045|", "seven digits");

        // Typing over one that was just come to takes its place.
        let (mut buf, mut caret, mut fresh) = ("80,000".to_string(), None, true);
        number(&mut buf, &mut caret, Char('9'), 7, &mut fresh);
        number(&mut buf, &mut caret, Char('0'), 7, &mut fresh);
        assert_eq!((buf.as_str(), caret, fresh), ("90", None, false));
    }

    #[test]
    fn a_name_is_mended_in_the_middle() {
        // "Chaptr One": back five, put the e in.
        let back = [Key::Left; 5];
        let (buf, caret) = typed("Chaptr One", &[&back[..], &[Key::Char('e')]].concat());
        assert_eq!(buf, "Chapter One");
        assert_eq!(caret, Some(6));
        let (buf, _) = typed("Chapter Onee", &[Key::Left, Key::Backspace]);
        assert_eq!(buf, "Chapter One");
        let (buf, caret) = typed("xChapter", &[Key::Home, Key::Delete]);
        assert_eq!((buf.as_str(), caret), ("Chapter", Some(0)));
        // Past either end nothing happens, and nothing breaks.
        let (buf, caret) = typed(
            "é",
            &[Key::Left, Key::Left, Key::Backspace, Key::End, Key::Delete],
        );
        assert_eq!((buf.as_str(), caret), ("é", None));
    }

    #[test]
    fn a_full_box_takes_no_more_and_a_number_box_only_digits() {
        let (mut buf, mut caret) = ("12".to_string(), None);
        assert!(!edit(&mut buf, &mut caret, Key::Char('x'), 3, |c| c
            .is_ascii_digit()));
        edit(&mut buf, &mut caret, Key::Char('3'), 3, |c| {
            c.is_ascii_digit()
        });
        edit(&mut buf, &mut caret, Key::Char('4'), 3, |c| {
            c.is_ascii_digit()
        });
        assert_eq!(buf, "123");
    }

    #[test]
    fn the_view_slides_to_keep_the_caret_in_sight() {
        let t = crate::theme::presets().remove(0);
        let shown = |caret| {
            spans("abcdefghij", caret, 5, Style::default(), &t)
                .iter()
                .map(|s| s.content.to_string())
                .collect::<String>()
        };
        assert_eq!(shown(None), "ghij█");
        assert_eq!(shown(Some(0)), "abcde");
        assert_eq!(shown(Some(7)), "defgh");
    }
}
