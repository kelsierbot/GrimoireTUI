//! The front matter at the top of a file: `---`, lines of `key: value`, `---`.
//!
//! It's YAML, and other apps keep things of their own in it. Grimoire reads the
//! few keys it knows and changes only the *entry* it means to: a key at the
//! left edge with everything that hangs under it (a list, a text over several
//! lines). Every other line stays as it is, to the byte.

use std::ops::Range;

/// The front matter of a file and the text under it. A file without any is all
/// text; so is one whose first words stand between two rules.
pub(crate) fn split(raw: &str) -> (Option<&str>, &str) {
    let text = raw.strip_prefix('\u{feff}').unwrap_or(raw);
    let mut lines = text.split_inclusive('\n');
    let Some(first) = lines.next().filter(|l| is_rule(l)) else {
        return (None, text);
    };
    let mut at = first.len();
    for line in lines {
        if is_rule(line) {
            let front = &text[first.len()..at];
            if is_front_matter(front) {
                return (Some(front), &text[at + line.len()..]);
            }
            break;
        }
        at += line.len();
    }
    (None, text)
}

fn is_rule(line: &str) -> bool {
    line.trim_end_matches([' ', '\t', '\r', '\n']) == "---"
}

/// Is this a block of keys, or the first words of a story between two rules?
/// Every line has to be a key or belong to one. A key of several words
/// (`date created`) counts when the block has a key in small letters, so
/// `Ada Quill: Where were you?` stays on the page.
fn is_front_matter(front: &str) -> bool {
    let (mut keys, mut words, mut small) = (0, false, false);
    for line in front.lines() {
        if line.trim().is_empty() || line.trim_start().starts_with('#') {
            continue;
        }
        if keys > 0 && hangs(line) {
            continue;
        }
        let Some((key, _)) = key_of(line) else {
            return false;
        };
        keys += 1;
        words |= !key
            .chars()
            .all(|c| c.is_alphanumeric() || matches!(c, '_' | '-'));
        small |= key.starts_with(char::is_lowercase);
    }
    keys > 0 && (!words || small)
}

/// The key at the left edge of a line, and what stands after its colon.
fn key_of(line: &str) -> Option<(&str, &str)> {
    let ends = |rest: &str| rest.is_empty() || rest.starts_with(char::is_whitespace);
    if line.starts_with(['"', '\'']) {
        let end = 1 + line[1..].find(&line[..1])?;
        let rest = line[end + 1..].trim_start().strip_prefix(':')?;
        return (end > 1 && ends(rest)).then_some((&line[1..end], rest));
    }
    if line.starts_with(char::is_whitespace)
        || line.starts_with([
            ',', '[', ']', '{', '}', '#', '&', '*', '!', '|', '>', '%', '@', '`',
        ])
        || is_item(line)
    {
        return None;
    }
    let colon = line
        .match_indices(':')
        .map(|(i, _)| i)
        .find(|i| ends(&line[i + 1..]))?;
    let key = line[..colon].trim_end();
    // Longer than any name for a thing: a sentence with a colon in it.
    let named = !key.is_empty() && key.split_whitespace().count() <= 4;
    named.then_some((key, &line[colon + 1..]))
}

/// Does this line belong to the key above it?
fn hangs(line: &str) -> bool {
    line.starts_with([' ', '\t', ']', '}']) && !line.trim().is_empty() || is_item(line)
}

fn is_item(line: &str) -> bool {
    line.trim_start()
        .strip_prefix('-')
        .is_some_and(|rest| rest.is_empty() || rest.starts_with(char::is_whitespace))
}

struct Entry<'a> {
    /// What stands on the key's own line.
    value: &'a str,
    /// The remark after it, with the blank before the `#`.
    remark: &'a str,
    /// The lines that hang under it.
    under: &'a str,
    /// All of it, in the block.
    at: Range<usize>,
}

