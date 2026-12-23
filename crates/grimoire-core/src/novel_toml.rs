//! novel.toml, read kindly and changed one value at a time.
//!
//! The file is the writer's as much as the program's: their comments, their
//! own keys and the way they laid it out stay as they were. A change swaps one
//! value for another, or adds one line, and nothing is written unless it reads
//! back as the same file with only that one thing different.

use crate::project::ProjectMeta;
use anyhow::{Context, Result, bail};
use std::path::{Path, PathBuf};
use toml::de::{DeTable, DeValue};
use toml::{Spanned, Table, Value};

/// One setting: its table (`""` for the lines above the first one), its key,
/// and its value, or `None` to take it out.
pub(crate) type Setting = (&'static str, &'static str, Option<Value>);

// ── reading ──────────────────────────────────────────────────────────

/// A single value as somebody would say it: 11, "11" and 11.0 are all 11.
fn plain(v: &Value) -> Option<String> {
    match v {
        Value::String(s) => Some(s.clone()),
        Value::Integer(n) => Some(n.to_string()),
        Value::Float(x) => Some(x.to_string()),
        Value::Datetime(d) => Some(d.to_string()),
        Value::Boolean(_) | Value::Array(_) | Value::Table(_) => None,
    }
}

/// The words of a setting. A number or a date without its quotes counts: an
/// ISBN typed as a number is still that ISBN.
pub(crate) fn words(v: &Value, key: &str) -> Option<String> {
    v.get(key).and_then(plain)
}

pub(crate) fn figure(v: &Value, key: &str) -> Option<f64> {
    let words = words(v, key)?.replace([',', '_'], "");
    words.trim().parse().ok().filter(|n: &f64| n.is_finite())
}

pub(crate) fn yes(v: &Value, key: &str) -> Option<bool> {
    match v.get(key)? {
        Value::Boolean(b) => Some(*b),
        Value::String(s) => match s.trim().to_lowercase().as_str() {
            "true" | "yes" | "on" => Some(true),
            "false" | "no" | "off" => Some(false),
            _ => None,
        },
        _ => None,
    }
}

/// A list, or one string with the items in it, split where `between` says.
pub(crate) fn items(v: &Value, key: &str, between: char) -> Vec<String> {
    match v.get(key) {
        Some(Value::Array(a)) => a.iter().filter_map(plain).collect(),
        Some(one) => plain(one)
            .unwrap_or_default()
            .split(between)
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect(),
        None => Vec::new(),
    }
}

/// A list as novel.toml keeps it: no empty lines, no stray spaces.
pub(crate) fn list(items: &[String]) -> Value {
    Value::Array(
        items
            .iter()
            .map(|s| s.trim())
            .filter(|s| !s.is_empty())
            .map(Value::from)
            .collect(),
    )
}

// ── writing ──────────────────────────────────────────────────────────

/// Write what is different between `was` and `now`, and only that.
pub fn save(root: &Path, was: &ProjectMeta, now: &ProjectMeta) -> Result<()> {
    let before = was.settings();
    let changed: Vec<Setting> = now
        .settings()
        .into_iter()
        .filter(|s| !before.contains(s))
        .collect();
    change(root, &changed)
}

/// Make these changes, all of them or none.
pub(crate) fn change(root: &Path, changes: &[Setting]) -> Result<()> {
    let (path, old) = read(root)?;
    let mut text = old.clone();
    for (table, key, value) in changes {
        text = put(&text, table, key, value.as_ref())?;
    }
    if text == old {
        return Ok(());
    }
    crate::atomic::write_text(&path, &text)
}

/// The file as it is. One that isn't there is an empty one. One that can't be
/// read, or has a mistake in it, is refused: writing over what couldn't be
/// seen would lose it.
fn read(root: &Path) -> Result<(PathBuf, String)> {
    let path = root.join("novel.toml");
    let text = match std::fs::read_to_string(&path) {
        Ok(s) => s,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(e) => {
            return Err(e).with_context(|| {
                format!(
                    "novel.toml can't be read right now, so it wasn't changed ({})",
                    path.display()
                )
            });
        }
    };
    if let Err(e) = text.parse::<Table>() {
        let line = e
            .span()
            .and_then(|s| text.get(..s.start))
            .map_or(1, |above| above.matches('\n').count() + 1);
        bail!(
            "novel.toml has a mistake in line {line}, so it wasn't changed. \
             Put that line right in a text editor and try again."
        );
    }
    Ok((path, text))
}

