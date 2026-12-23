//! How the book is coming along: the Progress page with the book against its
//! goal, the pace lately, the words of each recent week and the length of
//! each chapter, and the box where the goals are set. Nothing to keep up
//! with: no streaks, no days in a row, and a quiet week is just a short bar.

use super::*;
use crate::text::{count, width};
use chrono::{Datelike, NaiveDate};
use grimoire_core::days;

/// How many weeks the page shows.
const WEEKS: usize = 8;
const PAGE_W: u16 = 74;
/// Where the figures start, after what they are.
const LABEL_W: usize = 13;
/// How tall the columns of the chapters are.
const SHAPE_H: usize = 3;

/// "March 1", with the year when it isn't this one.
fn short_date(date: NaiveDate, today: NaiveDate) -> String {
    if date.year() == today.year() {
        date.format("%B %-d").to_string()
    } else {
        date.format("%B %-d, %Y").to_string()
    }
}

/// "1,204 words", or "−20 words" after a day of cutting.
fn words(n: i64) -> String {
    let some = count(n.unsigned_abs() as usize, "word");
    if n < 0 { format!("−{some}") } else { some }
}

/// The book's words when today began: what a day's share is worked out from,
/// so it holds still while the words come.
fn at_day_start(app: &App) -> usize {
    let total = app.project.total_words();
    total.saturating_sub(app.today_words().max(0) as usize)
}

/// Each chapter's length, in order, with its part. A chapter is whatever in
/// the manuscript holds scenes.
fn chapters(app: &App) -> Vec<(Option<usize>, usize, usize)> {
    let nodes = &app.project.nodes;
    let parents = app.project.parents();
    (0..nodes.len())
        .filter(|&i| {
            let n = &nodes[i];
            let scene = |&c: &usize| nodes[c].kind == project::Kind::Scene;
            n.kind == project::Kind::Container && n.in_manuscript && n.children.iter().any(scene)
        })
        .map(|i| (parents[i], i, app.project.subtree_words(i)))
        .collect()
}

pub(super) fn draw_progress(f: &mut Frame, app: &App, area: Rect, t: &Theme) {
    let today = chrono::Local::now().date_naive();
    let record = days::read(&app.project.root);
    let mut weeks = days::weeks(&record, today, WEEKS);
    if weeks.iter().all(|w| w.1 == 0) {
        weeks.clear();
    }
    let facts = facts(app, &record, today, t);
    let mut shape = chapters(app);
    if app.project.total_words() == 0 || shape.len() < 2 {
        shape.clear();
    }
    let week_rows = if weeks.is_empty() { 0 } else { weeks.len() + 2 };
    let shape_rows = if shape.is_empty() { 0 } else { SHAPE_H + 4 };
    let rows = 3 + facts.len() + week_rows + shape_rows;
    let body = kit::Sheet {
        title: "PROGRESS",
        says: &app.project.meta.title,
        foot: "g change the goals   Esc close",
        width: PAGE_W,
        rows: rows as u16,
    }
    .open(f, app, area, t);

    let room = body.width as usize;
    let mut lines = against_the_goal(app, room, t);
    lines.push(Line::default());
    lines.extend(facts);
    let a_day = app.project.meta.daily_target;
    // In a short window the chapters go first, then the oldest weeks.
    let left = (body.height as usize).saturating_sub(lines.len() + 2);
    if left > 0 && !weeks.is_empty() {
        let first = weeks.len().saturating_sub(left);
        lines.push(Line::default());
        lines.push(heading("Each week", "", room, t));
        lines.extend(week_bars(&weeks[first..], a_day, today, room, t));
    }
    if shape_rows > 0 && lines.len() + shape_rows <= body.height as usize {
        lines.push(Line::default());
        lines.extend(chapter_columns(app, &shape, room, t));
    }
    f.render_widget(Paragraph::new(lines), body);
}

fn heading(left: &str, right: &str, room: usize, t: &Theme) -> Line<'static> {
    let right = truncate(right, room.saturating_sub(width(left) + 2));
    let gap = room.saturating_sub(width(left) + width(&right));
    Line::from(vec![
        Span::styled(left.to_string(), Style::default().fg(t.accent)),
        Span::styled(
            format!("{}{right}", " ".repeat(gap)),
            Style::default().fg(t.dim),
        ),
    ])
}