/// The first entry for `key`. Blank lines and remarks after it aren't part of
/// it.
fn entry<'a>(front: &'a str, key: &str) -> Option<Entry<'a>> {
    let mut found: Option<(&str, usize, Range<usize>)> = None;
    let mut at = 0;
    for line in front.split_inclusive('\n') {
        let end = at + line.len();
        let text = line.trim_end_matches(['\r', '\n']);
        match &mut found {
            None => {
                if let Some((_, value)) = key_of(text).filter(|(k, _)| *k == key) {
                    found = Some((value, end, at..end));
                }
            }
            Some((.., whole)) if hangs(text) => whole.end = end,
            Some(_) if text.trim().is_empty() || text.starts_with('#') => {}
            Some(_) => break,
        }
        at = end;
    }
    let (value, below, at) = found?;
    let under = &front[below..at.end];
    let (value, remark) = apart(value, !under.is_empty());
    Some(Entry {
        value,
        remark,
        under,
        at,
    })
}

/// A value, and the remark after it: `"The Lamp" # for now`. A `#` after words
/// without quotes is the writer's own (`She counts to #3`).
fn apart(value: &str, more_below: bool) -> (&str, &str) {
    let text = value.trim();
    let word = text.split([' ', '\t']).next().unwrap_or("");
    let end = if text.starts_with('#') && more_below {
        return ("", value.trim_end());
    } else if text.starts_with('[') {
        list_end(text)
    } else if is_block_sign(word) || is_yes_or_no(word) {
        Some(word.len())
    } else {
        quote_end(text)
    };
    let (value, rest) = text.split_at(end.unwrap_or(text.len()));
    if rest.starts_with([' ', '\t']) && rest.trim_start().starts_with('#') {
        (value, rest)
    } else {
        (text, "")
    }
}

fn is_yes_or_no(word: &str) -> bool {
    let word = word.to_lowercase();
    ["true", "false", "yes", "no", "on", "off"].contains(&word.as_str())
}

/// The value of `key` as one line of text, or `None` when it has none. A text
/// over several lines is joined, a list has a comma between its items.
pub fn get(front: &str, key: &str) -> Option<String> {
    let entry = entry(front, key)?;
    let value = entry.value;
    let text = if is_block_sign(value) {
        // Under `|` or `>` everything is text, whatever it starts with.
        let lines = entry.under.lines().map(str::trim);
        lines
            .filter(|l| !l.is_empty())
            .collect::<Vec<_>>()
            .join(" ")
    } else if value.is_empty() && lines_under(&entry).all(is_item) {
        items_under(&entry).collect::<Vec<_>>().join(", ")
    } else {
        unquote(&joined(&entry))
    };
    let text = one_line(&text);
    (!text.is_empty()).then_some(text)
}

/// Every item of a list, in either way of writing one. A plain text is a list
/// with commas in it.
pub(crate) fn list(front: &str, key: &str) -> Vec<String> {
    let Some(entry) = entry(front, key) else {
        return Vec::new();
    };
    if entry.value.is_empty() && lines_under(&entry).all(is_item) {
        return items_under(&entry).collect();
    }
    let text = joined(&entry);
    let items: Vec<String> = if text.starts_with('[') {
        let end = list_end(&text).map_or(text.len(), |end| end - 1);
        let items = commas(&text[1..end]).into_iter();
        items.map(|item| unquote(item.trim())).collect()
    } else {
        unquote(&text).split(',').map(str::to_owned).collect()
    };
    let items = items.iter().map(|item| one_line(item));
    items.filter(|item| !item.is_empty()).collect()
}

/// Where a list on one line ends: just after its `]`, but not one in quotes.
fn list_end(text: &str) -> Option<usize> {
    let mut at = 1;
    loop {
        let rest = &text[at..];
        at += rest.len() - rest.trim_start().len();
        at += quote_end(&text[at..]).unwrap_or(0);
        at += text[at..].find([',', ']'])? + 1;
        if text[..at].ends_with(']') {
            return Some(at);
        }
    }
}

/// `text` cut at its commas, but not at one inside quotes.
fn commas(text: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut rest = text;
    loop {
        let gap = rest.len() - rest.trim_start().len();
        let past = gap + quote_end(&rest[gap..]).unwrap_or(0);
        let Some(comma) = rest[past..].find(',').map(|i| past + i) else {
            out.push(rest);
            return out;
        };
        out.push(&rest[..comma]);
        rest = &rest[comma + 1..];
    }
}

/// The lines under a key that say something: no blank ones, no remarks.
fn lines_under<'a>(entry: &Entry<'a>) -> impl Iterator<Item = &'a str> + use<'a> {
    entry
        .under
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
}

