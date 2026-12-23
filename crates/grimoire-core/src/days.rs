//! A quiet record of each day's writing, for the Progress page: the book's
//! words at the end of the day and how many it grew by. One line a day in
//! `.grimoire/days.txt`, beside the day's baseline. There are no streaks
//! here and nothing to keep up with: a day without writing is just a day.

use anyhow::Result;
use chrono::{Datelike, Duration, Months, NaiveDate};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Day {
    pub date: NaiveDate,
    /// The book's words when the day was last written down.
    pub total: usize,
    /// What the day added (below zero after a day of cutting).
    pub written: i64,
}

fn path(root: &Path) -> PathBuf {
    root.join(".grimoire").join("days.txt")
}

/// Every day written down, oldest first. A line that can't be read is
/// skipped rather than losing the rest.
pub fn read(root: &Path) -> Vec<Day> {
    let Ok(text) = std::fs::read(path(root)) else {
        return Vec::new();
    };
    let mut days: Vec<Day> = text.split(|&b| b == b'\n').filter_map(day_on).collect();
    days.sort_by_key(|d| d.date);
    days.dedup_by_key(|d| d.date);
    days
}

fn day_on(line: &[u8]) -> Option<Day> {
    let mut f = std::str::from_utf8(line).ok()?.split_whitespace();
    Some(Day {
        date: NaiveDate::parse_from_str(f.next()?, "%Y-%m-%d").ok()?,
        total: f.next()?.parse().ok()?,
        written: f.next()?.parse().ok()?,
    })
}

/// Write `day` down, replacing what was there for its date. A line that can't
/// be read stays where it is.
pub fn record(root: &Path, day: Day) -> Result<()> {
    let file = path(root);
    let before = match std::fs::read(&file) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Vec::new(),
        // Out of reach for a moment: the days in it are worth more than this.
        Err(e) => return Err(e.into()),
    };
    let mut lines: Vec<&[u8]> = before
        .split(|&b| b == b'\n')
        .filter(|l| !l.is_empty() && day_on(l).is_none_or(|d| d.date != day.date))
        .collect();
    let after = lines
        .iter()
        .position(|l| day_on(l).is_some_and(|d| d.date > day.date))
        .unwrap_or(lines.len());
    let date = day.date.format("%Y-%m-%d");
    let line = format!("{date} {} {}", day.total, day.written);
    lines.insert(after, line.as_bytes());
    let mut text = lines.join(&b'\n');
    text.push(b'\n');
    crate::project::own_dir(root, "")?;
    crate::atomic::write(&file, &text)
}

/// The Monday of `date`'s week.
pub fn week_of(date: NaiveDate) -> NaiveDate {
    date - Duration::days(date.weekday().num_days_from_monday() as i64)
}

/// Words written in each of the `n` weeks up to and including `today`'s,
/// oldest first: (the week's Monday, words). Weeks before the first day
/// written down are left out, since nothing was counting then.
pub fn weeks(days: &[Day], today: NaiveDate, n: usize) -> Vec<(NaiveDate, i64)> {
    let this = week_of(today);
    let Some(first) = days.first().map(|d| week_of(d.date)) else {
        return vec![(this, 0)];
    };
    (0..n as i64)
        .rev()
        .map(|back| this - Duration::weeks(back))
        .filter(|&w| w >= first)
        .map(|w| {
            let words = days
                .iter()
                .filter(|d| week_of(d.date) == w)
                .map(|d| d.written)
                .sum();
            (w, words)
        })
        .collect()
}

/// Words a week lately: the average of the last four weeks before this one
/// (fewer if counting began more recently), this week included only when
/// there's nothing else to go on. `None` until there's something to measure.
pub fn pace(days: &[Day], today: NaiveDate) -> Option<f64> {
    let all = weeks(days, today, 5);
    let done: Vec<i64> = all.iter().rev().skip(1).map(|&(_, w)| w).collect();
    let (sum, count) = if done.is_empty() {
        (all.last().map_or(0, |&(_, w)| w), 1)
    } else {
        (done.iter().sum(), done.len())
    };
    (sum > 0).then(|| sum as f64 / count as f64)
}