/// "10,149 of 80,000 words … 12%" and the bar under it.
fn against_the_goal(app: &App, room: usize, t: &Theme) -> Vec<Line<'static>> {
    let total = app.project.total_words();
    let goal = app.project.meta.target_words.max(1);
    let share = (total as f64 / goal as f64).min(1.0);
    let percent = if total > 0 && share < 0.01 {
        "less than 1%".to_string()
    } else {
        format!("{}%", (share * 100.0).floor())
    };
    let (n, of) = (thousands(total), format!(" of {}", count(goal, "word")));
    let gap = room.saturating_sub(width(&n) + width(&of) + width(&percent));
    let filled = match (share * room as f64).round() as usize {
        0 if total > 0 => 1,
        n => n,
    };
    vec![
        Line::from(vec![
            Span::styled(n, Style::default().fg(t.text).add_modifier(Modifier::BOLD)),
            Span::styled(of, Style::default().fg(t.dim)),
            Span::styled(
                format!("{}{percent}", " ".repeat(gap)),
                Style::default().fg(t.accent),
            ),
        ]),
        Line::from(vec![
            Span::styled("━".repeat(filled), Style::default().fg(t.accent)),
            Span::styled("─".repeat(room - filled), Style::default().fg(t.border)),
        ]),
    ]
}

/// Today, this week, the pace, and where it leads.
fn facts(app: &App, record: &[days::Day], today: NaiveDate, t: &Theme) -> Vec<Line<'static>> {
    let meta = &app.project.meta;
    let total = app.project.total_words();
    let goal = meta.target_words.max(1);
    let dim = Style::default().fg(t.dim);
    let text = Style::default().fg(t.text);
    let accent = Style::default().fg(t.accent);
    let fact = |label: &str, figure: String, ink: Style, rest: String| {
        Line::from(vec![
            Span::styled(crate::text::pad(label, LABEL_W), dim),
            Span::styled(figure, ink),
            Span::styled(rest, dim),
        ])
    };
    let written = app.today_words();
    let done = written >= meta.daily_target as i64;
    let mut out = vec![fact(
        "Today",
        words(written),
        if done { accent } else { text },
        format!(" of the {} you aim for", thousands(meta.daily_target)),
    )];
    let weeks = days::weeks(record, today, 1);
    let this_week = weeks.last().map_or(0, |&(_, w)| w);
    if this_week != written {
        out.push(fact("This week", words(this_week), text, String::new()));
    }
    // A few words a week isn't a pace yet, and no date comes of it.
    let pace = days::pace(record, today).filter(|&p| p >= 50.0);
    match pace {
        Some(p) => out.push(fact(
            "Lately",
            format!("about {}", words((p.round() as i64).max(1))),
            text,
            " a week".into(),
        )),
        None => out.push(fact(
            "Lately",
            String::new(),
            text,
            "write a little, and your pace shows up here".into(),
        )),
    }
    if total >= goal {
        out.push(fact(
            "The goal",
            "reached. Lovely work.".into(),
            accent,
            String::new(),
        ));
        return out;
    }
    if pace.is_some() {
        out.push(match days::arrives(total, goal, pace, today) {
            Some(when) => fact(
                "The goal",
                format!("around {}", short_date(when, today)),
                text,
                " at that pace".into(),
            ),
            None => fact(
                "The goal",
                String::new(),
                text,
                "a long way off at that pace, and that's fine".into(),
            ),
        });
    }
    if let Some(by) = meta.finish_by {
        let (figure, rest) = match days::a_day(at_day_start(app), goal, by, today) {
            Some(n) => (
                format!("{} a day", words(n as i64)),
                format!(" gets you there by {}", short_date(by, today)),
            ),
            None => (
                String::new(),
                format!(
                    "{} has gone by. Pick another, or none.",
                    short_date(by, today)
                ),
            ),
        };
        out.push(fact("Your date", figure, text, rest));
    }
    out
}