/// `text` with one value set, or taken out. The rest stays to the byte.
fn put(text: &str, table: &str, key: &str, value: Option<&Value>) -> Result<String> {
    let refuse = || {
        let place = match table {
            "" => String::new(),
            _ => format!("Put it under a line that says [{table}] in a text editor. "),
        };
        anyhow::anyhow!(
            "{key} is written in novel.toml in a way I can't change safely, \
             so nothing was saved. {place}The rest of the file is fine."
        )
    };
    let mut want: Table = text.parse().context("reading novel.toml")?;
    let group = match table {
        "" => &mut want,
        _ => match want
            .entry(table)
            .or_insert_with(|| Value::Table(Table::new()))
        {
            Value::Table(t) => t,
            _ => return Err(refuse()),
        },
    };
    let same = match (group.get(key), value) {
        (None, None) => true,
        (Some(a), Some(b)) => a == b || plain(a).is_some_and(|a| plain(b) == Some(a)),
        _ => false,
    };
    if same {
        return Ok(text.to_string());
    }
    match value {
        Some(v) => group.insert(key.to_string(), v.clone()),
        None => group.remove(key),
    };
    // Each way it could be written, the plainest first. The first one that
    // reads back as exactly what's wanted is it.
    ways(text, table, key, value)
        .into_iter()
        .find(|way| way.parse::<Table>().is_ok_and(|t| t == want))
        .ok_or_else(refuse)
}