fn items_under<'a>(entry: &Entry<'a>) -> impl Iterator<Item = String> + use<'a> {
    lines_under(entry)
        .map(|l| one_line(&unquote(l[1..].trim())))
        .filter(|item| !item.is_empty())
}

fn joined(entry: &Entry) -> String {
    std::iter::once(entry.value)
        .chain(lines_under(entry))
        .filter(|l| !l.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

/// `|`, `>-`, `|2+`: the text of this key is on the lines under it.
fn is_block_sign(value: &str) -> bool {
    let rest = value.strip_prefix(['|', '>']);
    rest.is_some_and(|rest| rest.bytes().all(|b| matches!(b, b'+' | b'-' | b'0'..=b'9')))
}

/// Set `key: value`. The key's old entry is replaced where it stands, and a
/// remark after it stays; without one, the new one goes at the end.
pub fn set(front: Option<&str>, key: &str, value: &str) -> String {
    let front = front.unwrap_or("");
    let value = one_line(value);
    let remark = entry(front, key).is_some_and(|old| !old.remark.is_empty());
    let line = if remark && !is_yes_or_no(&value) {
        // Without quotes, the remark would be read as part of it.
        format!("{key}: {}", quoted(&value))
    } else if value.is_empty() {
        format!("{key}:")
    } else {
        format!("{key}: {}", written(&value))
    };
    put(front, key, &[line])
}

/// Set `key` to a list, the way Obsidian writes one: `- item` under the key. An
/// empty list takes the key out.
pub fn set_list(front: Option<&str>, key: &str, items: &[String]) -> String {
    let items = items.iter().map(|i| one_line(i)).filter(|i| !i.is_empty());
    let mut lines: Vec<String> = items.map(|i| format!("  - {}", written(&i))).collect();
    if !lines.is_empty() {
        lines.insert(0, format!("{key}:"));
    }
    put(front.unwrap_or(""), key, &lines)
}

/// `raw`, a whole file, with another title, and not one other byte changed.
/// `None` when it has no `title:`: then its file name is the name.
pub(crate) fn retitled(raw: &str, title: &str) -> Option<String> {
    in_file(raw, |front| {
        entry(front, "title")?;
        Some(put(front, "title", &[format!("title: {}", quoted(title))]))
    })
}

/// The `title:` entry of a whole file as it's written there, to the letter.
#[cfg(test)]
pub(crate) fn title_entry(raw: &str) -> Option<&str> {
    let front = split(raw).0?;
    entry(front, "title").map(|e| &front[e.at])
}

/// `raw` with its `title:` entry back as [`title_entry`] gave it.
#[cfg(test)]
pub(crate) fn with_title_entry(raw: &str, was: &str) -> Option<String> {
    in_file(raw, |front| {
        let now = entry(front, "title")?.at;
        Some([&front[..now.start], was, &front[now.end..]].concat())
    })
}

fn in_file(raw: &str, change: impl FnOnce(&str) -> Option<String>) -> Option<String> {
    let (front, body) = split(raw);
    let front = front?;
    let below = raw.len() - body.len();
    // Between the block and the text there's only the closing rule.
    let rule = raw[..below].trim_end_matches(['\r', '\n']).rfind('\n')? + 1;
    let changed = change(front)?;
    Some([&raw[..rule - front.len()], &changed, &raw[rule..]].concat())
}

fn put(front: &str, key: &str, lines: &[String]) -> String {
    let eol = eol_of(front);
    let old = entry(front, key);
    let mut new = String::new();
    for (i, line) in lines.iter().enumerate() {
        new.push_str(line);
        if let Some(old) = old.as_ref().filter(|_| i == 0) {
            new.push_str(old.remark);
        }
        new.push_str(eol);
    }
    match old {
        Some(old) => [&front[..old.at.start], &new, &front[old.at.end..]].concat(),
        None if front.is_empty() || front.ends_with('\n') => format!("{front}{new}"),
        None => format!("{front}{eol}{new}"),
    }
}

/// The line ending `text` uses, judged by its first line: CRLF or LF.
pub(crate) fn eol_of(text: &str) -> &'static str {
    match text.find('\n') {
        Some(i) if text[..i].ends_with('\r') => "\r\n",
        _ => "\n",
    }
}

/// A name or a value is one line: a line break in it would end the entry, or
/// the whole block, and what follows would be lost or land in the prose.
pub(crate) fn one_line(text: &str) -> String {
    let breaks = |c: char| c.is_control() || matches!(c, '\u{2028}' | '\u{2029}');
    if !text.contains(breaks) {
        return text.trim().to_string();
    }
    let parts = text.split(breaks).map(str::trim).filter(|p| !p.is_empty());
    parts.collect::<Vec<_>>().join(" ")
}

/// `value` as it goes after a colon: in quotes when YAML would read it as
/// something other than this text.
fn written(value: &str) -> String {
    let sign = value.starts_with([
        '"', '\'', '[', ']', '{', '}', ',', '-', '?', '&', '*', '!', '|', '>', '%', '@', '`',
    ]);
    if sign || value.contains([':', '#']) {
        quoted(value)
    } else {
        value.to_string()
    }
}

pub(crate) fn quoted(value: &str) -> String {
    let value = one_line(value).replace('\\', "\\\\").replace('"', "\\\"");
    format!("\"{value}\"")
}

/// Where the quoted text at the start of `s` ends: just after the quote that
/// closes it.
fn quote_end(s: &str) -> Option<usize> {
    let mut letters = s.char_indices().peekable();
    let (_, quote) = letters.next().filter(|(_, c)| matches!(c, '"' | '\''))?;
    while let Some((i, c)) = letters.next() {
        if c == '\\' && quote == '"' {
            letters.next();
        } else if c == quote {
            // Inside single quotes, two of them are one.
            if quote == '"' || letters.next_if(|(_, c)| *c == quote).is_none() {
                return Some(i + 1);
            }
        }
    }
    None
}

/// A value as written: a pair of quotes round it taken off, and a remark after
/// them; what the quotes needed (`\"`, `''`) put back. Quotes that belong to
/// the value itself stay.
fn unquote(value: &str) -> String {
    let Some(end) = quote_end(value) else {
        return value.to_string();
    };
    let after = &value[end..];
    if after.is_empty() || after.starts_with([' ', '\t']) && after.trim_start().starts_with('#') {
        return inside(&value[..end]);
    }
    // Typed by hand, with quotes in the quotes. `"Run," she said. "Now."` is
    // all the writer's own; `"The "Lamp""` has a pair round it.
    let own = value.starts_with('"') && after.starts_with(char::is_whitespace);
    if own || !value.ends_with(&value[..1]) {
        value.to_string()
    } else {
        inside(value)
    }
}

/// What's between a pair of quotes.
fn inside(quoted: &str) -> String {
    let text = &quoted[1..quoted.len() - 1];
    if quoted.starts_with('\'') {
        return text.replace("''", "'");
    }
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(i) = rest.find('\\') {
        out.push_str(&rest[..i]);
        rest = &rest[i + 1..];
        if let Some((letter, len)) = by_number(rest) {
            out.push(letter);
            rest = &rest[len..];
        } else if rest.starts_with(['"', '\\']) {
            out.push_str(&rest[..1]);
            rest = &rest[1..];
        } else {
            // A path typed by hand, or a title from an older Grimoire.
            out.push('\\');
        }
    }
    out + rest
}

/// `xE9`, `u2019`, `U0001F408` after a `\`: how some tools write a letter.
fn by_number(rest: &str) -> Option<(char, usize)> {
    let digits = match rest.as_bytes().first()? {
        b'x' => 2,
        b'u' => 4,
        b'U' => 8,
        _ => return None,
    };
    let hex = rest.get(1..=digits)?;
    let all = hex.bytes().all(|b| b.is_ascii_hexdigit());
    let letter = char::from_u32(u32::from_str_radix(hex, 16).ok()?)?;
    all.then_some((letter, 1 + digits))
}

#[cfg(test)]
mod tests {
    use super::{one_line, retitled, split, title_entry, with_title_entry};
    use crate::dice::{Dice, many};
    use crate::project::{
        Project, create, front_scalar, rename, set_front, set_front_list, split_frontmatter,
    };
    use std::fs;
    use std::path::PathBuf;

    fn temp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("grimoire-front-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(d.join("manuscript")).unwrap();
        d
    }

    #[test]
    fn a_key_under_another_key_is_not_the_scenes_own() {
        let front = "longform:\n  title: The Whole Book\n  compile: false\ntitle: Gravel\n";
        assert_eq!(front_scalar(front, "title").as_deref(), Some("Gravel"));
        assert_eq!(front_scalar(front, "compile"), None);

        let d = temp("nested");
        let scene = d.join("manuscript/01-Gravel.md");
        fs::write(&scene, format!("---\n{front}---\n\nThe lot was empty.\n")).unwrap();
        let p = Project::load(&d).unwrap();
        let n = p.nodes.iter().find(|n| n.path == scene).unwrap();
        assert!(n.compile, "another app's setting can't leave it out");
        assert_eq!(n.title, "Gravel");
        let to = rename(&scene, "The Lamp").unwrap();
        assert_eq!(
            fs::read_to_string(to).unwrap(),
            "---\nlongform:\n  title: The Whole Book\n  compile: false\n\
             title: \"The Lamp\"\n---\n\nThe lot was empty.\n"
        );
        fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn a_value_over_several_lines_is_read_and_replaced_whole() {
        for (long, read) in [
            (
                "synopsis: |-\n  She walks to the door.\n\n  # It's locked.\n",
                "She walks to the door. # It's locked.",
            ),
            (
                "synopsis: >\n    She walks\n    to the door.\n",
                "She walks to the door.",
            ),
            (
                "synopsis: \"She walks\n  to the \\\"door\\\".\"\n",
                "She walks to the \"door\".",
            ),
            (
                "synopsis: She walks\n  to the door.\n",
                "She walks to the door.",
            ),
            (
                "synopsis:\n  She walks to the door.\n",
                "She walks to the door.",
            ),
            ("synopsis:\n  - Wren\n  - \"Ada\"\n", "Wren, Ada"),
            ("synopsis:\n- Wren\n- Ada\n", "Wren, Ada"),
        ] {
            for (before, after) in [("", ""), ("title: Gravel\n", "\n# mine\nstatus: draft\n")] {
                let front = format!("{before}{long}{after}");
                assert_eq!(
                    front_scalar(&front, "synopsis").as_deref(),
                    Some(read),
                    "{front}"
                );
                assert_eq!(
                    set_front(Some(&front), "synopsis", "He waits."),
                    format!("{before}synopsis: He waits.\n{after}"),
                    "{front}"
                );
                assert_eq!(
                    set_front_list(Some(&front), "synopsis", &["A".into()]),
                    format!("{before}synopsis:\n  - A\n{after}"),
                    "{front}"
                );
            }
        }
    }

    #[test]
    fn a_note_after_a_value_is_not_part_of_it() {
        let front = "title: \"The Lamp\" # a working title\ncompile: false # too early\n";
        assert_eq!(front_scalar(front, "title").as_deref(), Some("The Lamp"));
        let d = temp("remark");
        let scene = d.join("manuscript/01-Gravel.md");
        fs::write(&scene, format!("---\n{front}---\n\nWords.\n")).unwrap();
        let p = Project::load(&d).unwrap();
        let n = p.nodes.iter().find(|n| n.path == scene).unwrap();
        assert!(!n.compile, "it stays out of the book");
        // And it stays when the value changes.
        for (front, key, value, new) in [
            (
                "a: \"x\"  # why\nb: 1\n",
                "a",
                "y",
                "a: \"y\"  # why\nb: 1\n",
            ),
            ("a: 'x' # why\n", "a", "", "a: \"\" # why\n"),
            ("a: No # why\n", "a", "true", "a: true # why\n"),
            ("a: |- # why\n  x\n", "a", "y", "a: \"y\" # why\n"),
        ] {
            let out = set_front(Some(front), key, value);
            assert_eq!(out, new);
            assert_eq!(front_scalar(&out, key).unwrap_or_default(), value);
        }
        for front in ["a: # why\n  - Kae\n", "a: [Kae, \"]\"] # why\n"] {
            assert_eq!(super::list(front, "a")[0], "Kae");
            let out = set_front_list(Some(front), "a", &["Lot".into()]);
            assert_eq!(out, "a: # why\n  - Lot\n");
            assert_eq!(super::list(&out, "a"), ["Lot"]);
        }
        // A `#` in the writer's own words is theirs.
        let own = front_scalar("synopsis: She counts to #3 and stops\n", "synopsis");
        assert_eq!(own.as_deref(), Some("She counts to #3 and stops"));
        fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn keys_of_other_apps_keep_the_front_matter_out_of_the_prose() {
        for front in [
            "date created: Sunday, December 20th 2026, 9:10:11 pm\n",
            "title: Gravel\nDate Created: Sunday\n",
            "\"title\": Gravel\n",
            "title : Gravel\n",
            "tags: [\n  lot,\n]\n",
            "aliases:\n-\n- Lot\n",
            "see https://example.org: yes\n",
        ] {
            let raw = format!("---\n{front}---\n\nThe lot was empty.\n");
            assert_eq!(
                split_frontmatter(&raw),
                (Some(front.to_string()), "The lot was empty.\n".into())
            );
            let spaced = format!("--- \n{front}---\t\nThe lot was empty.\n");
            assert_eq!(split_frontmatter(&spaced).0.as_deref(), Some(front));
        }
        assert_eq!(
            front_scalar("\"title\": Gravel\n", "title").as_deref(),
            Some("Gravel")
        );
        assert_eq!(
            set_front(Some("title : Gravel\n"), "title", "A"),
            "title: A\n"
        );
        // Prose between two rules is the story.
        for prose in [
            "Ada Quill: Where were you?\nWren: Here.\n",
            "the thing she kept asking herself was this: why now?\n",
            "- a list\n",
            "He left: \"Run.\"\n",
        ] {
            let raw = format!("---\n{prose}---\nThe lot was empty.\n");
            assert_eq!(split_frontmatter(&raw), (None, raw.clone()), "{prose}");
        }
    }

    #[test]
    fn a_line_break_in_a_value_cannot_break_the_block() {
        for value in [
            "one\n---\ntwo",
            "one\r\n---\r\ntwo",
            "one\r---\rtwo",
            "one\u{2028}---\u{85}two",
        ] {
            let front = set_front(Some("title: Gravel\n"), "synopsis", value);
            assert_eq!(front, "title: Gravel\nsynopsis: one --- two\n");
            let list = set_front_list(None, "aliases", &[value.into()]);
            assert_eq!(list, "aliases:\n  - one --- two\n");
        }
        let d = temp("breaks");
        let ms = d.join("manuscript");
        let scene = create(&ms, "The\nLamp\n---\nOut", false).unwrap();
        let raw = fs::read_to_string(&scene).unwrap();
        assert_eq!(
            raw,
            "---\ntitle: \"The Lamp --- Out\"\npov:\nstatus: draft\nsynopsis:\n---\n\n"
        );
        let scene = rename(&scene, "Two\nLines").unwrap();
        let raw = fs::read_to_string(&scene).unwrap();
        assert!(raw.starts_with("---\ntitle: \"Two Lines\"\npov:"), "{raw}");
        let part = create(&ms, "Part\nTwo", true).unwrap();
        assert_eq!(crate::titles::of_folder(&part), "Part Two");
        fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn a_value_that_starts_with_a_sign_is_quoted() {
        for value in [
            ", she said",
            "] x",
            "} x",
            "? why",
            "[a, b]",
            "- no",
            "...and then",
            "\"Run\" she said",
        ] {
            let front = set_front(None, "synopsis", value);
            assert_eq!(front_scalar(&front, "synopsis").as_deref(), Some(value));
            let plain = value.starts_with('.');
            assert_eq!(front.starts_with("synopsis: \""), !plain, "{front}");
            let list = set_front_list(None, "aliases", &[value.into()]);
            assert_eq!(list.starts_with("aliases:\n  - \""), !plain, "{list}");
            assert_eq!(crate::codex::aliases(&list), [value]);
        }
        assert_eq!(
            crate::codex::aliases("aliases: [\"Kae, the Ferryman\", 'It''s K', Wren]\n"),
            ["Kae, the Ferryman", "It's K", "Wren"]
        );
        assert_eq!(
            front_scalar("title: \"Caf\\xE9 \\u2019 C:\\new\\ux\"\n", "title").as_deref(),
            Some("Café ’ C:\\new\\ux")
        );
    }

    #[test]
    fn a_rename_leaves_every_other_byte_alone() {
        let d = temp("bytes");
        let scene = d.join("manuscript/01-Gravel.md");
        for (raw, renamed) in [
            (
                "\u{feff}---\r\n# mine\r\ntitle: 'Gravel'\r\ntags:\r\n  - a\n---\r\nThe lot.\n\n\n",
                "\u{feff}---\r\n# mine\r\ntitle: \"The Lamp\"\r\ntags:\r\n  - a\n---\r\nThe lot.\n\n\n",
            ),
            (
                "---\ntitle: >-\n  Gravel\n  Lot\n\npov:   Wren  \n---\n\n\n\n  The lot.",
                "---\ntitle: \"The Lamp\"\n\npov:   Wren  \n---\n\n\n\n  The lot.",
            ),
            ("The lot.\n\n---\n", "The lot.\n\n---\n"),
        ] {
            fs::write(&scene, raw).unwrap();
            let to = rename(&scene, "The Lamp").unwrap();
            assert_eq!(fs::read_to_string(&to).unwrap(), renamed);
            fs::rename(&to, &scene).unwrap();
        }
        fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn a_scene_that_starts_with_two_rules_keeps_its_first_words() {
        let d = temp("rules");
        let scene = d.join("manuscript/01-Gravel.md");
        fs::write(&scene, "The lot was empty.\n").unwrap();
        let mut p = Project::load(&d).unwrap();
        let i = p.nodes.iter().position(|n| n.path == scene).unwrap();
        p.nodes[i].body = "---\nNote: he never came back.\n---\n\nThe lot was empty.\n".into();
        p.nodes[i].dirty = true;
        assert_eq!(p.save_dirty().saved.len(), 1);
        let p = Project::load(&d).unwrap();
        let n = p.nodes.iter().find(|n| n.path == scene).unwrap();
        assert!(n.body.contains("Note: he never came back."), "{}", n.body);
        assert_eq!(n.front, None);
        fs::remove_dir_all(&d).unwrap();
    }

    /// One key with what hangs under it, or lines that belong to no key.
    fn some_entry(d: &mut Dice) -> (Option<&'static str>, String) {
        let key = *d.pick(&["title", "pov", "aliases", "date created", "x-1", "ämne"]);
        let long = |d: &mut Dice, sign: &str| {
            let mut text = sign.to_string();
            for _ in 0..1 + d.below(4) {
                let line = *d.pick(&[
                    "  title: no\n",
                    "\tShe waits.\n",
                    "\n  # hers\n",
                    "  - one\n",
                    "    \u{201c}Run.\u{201d}\n",
                    "   \n  pov: no\n",
                ]);
                text.push_str(line);
            }
            text
        };
        let text = match d.below(9) {
            0 => return (None, "# title: a remark\n".into()),
            1 => return (None, d.pick(&["\n", "  \n", "\n\n"]).to_string()),
            2 => long(d, " |-\n"),
            3 => long(d, " >\n"),
            4 => long(d, "\n"),
            5 => "\n  - Wren\n- \"Ada: Q\"\n-\n".into(),
            6 => d
                .pick(&[
                    " [Wren,\n  \"Ada, Q\"\n]\n",
                    " [Wren, ']'] # why\n",
                    " # why\n  - one\n",
                ])
                .to_string(),
            7 => " \"She \\\"waits\\\" \\\\\" # why\n".into(),
            _ => d
                .pick(&[
                    "\n",
                    " Wren\n",
                    " no # why\n",
                    "   'It''s'  \n",
                    " a: b # c\n",
                    " \"\n",
                ])
                .to_string(),
        };
        (Some(key), format!("{key}:{text}"))
    }

    #[test]
    fn whatever_changes_every_other_line_stays() {
        const BODIES: [&str; 5] = [
            "",
            "Words.\n",
            "\n\n---\ntitle: no\n---\n",
            "---",
            "\u{feff}x",
        ];
        many(3_000, |seed, d| {
            let entries: Vec<_> = (0..1 + d.below(7)).map(|_| some_entry(d)).collect();
            let eol = if d.often(30) { "\r\n" } else { "\n" };
            let whole = |entries: &[(Option<&str>, String)]| -> String {
                let text = entries.iter().map(|(_, t)| t.as_str());
                text.collect::<String>().replace('\n', eol)
            };
            let front = whole(&entries);
            let body = *d.pick(&BODIES);
            let raw = format!("---{eol}{front}---{eol}{body}");
            let (read, below) = split(&raw);
            if !entries.iter().any(|(k, _)| k.is_some()) {
                assert_eq!((read, below), (None, raw.as_str()), "seed {seed}");
                return;
            }
            assert_eq!((read, below), (Some(front.as_str()), body), "seed {seed}");

            // A new title, and the old one back.
            if let Some(entry) = title_entry(&raw) {
                let entry = entry.to_string();
                let new = retitled(&raw, "The \"Lamp\": 2").unwrap();
                let old = with_title_entry(&new, &entry).unwrap();
                assert_eq!(old, raw, "seed {seed}");
            }
            for _ in 0..12 {
                let key = *d.pick(&["title", "pov", "aliases", "date created", "new"]);
                let mut value = String::new();
                for _ in 0..d.below(6) {
                    value.push_str(d.pick(&[
                        "Wren", " ", ": ", "#", "\"", "'", "\\", "- ", "\n---\n", "[", ",", "\t",
                        "é", "|", ">", "\r", "xE9", "?", "}",
                    ]));
                }
                let at = entries.iter().position(|(k, _)| *k == Some(key));
                let before = whole(&entries[..at.unwrap_or(entries.len())]);
                let after = at.map(|i| whole(&entries[i + 1..])).unwrap_or_default();
                let list = d.often(30);
                let new = if list {
                    set_front_list(Some(&front), key, &[value.clone(), "Ada".into()])
                } else {
                    set_front(Some(&front), key, &value)
                };
                let told = format!("seed {seed}, {key} = {value:?} in {front:?}: {new:?}");
                assert!(new.starts_with(&before) && new.ends_with(&after), "{told}");
                let mine = &new[before.len()..new.len() - after.len()];
                assert!(mine.starts_with(key) && mine.ends_with(eol), "{told}");
                let was = &front[before.len()..front.len() - after.len()];
                assert_eq!(was.contains("# why"), mine.contains("# why"), "{told}");
                let said = one_line(&value);
                if list {
                    let mut names = vec![said, "Ada".to_string()];
                    names.retain(|n| !n.is_empty());
                    assert_eq!(super::list(&new, key), names, "{told}");
                } else {
                    let read = front_scalar(&new, key).unwrap_or_default();
                    assert_eq!(read, said, "{told}");
                }
                let raw = format!("---{eol}{new}---{eol}{body}");
                assert_eq!(split(&raw), (Some(new.as_str()), body), "{told}");
            }
        });
    }

    #[test]
    fn any_file_at_all_comes_apart_and_goes_together() {
        many(30_000, |seed, d| {
            let mut raw = String::from(*d.pick(&["", "", "", "\u{feff}"]));
            raw.push_str(d.pick(&["---\n", "---\n", "---\r\n", "--- \n", "--\n", ""]));
            for _ in 0..d.below(14) {
                raw.push_str(d.pick(&[
                    "---",
                    "\n",
                    "\n",
                    "\n",
                    "\r\n",
                    "\r",
                    "title",
                    "title: ",
                    ":",
                    ": ",
                    "\"",
                    "'",
                    "|",
                    ">",
                    " ",
                    "  ",
                    "\t",
                    "- ",
                    "-",
                    "#",
                    " # ",
                    "[",
                    "]",
                    ",",
                    "é",
                    "\\",
                    "\\u",
                    "2019",
                    "\u{a0}",
                    "Ada",
                    "compile: no",
                ]));
            }
            let (front, body) = split(&raw);
            assert!(raw.ends_with(body), "seed {seed}: {raw:?}");
            let Some(front) = front else {
                assert_eq!(body, raw.trim_start_matches('\u{feff}'), "seed {seed}");
                return;
            };
            assert!(raw.contains(&format!("\n{front}---")), "seed {seed}");
            for key in ["title", "Ada", "compile", "new"] {
                front_scalar(front, key);
                super::list(front, key);
                let new = set_front(Some(front), key, "Lamp: \"2\"");
                assert_eq!(
                    front_scalar(&new, key).as_deref(),
                    Some("Lamp: \"2\""),
                    "seed {seed}: {raw:?}"
                );
                let again = format!("---\n{new}---\n{body}");
                assert_eq!(split(&again), (Some(new.as_str()), body), "seed {seed}");
            }
            if let Some(entry) = title_entry(&raw) {
                let entry = entry.to_string();
                let new = retitled(&raw, "Lamp").unwrap();
                assert_eq!(
                    front_scalar(split(&new).0.unwrap(), "title").as_deref(),
                    Some("Lamp")
                );
                assert_eq!(with_title_entry(&new, &entry).unwrap(), raw, "seed {seed}");
            }
        });
    }
}