/// Each week, as a bar against the best of them.
fn week_bars(
    weeks: &[(NaiveDate, i64)],
    a_day: usize,
    today: NaiveDate,
    room: usize,
    t: &Theme,
) -> Vec<Line<'static>> {
    // Against the best of them, but never less than one good day: a first
    // week of twenty words shouldn't fill the page.
    let most = weeks.iter().map(|w| w.1).max().unwrap_or(0);
    let most = most.max(a_day as i64).max(1);
    let this_week = days::week_of(today);
    let bar_w = room.saturating_sub(LABEL_W + 9);
    weeks
        .iter()
        .enumerate()
        .map(|(i, &(monday, words))| {
            let label = if monday == this_week {
                "this week".to_string()
            } else {
                monday.format("%b %-d").to_string()
            };
            let ink = if t.is_rainbow() {
                t.hue(i as f32 * 360.0 / WEEKS as f32)
            } else {
                t.accent
            };
            let len = (words.max(0) as f64 / most as f64 * bar_w as f64).round() as usize;
            let bar = match len {
                0 if words > 0 => "▏".to_string(),
                n => "▇".repeat(n),
            };
            let n = thousands(words.unsigned_abs() as usize);
            let n = if words < 0 { format!("−{n}") } else { n };
            Line::from(vec![
                Span::styled(
                    crate::text::pad(&label, LABEL_W),
                    Style::default().fg(t.dim),
                ),
                Span::styled(bar, Style::default().fg(ink)),
                Span::styled(format!(" {n}"), Style::default().fg(t.text)),
            ])
        })
        .collect()
}

/// Every chapter as a column as tall as it is long, with a gap between the
/// parts and the one you're in standing out.
fn chapter_columns(
    app: &App,
    all: &[(Option<usize>, usize, usize)],
    room: usize,
    t: &Theme,
) -> Vec<Line<'static>> {
    let nodes = &app.project.nodes;
    let most = all.iter().map(|c| c.2).max().unwrap_or(0).max(1);
    let longest = all.iter().max_by_key(|c| c.2).filter(|c| c.2 > 0);
    let right = longest.map_or(String::new(), |&(_, i, n)| {
        format!("the longest: {}, {}", nodes[i].title, count(n, "word"))
    });
    let mut out = vec![heading("Each chapter", &right, room, t), Line::default()];
    let parts = all.windows(2).filter(|w| w[0].0 != w[1].0).count();
    // As wide as they fit: 3 and a gap, 2 and a gap, or 1 beside the next.
    let fits = |w: usize, gap: usize| all.len() * (w + gap) + parts * 2 <= room;
    let (w, gap) = [(4, 1), (3, 1), (2, 1), (1, 1), (1, 0)]
        .into_iter()
        .find(|&(w, gap)| fits(w, gap))
        .unwrap_or((1, 0));
    let open = app.open.and_then(|i| app.project.parents()[i]);
    const EIGHTHS: [&str; 9] = [" ", "▁", "▂", "▃", "▄", "▅", "▆", "▇", "█"];
    for row in (0..SHAPE_H).rev() {
        let mut spans = Vec::new();
        for (k, &(part, i, n)) in all.iter().enumerate() {
            if k > 0 && all[k - 1].0 != part {
                spans.push(Span::raw("  "));
            }
            // At least a sliver, so an empty chapter still has its place.
            let tall = (n * SHAPE_H * 8).div_ceil(most).max(1);
            let cell = tall.saturating_sub(row * 8).min(8);
            let ink = if Some(i) == open { t.accent } else { t.dim };
            spans.push(Span::styled(
                EIGHTHS[cell].repeat(w),
                Style::default().fg(ink),
            ));
            spans.push(Span::raw(" ".repeat(gap)));
        }
        out.push(Line::from(spans));
    }
    // The parts by name, each under its own chapters.
    let mut names = Vec::new();
    let mut k = 0;
    while k < all.len() {
        let part = all[k].0;
        let n = all[k..].iter().take_while(|c| c.0 == part).count();
        let wide = n * (w + gap);
        let name = part
            .filter(|&p| nodes[p].kind == project::Kind::Container)
            .map_or("", |p| nodes[p].title.as_str());
        let name = crate::text::pad(&truncate(name, wide.saturating_sub(1)), wide + 2);
        names.push(Span::styled(name, Style::default().fg(t.dim)));
        k += n;
    }
    out.push(Line::from(names));
    out
}