/// When `goal` comes at `per_week` from `words` today: `None` if it's
/// already reached or there's no pace yet.
pub fn arrives(
    words: usize,
    goal: usize,
    per_week: Option<f64>,
    today: NaiveDate,
) -> Option<NaiveDate> {
    let left = goal.checked_sub(words).filter(|&l| l > 0)?;
    let per_day = per_week? / 7.0;
    let days = (left as f64 / per_day).ceil() as i64;
    // Past a few years, a date says nothing useful.
    (days <= 3 * 365).then(|| today + Duration::days(days))
}

/// Words a day, today counted, that bring `words` to `goal` by the end of
/// `by`. `None` when the goal is reached or the date has gone by.
pub fn a_day(words: usize, goal: usize, by: NaiveDate, today: NaiveDate) -> Option<usize> {
    let left = goal.checked_sub(words).filter(|&l| l > 0)?;
    let days = usize::try_from((by - today).num_days() + 1).ok()?;
    (days > 0).then(|| left.div_ceil(days))
}

const MONTHS: [&str; 12] = [
    "january",
    "february",
    "march",
    "april",
    "may",
    "june",
    "july",
    "august",
    "september",
    "october",
    "november",
    "december",
];

/// A date the way somebody types it: "March 1", "1 march 2027", "2027-03-01",
/// or a while from today, "12 weeks". Without a year it's the next one to
/// come, and a month by itself is its last day. `None` for anything else.
/// "3/1" is March in one country and January in the next, so it isn't read.
pub fn read_date(words: &str, today: NaiveDate) -> Option<NaiveDate> {
    let words = words.trim().to_lowercase().replace([',', '.'], " ");
    if let Ok(date) = NaiveDate::parse_from_str(words.trim(), "%Y-%m-%d") {
        return Some(date);
    }
    let words: Vec<&str> = words
        .split_whitespace()
        .filter(|w| !matches!(*w, "in" | "by" | "the" | "of" | "from" | "now"))
        .collect();
    if let [n, unit] = words[..]
        && let Ok(n) = n.parse::<u32>()
        && n <= 5000
    {
        match unit.trim_end_matches('s') {
            "day" => return today.checked_add_signed(Duration::days(n.into())),
            "week" => return today.checked_add_signed(Duration::weeks(n.into())),
            "month" => return today.checked_add_months(Months::new(n)),
            "year" => return today.checked_add_months(Months::new(n.checked_mul(12)?)),
            _ => {}
        }
    }
    let (mut month, mut day, mut year) = (None, None, None);
    for w in words {
        let number = w.trim_end_matches(|c: char| c.is_ascii_alphabetic());
        let rest = &w[number.len()..];
        if number.is_empty() {
            let named = MONTHS
                .iter()
                .position(|m| w.len() >= 3 && m.starts_with(w))? as u32;
            if month.replace(named + 1).is_some() {
                return None;
            }
        } else if number.len() == 4 && rest.is_empty() {
            if year.replace(number.parse::<i32>().ok()?).is_some() {
                return None;
            }
        } else if !matches!(rest, "" | "st" | "nd" | "rd" | "th")
            || day.replace(number.parse::<u32>().ok()?).is_some()
        {
            return None;
        }
    }
    let month = month?;
    let on = |year: i32| match day {
        Some(day) => NaiveDate::from_ymd_opt(year, month, day),
        None => NaiveDate::from_ymd_opt(year, month, 1)?
            .checked_add_months(Months::new(1))?
            .pred_opt(),
    };
    match year {
        Some(year) => on(year),
        // February 29 may be some years away.
        None => (0..8)
            .filter_map(|n| on(today.year() + n))
            .find(|&date| date >= today),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(s: &str) -> NaiveDate {
        NaiveDate::parse_from_str(s, "%Y-%m-%d").unwrap()
    }

    fn day(s: &str, total: usize, written: i64) -> Day {
        Day {
            date: d(s),
            total,
            written,
        }
    }

    #[test]
    fn a_day_is_replaced_not_repeated_and_read_back_in_order() {
        let root = std::env::temp_dir().join(format!("grimoire-days-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("manuscript")).unwrap();
        record(&root, day("2026-09-27", 1200, 300)).unwrap();
        record(&root, day("2026-09-25", 900, 900)).unwrap();
        record(&root, day("2026-09-27", 1500, 600)).unwrap();
        assert_eq!(
            read(&root),
            vec![day("2026-09-25", 900, 900), day("2026-09-27", 1500, 600)]
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    /// A sync app can leave its marks in the file, and a newer Grimoire can
    /// write more on a line than this one knows. The days around it stay.
    #[test]
    fn writing_a_day_down_keeps_every_line_it_cant_read() {
        let root = std::env::temp_dir().join(format!("grimoire-days-odd-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("manuscript")).unwrap();
        std::fs::create_dir_all(root.join(".grimoire")).unwrap();
        let odd = b"2026-09-20 900 900\ncaf\xe9 >>> mine\n2026-09-21 1200 300\n";
        std::fs::write(path(&root), odd).unwrap();
        assert_eq!(read(&root).len(), 2, "the days that can be read are");
        record(&root, day("2026-09-22", 1500, 300)).unwrap();
        record(&root, day("2026-09-22", 1600, 400)).unwrap();
        let after = std::fs::read(path(&root)).unwrap();
        let mut want = odd.to_vec();
        want.extend_from_slice(b"2026-09-22 1600 400\n");
        assert_eq!(
            String::from_utf8_lossy(&after),
            String::from_utf8_lossy(&want)
        );
        assert!(after == want);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn weeks_start_on_monday_and_skip_the_time_before_counting() {
        // 2026-09-28 is a Monday.
        let days = [
            day("2026-09-16", 500, 500),
            day("2026-09-20", 900, 400),
            day("2026-09-22", 1000, 100),
            day("2026-09-29", 1600, 600),
        ];
        assert_eq!(
            weeks(&days, d("2026-10-01"), 8),
            vec![
                (d("2026-09-14"), 900),
                (d("2026-09-21"), 100),
                (d("2026-09-28"), 600)
            ]
        );
        // Two finished weeks: (900 + 100) / 2.
        assert_eq!(pace(&days, d("2026-10-01")), Some(500.0));
        assert_eq!(
            arrives(1600, 2600, Some(700.0), d("2026-10-01")),
            Some(d("2026-10-11"))
        );
        assert_eq!(
            arrives(3000, 2600, Some(700.0), d("2026-10-01")),
            None,
            "already there"
        );
        assert_eq!(pace(&[], d("2026-10-01")), None);
    }

    #[test]
    fn a_date_is_read_the_way_people_write_it() {
        let today = d("2026-12-22");
        let read = |s: &str| read_date(s, today).map(|d| d.to_string());
        for (words, date) in [
            ("2027-03-01", "2027-03-01"),
            ("March 1", "2027-03-01"),
            ("1 march", "2027-03-01"),
            ("by the 1st of March", "2027-03-01"),
            ("Mar 1, 2028", "2028-03-01"),
            ("sept. 30", "2027-09-30"),
            ("Dec 22", "2026-12-22"),
            ("dec 21", "2027-12-21"),
            ("march", "2027-03-31"),
            ("february 2028", "2028-02-29"),
            ("feb 29", "2028-02-29"),
            ("30 days", "2027-01-21"),
            ("12 weeks from now", "2027-03-16"),
            ("in 3 months", "2027-03-22"),
            ("1 year", "2027-12-22"),
        ] {
            assert_eq!(read(words).as_deref(), Some(date), "{words}");
        }
        for words in [
            "",
            "soon",
            "3/1",
            "march 32",
            "feb 30 2027",
            "1 2 march",
            "march april",
            "ma",
            "2027",
            "12",
            "99999999999 days",
            "4000000000 years",
            "1x march",
        ] {
            assert_eq!(read(words), None, "{words}");
        }
    }

    #[test]
    fn the_words_a_day_that_make_a_date_count_today() {
        let today = d("2026-12-22");
        assert_eq!(a_day(10_000, 80_000, d("2027-03-01"), today), Some(1000));
        // Rounded up, or the last day falls short.
        assert_eq!(a_day(0, 100, d("2026-12-24"), today), Some(34));
        assert_eq!(a_day(0, 100, today, today), Some(100));
        assert_eq!(a_day(0, 100, d("2026-12-21"), today), None, "gone by");
        assert_eq!(a_day(100, 100, d("2027-03-01"), today), None, "reached");
    }
}