fn ways(text: &str, table: &str, key: &str, value: Option<&Value>) -> Vec<String> {
    let Ok(file) = DeTable::parse(text) else {
        return Vec::new();
    };
    let named = |t: &DeTable, name: &str| {
        t.iter()
            .find(|(k, _)| k.get_ref() == name)
            .map(|(k, v)| (k.span(), v.span()))
    };
    let group = match table {
        "" => Some((0..0, file.get_ref())),
        _ => file
            .get_ref()
            .iter()
            .find(|(k, _)| k.get_ref() == table)
            .and_then(|(_, v)| Some((v.span(), v.get_ref().as_table()?))),
    };
    let line_start = |at: usize| text[..at].rfind('\n').map_or(0, |n| n + 1);
    let line_end = |at: usize| text[at..].find('\n').map_or(text.len(), |n| at + n + 1);

    if let Some((name, old)) = group.as_ref().and_then(|(_, t)| named(t, key)) {
        return match value {
            Some(v) => vec![format!("{}{v}{}", &text[..old.start], &text[old.end..])],
            None => vec![format!(
                "{}{}",
                &text[..line_start(name.start)],
                &text[line_end(old.end)..]
            )],
        };
    }
    let Some(v) = value else {
        return Vec::new();
    };

    let nl = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let line = format!("{key} = {v}{nl}");
    let insert = |at: usize, new: &str| {
        let gap = if at > 0 && !text[..at].ends_with('\n') {
            nl
        } else {
            ""
        };
        format!("{}{gap}{new}{}", &text[..at], &text[at..])
    };
    let mut ways = Vec::new();
    // After the last value of its own table.
    let last = group.as_ref().and_then(|(_, t)| {
        t.iter()
            .filter(|(_, v): &(_, &Spanned<DeValue>)| !v.get_ref().is_table())
            .map(|(_, v)| v.span().end)
            .max()
    });
    if let Some(end) = last {
        ways.push(insert(line_end(end), &line));
    }
    let body = text.trim_end_matches(['\n', '\r']);
    if table.is_empty() {
        // Above the first table, or on its own in an empty file.
        let first = file.get_ref().iter().map(|(k, _)| k.span().start).min();
        match first {
            Some(at) => ways.push(insert(line_start(at), &format!("{line}{nl}"))),
            None => ways.push(insert(text.len(), &line)),
        }
        return ways;
    }
    // Under its header, when nothing is there yet; as a new table at the end;
    // and for a table written as `ebook.language = …`, one more of those.
    if let Some((header, _)) = &group {
        ways.push(insert(line_end(header.end), &line));
    }
    let gap = if body.is_empty() {
        String::new()
    } else {
        format!("{nl}{nl}")
    };
    ways.push(format!("{body}{gap}[{table}]{nl}{line}"));
    if let Some(end) = last {
        ways.push(insert(line_end(end), &format!("{table}.{line}")));
    }
    ways
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::submission::{Contact, Paper};

    fn meta(text: &str) -> ProjectMeta {
        toml::from_str(text).unwrap_or_else(|e| panic!("{text}\n{e}"))
    }

    fn a_folder(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("grimoire-novel-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn one_value_of_the_wrong_kind_never_loses_the_others() {
        let m = meta(
            "title = 1984\ntarget_words = \"80,000\"\ndaily_target = [1]\nauthor = \"Ada\"\n\
             [contact]\nlegal_name = \"Ada Quill\"\nphone = 5550100\n\
             [ebook]\nlanguage = \"fr\"\nisbn = 9780306406157\npublished = 2027-03-01\n\
             series_number = \"2\"\nsubjects = \"Fantasy, Sea stories\"\ndescription = \"A blurb\"\n\
             cover = [\"no\"]\n\
             [paperback]\ntrim = \"5x8\"\nsize = \"10.5\"\ndrop_cap = \"yes\"\nfont = \"Georgia\"\n",
        );
        assert_eq!((m.title.as_str(), m.author.as_str()), ("1984", "Ada"));
        assert_eq!((m.target_words, m.daily_target), (80_000, 1_000));
        assert_eq!(m.contact.phone, "5550100");
        let e = &m.ebook;
        assert_eq!((e.language(), e.description.as_str()), ("fr", "A blurb"));
        assert_eq!(e.isbn, "9780306406157");
        assert_eq!(e.published, "2027-03-01");
        assert_eq!(e.series_number, Some(2.0));
        assert_eq!(e.subjects, ["Fantasy", "Sea stories"]);
        assert_eq!(e.cover, "");
        let p = &m.paperback;
        assert_eq!((p.trim.as_str(), p.font.as_str()), ("5x8", "Georgia"));
        assert_eq!((p.size, p.drop_cap), (10.5, true));
        assert_eq!(p.ornament, "* * *", "what isn't there is as usual");
    }

    #[test]
    fn one_value_is_changed_and_the_rest_stays_to_the_byte() {
        let words = |s: &str| Some(Value::from(s));
        let cases = [
            // A value on a line with a comment.
            (
                "title = 'Salt' # working title\n",
                ("", "title", words("Sea")),
                "title = \"Sea\" # working title\n",
            ),
            // The same thing written another way is no change.
            (
                "[paperback]\nsize = 11\n",
                ("paperback", "size", Some(Value::from(11.0))),
                "[paperback]\nsize = 11\n",
            ),
            // A value over several lines goes as a whole.
            (
                "[ebook]\nsubjects = [\n  \"a\", # one\n]\ndescription = \"\"\"\nTwo\nlines\"\"\"\n",
                ("ebook", "subjects", Some(list(&["b".into(), " ".into()]))),
                "[ebook]\nsubjects = [\"b\"]\ndescription = \"\"\"\nTwo\nlines\"\"\"\n",
            ),
            // A new line lands in its own table, not in the one after it.
            (
                "[ebook]\nisbn = \"1\" # the ebook's\n# publisher = \"\"\n\n[ebook.mine]\na = 1\n",
                ("ebook", "publisher", words("Me")),
                "[ebook]\nisbn = \"1\" # the ebook's\npublisher = \"Me\"\n# publisher = \"\"\n\n[ebook.mine]\na = 1\n",
            ),
            // A table with nothing in it yet, and one that isn't there.
            (
                "[ebook] # later\n\n[other]\na = 1\n",
                ("ebook", "language", words("fr")),
                "[ebook] # later\nlanguage = \"fr\"\n\n[other]\na = 1\n",
            ),
            (
                "title = \"Salt\"",
                ("ebook", "language", words("fr")),
                "title = \"Salt\"\n\n[ebook]\nlanguage = \"fr\"\n",
            ),
            (
                "[ebook.mine]\na = 1\n",
                ("ebook", "language", words("fr")),
                "[ebook.mine]\na = 1\n\n[ebook]\nlanguage = \"fr\"\n",
            ),
            // Written the short way.
            (
                "ebook.isbn = \"1\"\ntitle = \"Salt\"\n",
                ("ebook", "language", words("fr")),
                "ebook.isbn = \"1\"\nebook.language = \"fr\"\ntitle = \"Salt\"\n",
            ),
            // A setting of the book goes above the tables.
            (
                "title = \"Salt\" # t\n\n[ebook]\nisbn = \"1\"\n",
                ("", "author", words("Ada")),
                "title = \"Salt\" # t\nauthor = \"Ada\"\n\n[ebook]\nisbn = \"1\"\n",
            ),
            (
                "[ebook]\nisbn = \"1\"\n",
                ("", "author", words("Ada")),
                "author = \"Ada\"\n\n[ebook]\nisbn = \"1\"\n",
            ),
            ("", ("", "title", words("Salt")), "title = \"Salt\"\n"),
            (
                "# mine\n",
                ("", "title", words("Salt")),
                "# mine\ntitle = \"Salt\"\n",
            ),
            // Windows line ends stay Windows line ends, and a mark at the
            // start of the file stays there.
            (
                "\u{feff}title = \"Salt\"\r\n[ebook]\r\nisbn = \"1\"\r\n",
                ("ebook", "language", words("fr")),
                "\u{feff}title = \"Salt\"\r\n[ebook]\r\nisbn = \"1\"\r\nlanguage = \"fr\"\r\n",
            ),
            // Taken out, line and all. What isn't there needs no taking out.
            (
                "[ebook]\nseries_number = 2 # the second\nisbn = \"1\"\n",
                ("ebook", "series_number", None),
                "[ebook]\nisbn = \"1\"\n",
            ),
            (
                "title = \"Salt\"\n",
                ("ebook", "series_number", None),
                "title = \"Salt\"\n",
            ),
        ];
        for (before, (table, key, value), after) in cases {
            let got = put(before, table, key, value.as_ref()).unwrap_or_else(|e| {
                panic!("{before:?}: {e}");
            });
            assert_eq!(got, after, "{before:?}");
        }
    }

    #[test]
    fn a_file_that_cant_be_changed_safely_isnt_changed() {
        let fr = Value::from("fr");
        for odd in [
            "ebook = { isbn = \"1\" }\n",
            "ebook = 3\n",
            "[[ebook]]\nisbn = \"1\"\n",
        ] {
            let said = put(odd, "ebook", "language", Some(&fr)).unwrap_err();
            let said = format!("{said:#}");
            assert!(said.contains("nothing was saved"), "{odd}: {said}");
            assert!(said.contains("[ebook]"), "{odd}: {said}");
        }
        // One bad change stops the good one before it, too.
        let d = a_folder("all-or-none");
        let odd = "title = \"Salt\"\nebook = 3\n";
        std::fs::write(d.join("novel.toml"), odd).unwrap();
        let both = [
            ("", "title", Some(Value::from("Sea"))),
            ("ebook", "language", Some(fr)),
        ];
        assert!(change(&d, &both).is_err());
        let now = std::fs::read_to_string(d.join("novel.toml")).unwrap();
        assert_eq!(now, odd);
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn saving_writes_what_changed_and_keeps_every_other_line() {
        let d = a_folder("save");
        let file = d.join("novel.toml");
        let before = "title = \"The Archive\"\nauthor = \"J. King\"\ndraft = \"2\"\n\n\
                      # What this book calls its largest division\npart_label = \"Act\"\n\n\
                      [manuscript]\nformat = \"modern\"\n# agents here want A4\nmy_key = 1\n\n\
                      [other]\nkeep = true\n";
        std::fs::write(&file, before).unwrap();
        let was = meta(before);

        // Nothing changed: the file isn't even touched.
        save(&d, &was, &was).unwrap();
        assert_eq!(std::fs::read_to_string(&file).unwrap(), before);

        let mut now = was.clone();
        now.author = "Adaline Quill".into();
        now.contact = Contact {
            legal_name: "Ada \"A\" Quill".into(),
            address: vec!["1 Road".into(), "Town".into()],
            email: "j@example.com".into(),
            ..Contact::default()
        };
        now.manuscript.paper = Paper::A4;
        now.ebook.series_number = Some(2.0);
        now.paperback.size = 10.5;
        save(&d, &was, &now).unwrap();
        let after = std::fs::read_to_string(&file).unwrap();
        assert!(after.contains("# What this book calls its largest division\npart_label"));
        assert!(
            after.contains("# agents here want A4\nmy_key = 1\npaper = "),
            "the writer's own lines stay in the table: {after}"
        );
        assert!(after.contains("[other]\nkeep = true"), "{after}");
        assert!(!after.contains("spacing"), "not asked for: {after}");
        assert_eq!(meta(&after), now);

        // And back again.
        save(&d, &now, &was).unwrap();
        let back = std::fs::read_to_string(&file).unwrap();
        assert!(!back.contains("series_number"), "{back}");
        assert_eq!(meta(&back), was);
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn a_date_to_be_done_by_is_kept_and_taken_back_and_never_added_on_its_own() {
        let d = a_folder("goal-date");
        let file = d.join("novel.toml");
        let old = "title = \"Salt\"\npart_label = \"Part\" # mine\n\n[ebook]\nlanguage = \"fr\"\n";
        std::fs::write(&file, old).unwrap();
        let read = || std::fs::read_to_string(&file).unwrap();
        let was = meta(old);

        // No date asked for, none written.
        let mut goals = was.clone();
        (goals.target_words, goals.daily_target) = (70_000, 900);
        save(&d, &was, &goals).unwrap();
        assert!(!read().contains("finish_by"), "{}", read());
        assert_eq!(meta(&read()), goals);

        let mut by = goals.clone();
        by.finish_by = chrono::NaiveDate::from_ymd_opt(2027, 3, 1);
        save(&d, &goals, &by).unwrap();
        let now = read();
        assert_eq!(meta(&now), by);
        assert!(now.contains("part_label = \"Part\" # mine"), "{now}");
        assert!(now.contains("\n[ebook]\nlanguage = \"fr\""), "{now}");
        assert!(
            now.find("finish_by").unwrap() < now.find("[ebook]").unwrap(),
            "a setting of the book, not of its ebook: {now}"
        );

        // Taken back, and the rest still reads.
        save(&d, &by, &goals).unwrap();
        assert_eq!(meta(&read()), goals);
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn a_file_with_a_mistake_in_it_is_never_written_over() {
        let d = a_folder("mistake");
        let file = d.join("novel.toml");
        let half = "title = \"Kept\"\nauthor = \"A. Wri\n[[[";
        std::fs::write(&file, half).unwrap();
        let now = ProjectMeta {
            title: "New".into(),
            ..ProjectMeta::default()
        };
        let said = format!("{:#}", save(&d, &ProjectMeta::default(), &now).unwrap_err());
        assert!(
            said.contains("a mistake in line 2"),
            "it says where: {said}"
        );
        assert_eq!(std::fs::read_to_string(&file).unwrap(), half);
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    #[cfg(unix)]
    fn an_unreadable_novel_toml_is_never_written_over() {
        use std::os::unix::fs::PermissionsExt;
        let d = a_folder("locked");
        let file = d.join("novel.toml");
        std::fs::write(&file, "title = \"Kept\"\n").unwrap();
        let mode = |m| std::fs::set_permissions(&file, std::fs::Permissions::from_mode(m)).unwrap();
        mode(0o000);
        if std::fs::read(&file).is_ok() {
            mode(0o644);
            std::fs::remove_dir_all(&d).unwrap();
            return; // running as root
        }
        let now = ProjectMeta {
            title: "New".into(),
            ..ProjectMeta::default()
        };
        let said = format!("{:#}", save(&d, &ProjectMeta::default(), &now).unwrap_err());
        assert!(said.contains("can't be read right now"), "{said}");
        mode(0o644);
        let kept = std::fs::read_to_string(&file).unwrap();
        assert_eq!(kept, "title = \"Kept\"\n");
        std::fs::remove_dir_all(&d).unwrap();
    }
}