/// What the Goals box offers to start from: a name, the book's words, a
/// day's, and how many days it takes when it's a race with the calendar.
pub const PRESETS: [(&str, usize, usize, Option<i64>); 3] = [
    ("a novel", 80_000, 1_000, None),
    ("a short story", 5_000, 500, None),
    ("a month of drafting", 50_000, 1_667, Some(30)),
];

/// The rows of the Goals box.
const BOOK: usize = 0;
const BY: usize = 1;
const DAY: usize = 2;
const START_FROM: usize = 3;

impl App {
    pub(in crate::app) fn open_progress(&mut self) {
        self.note_day(true);
        self.overlay = Overlay::Progress;
    }

    pub(in crate::app) fn open_goals(&mut self) {
        let meta = &self.project.meta;
        let today = chrono::Local::now().date_naive();
        self.caret = None;
        self.overlay = Overlay::Goals {
            sel: BOOK,
            book: thousands(meta.target_words),
            by: meta
                .finish_by
                .map_or(String::new(), |d| short_date(d, today)),
            day: thousands(meta.daily_target),
            fresh: true,
        };
    }

    pub(super) fn on_goals_key(&mut self, key: Key) {
        let today = chrono::Local::now().date_naive();
        let written = at_day_start(self);
        let kept = self.project.meta.daily_target;
        let Overlay::Goals {
            sel,
            book,
            by,
            day,
            fresh,
        } = &mut self.overlay
        else {
            return;
        };
        match key {
            Key::Enter => return self.save_goals(),
            Key::Esc => {
                self.overlay = Overlay::None;
                self.msg = "goals left as they were".into();
                return;
            }
            Key::Up | Key::BackTab | Key::Down | Key::Tab => {
                let step = if matches!(key, Key::Down | Key::Tab) {
                    1
                } else {
                    START_FROM
                };
                *sel = (*sel + step) % (START_FROM + 1);
                *fresh = true;
                self.caret = None;
                return;
            }
            _ => {}
        }
        match *sel {
            BOOK => line::number(book, &mut self.caret, key, 7, fresh),
            BY => line::edit(by, &mut self.caret, key, 24, |_| true),
            DAY => {
                line::number(day, &mut self.caret, key, 7, fresh);
                return;
            }
            _ => {
                let at = PRESETS
                    .iter()
                    .position(|p| is_preset(p, book, day))
                    .map(|i| i as isize);
                let n = PRESETS.len() as isize;
                let to = match key {
                    Key::Right | Key::Char(' ') => at.map_or(0, |i| (i + 1) % n),
                    Key::Left => at.map_or(n - 1, |i| (i + n - 1) % n),
                    _ => return,
                };
                let (_, words, a_day, days) = PRESETS[to as usize];
                *book = thousands(words);
                *day = thousands(a_day);
                // Today is the first of them.
                *by = days.map_or(String::new(), |n| {
                    short_date(today + chrono::Duration::days(n - 1), today)
                });
                return;
            }
        };
        // With a date to be done by, a day's words follow from it; without
        // one, they go back to what they were.
        let goal = line::figure(book).unwrap_or(0);
        if *sel == BY && by.trim().is_empty() {
            *day = thousands(kept);
        } else if let Some(date) = days::read_date(by, today)
            && let Some(n) = days::a_day(written, goal, date, today)
        {
            *day = thousands(n);
        }
    }

    fn save_goals(&mut self) {
        let today = chrono::Local::now().date_naive();
        let Overlay::Goals {
            sel, book, by, day, ..
        } = &mut self.overlay
        else {
            return;
        };
        let (book, day) = (line::figure(book), line::figure(day));
        let (Some(book @ 1..), Some(day @ 1..)) = (book, day) else {
            *sel = if book.is_some_and(|n| n > 0) {
                DAY
            } else {
                BOOK
            };
            self.msg = "a goal needs a number above zero".into();
            return;
        };
        let date = days::read_date(by, today);
        if date.is_none() && !by.trim().is_empty() {
            *sel = BY;
            self.msg = "that isn't a date yet: try March 1, or 12 weeks, or leave it empty".into();
            return;
        }
        match grimoire_core::submission::save_goals(&self.project.root, book, day, date) {
            Ok(()) => {
                let meta = &mut self.project.meta;
                (meta.target_words, meta.daily_target, meta.finish_by) = (book, day, date);
                self.overlay = Overlay::None;
                let by = date.map_or(String::new(), |d| format!(" by {}", short_date(d, today)));
                self.msg = format!(
                    "goals saved: {}{by}, {} a day",
                    count(book, "word"),
                    thousands(day)
                );
            }
            Err(e) => self.msg = format!("{e:#}"),
        }
    }
}

fn is_preset(p: &(&str, usize, usize, Option<i64>), book: &str, day: &str) -> bool {
    line::figure(book) == Some(p.1) && line::figure(day) == Some(p.2)
}

/// What the date typed so far comes to.
fn about_the_date(app: &App, by: &str, book: &str) -> String {
    let today = chrono::Local::now().date_naive();
    if by.trim().is_empty() {
        return "A day you'd like to be done by, if there is one: March 1, or 12 weeks. Empty is fine."
            .into();
    }
    let Some(date) = days::read_date(by, today) else {
        return "That isn't a date yet. Try March 1, or 12 weeks, or leave it empty.".into();
    };
    let whole = date.format("%A, %B %-d, %Y");
    let goal = line::figure(book).unwrap_or(0);
    match days::a_day(at_day_start(app), goal, date, today) {
        Some(n) => format!("{whole}. From today that's {} a day.", count(n, "word")),
        None if date < today => format!("{whole}. That day has gone by."),
        None => format!("{whole}. The words are there already."),
    }
}

pub(super) fn draw_goals(f: &mut Frame, app: &App, area: Rect, t: &Theme) {
    let Overlay::Goals {
        sel,
        book,
        by,
        day,
        fresh,
    } = &app.overlay
    else {
        return;
    };
    let number = |buf, row: usize| kit::Value::Typed {
        buf,
        ghost: "",
        most: 9,
        after: "words",
        picked: row == *sel && *fresh,
    };
    let names = PRESETS.map(|p| p.0);
    let chosen = PRESETS.iter().position(|p| is_preset(p, book, day));
    let about_date = about_the_date(app, by, book);
    let about_preset = match chosen.map(|i| PRESETS[i]) {
        Some((name, words, a_day, None)) => {
            format!(
                "{}: {} words, {} a day.",
                kit::sentence(name),
                thousands(words),
                thousands(a_day)
            )
        }
        Some((name, words, a_day, Some(days))) => format!(
            "{}: {} words in {days} days, {} a day.",
            kit::sentence(name),
            thousands(words),
            thousands(a_day)
        ),
        None => "Numbers to begin with. They're yours to change.".into(),
    };
    kit::Form {
        title: "GOALS",
        says: "What you're aiming for. A day you don't write is just a day.",
        rows: vec![
            kit::Row {
                label: "The whole book",
                value: number(book, BOOK),
                about: "How long the finished draft should be. Notes to yourself never count.",
            },
            kit::Row {
                label: "Done by",
                value: kit::Value::Typed {
                    buf: by,
                    ghost: "no date",
                    most: 26,
                    after: "",
                    picked: false,
                },
                about: &about_date,
            },
            kit::Row {
                label: "Each day",
                value: number(day, DAY),
                about: "What the count of today's words is held against, at the bottom left of the desk.",
            },
            kit::Row {
                label: "Start from",
                value: kit::Value::OneOf(&names, chosen),
                about: &about_preset,
            },
        ],
        sel: *sel,
        enter: "keep them",
        esc: "leave them",
        width: 72,
    }
    .draw(f, app, area, t);
}
