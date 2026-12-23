//! The first thing there is while there's no book yet: a quiet page with the
//! ways in. Nothing is made on disk until one of them is taken.

use super::*;
use crate::app::click::Hit;
use crate::hint;
use crate::scene::{self, Cell, Ink, Phase, Scenery};
use crate::text::width;
use crate::theme::mix;
use ratatui::style::Color;

/// A way in: what it's called, and what it comes to.
struct Way {
    name: &'static str,
    /// The letter that does it with Ctrl (or Cmd) from anywhere.
    key: Option<char>,
    about: &'static str,
    go: fn(&mut App),
}

/// The ways in. The ones after the gap are the quieter ones.
const WAYS: [Way; 5] = [
    Way {
        name: "Start a new book",
        key: None,
        about: "Give it a name and start typing. The chapters are laid \
                out for you, and all of it can change.",
        go: |app| app.overlay = Overlay::new_book(),
    },
    Way {
        name: "Bring in a draft",
        key: None,
        about: "A Word, Markdown or text file becomes a book, chapter \
                by chapter. The file itself isn't touched.",
        go: |app| app.offer_path("", true),
    },
    Way {
        name: "Look at an example book",
        key: None,
        about: "Alice in Wonderland, the whole of it, to look around in \
                and try things on.",
        go: App::look_at_example,
    },
    Way {
        name: "Open a book you already have",
        key: None,
        about: "One from another computer or a synced folder, or a copy you \
                saved as a .zip file.",
        go: |app| app.offer_path("", false),
    },
    Way {
        name: "Quit",
        key: Some('Q'),
        about: "Nothing has been made yet, so there's nothing to save.",
        go: |app| app.quit = true,
    },
];

/// Where the quieter ways start.
const QUIETER: usize = 3;

/// As wide as the words under the picture get.
const COLUMN: u16 = 52;

/// The name over the door, as wide as the picture above it.
const NAME: [&str; 3] = [
    "┌─┐ ┬─┐ ┬ ┌┬┐ ┌─┐ ┬ ┬─┐ ┌─┐",
    "│ ┬ ├┬┘ │ │││ │ │ │ ├┬┘ ├┤ ",
    "└─┘ ┴└─ ┴ ┴ ┴ └─┘ ┴ ┴└─ └─┘",
];

const SAYS: &str = "A quiet place to write a novel.";
const PROMISE: &str = "Everything you write stays on this computer, in plain files.";

/// How long the world above takes to grow, in frames of the desk.
const GROWN: f64 = 70.0;

impl App {
    pub(super) fn on_welcome_key(&mut self, key: Key) {
        let Overlay::Welcome { sel } = &mut self.overlay else {
            return;
        };
        if list_nav(key, sel, WAYS.len(), RING) {
            self.doorway = *sel;
            return;
        }
        match key {
            Key::Enter | Key::Char(' ') => {
                let way = &WAYS[(*sel).min(WAYS.len() - 1)];
                self.doorway = *sel;
                (way.go)(self);
            }
            // Leaving is a way of its own, so Esc goes there and lets Enter
            // be the one that leaves.
            Key::Esc => {
                *sel = WAYS.len() - 1;
                self.doorway = *sel;
            }
            Key::F(9) => self.open_theme_picker(),
            Key::Char(c) => {
                let first = |w: &Way| w.name.starts_with(c.to_ascii_uppercase());
                if let Some(i) = WAYS.iter().position(first) {
                    *sel = i;
                    self.doorway = i;
                }
            }
            _ => {}
        }
    }

    /// Ask for a file or a folder, with `typed` in the field already.
    pub(super) fn offer_path(&mut self, typed: &str, draft: bool) {
        self.overlay = Overlay::BookPath {
            buf: typed.to_string(),
            draft,
        };
    }

    /// Something pasted, or a file dropped on the window: most terminals
    /// type its path. It's taken for a draft to bring in, or for the book
    /// that it is.
    pub(super) fn paste_at_the_door(&mut self, text: &str) {
        let typed = text.trim().lines().next().unwrap_or_default().trim();
        if typed.is_empty() {
            return;
        }
        let book = books::typed_path(&grimoire_core::paths::home(), typed)
            .is_some_and(|p| books::is_book(&p) || grimoire_core::shelf::is_copy(&p));
        self.offer_path(typed, !book);
        self.caret = None;
    }
}

/// The rows each piece of the page lies on. What a small window has no room
/// for is left out, the least needed first.
#[derive(Debug, Default, PartialEq)]
struct Plan {
    /// The picture: its first row and how many of its rows there are.
    picture: Option<(u16, u16)>,
    /// The name in large, or in one line.
    name: Option<(u16, bool)>,
    says: Option<u16>,
    /// The first way in, and whether a gap parts the two groups.
    ways: (u16, bool),
    /// What the picked one does: first row, and rows.
    about: Option<(u16, u16)>,
    promise: Option<u16>,
}

fn plan(room: u16) -> Plan {
    let ways = WAYS.len() as u16;
    let mut left = room.saturating_sub(ways);
    let mut full = false;
    let mut take = |n: u16| {
        full |= left < n;
        if !full {
            left -= n;
        }
        !full
    };
    // The most wanted first; where one has no room, the ones after it aren't
    // squeezed in either.
    let name = take(2);
    let about = take(3);
    let gap = take(1);
    let says = name && take(1);
    let picture = take(6);
    let promise = picture && take(2);
    let large = promise && says && take(6);
    let more_sky = if picture {
        let more = left.min(scene::H as u16 - 5);
        left -= more;
        more
    } else {
        0
    };
    // Under the ground a row of air, and another when there's plenty.
    let air = if picture && left >= 4 { 1 } else { 0 };
    left -= air;

    let mut y = left / 2;
    let mut plan = Plan::default();
    if picture {
        let rows = 5 + more_sky;
        plan.picture = Some((y, rows));
        y += rows + 1 + air;
    }
    if name {
        plan.name = Some((y, large));
        y += if large { 3 } else { 1 };
        if says {
            // The large name has a row of air on either side of the line
            // under it.
            y += u16::from(large);
            plan.says = Some(y);
            y += 1;
        }
        y += 1 + 2 * u16::from(large);
    }
    plan.ways = (y, gap);
    y += ways + u16::from(gap);
    if about {
        y += 1;
        plan.about = Some((y, 2));
        y += 2;
    }
    if promise {
        plan.promise = Some(y + 1);
    }
    plan
}

/// The page itself: the whole window, as there's no desk behind it yet.
pub(crate) fn draw_page(f: &mut Frame, app: &App, sel: usize, t: &Theme) {
    let area = f.area();
    if area.width < 4 || area.height < 3 {
        return;
    }
    // The keys, along the bottom, where every box has them.
    let edge = 2.min(area.width / 4);
    let inner = Rect {
        x: area.x + edge,
        width: area.width - 2 * edge,
        ..area
    };
    let foot = hint::foot(
        "↑↓ choose   Enter go   F9 colours",
        inner.width as usize,
        true,
    );
    let foot_h = (foot.len() as u16).min(area.height / 3);
    let body = Rect {
        height: area.height - foot_h - 1,
        ..area
    };
    // With a box up they'd be the wrong keys: the box has its own.
    let here = matches!(app.overlay, Overlay::Welcome { .. });
    for (i, row) in foot.iter().take(foot_h as usize).enumerate() {
        if here {
            kit::foot_row(f, app, inner, body.bottom() + 1 + i as u16, row, t);
        }
    }
    let line = "─".repeat(area.width as usize);
    f.render_widget(
        Span::styled(line, Style::default().fg(t.border)),
        Rect::new(area.x, body.bottom(), area.width, 1),
    );

    let plan = plan(body.height);
    if let Some((y, rows)) = plan.picture {
        draw_world(
            f,
            app,
            Rect {
                y,
                height: rows,
                ..body
            },
            t,
        );
    }
    let middle = |w: u16| Rect {
        x: body.x + (body.width.saturating_sub(w)) / 2,
        width: w.min(body.width),
        height: 1,
        ..body
    };
    if let Some((y, large)) = plan.name {
        let style = Style::default().fg(t.accent).add_modifier(Modifier::BOLD);
        if large && body.width > width(NAME[0]) as u16 {
            let at = middle(width(NAME[0]) as u16);
            for (i, row) in NAME.iter().enumerate() {
                let y = y + i as u16;
                f.render_widget(Span::styled(*row, style), Rect { y, ..at });
            }
        } else {
            let name = "G R I M O I R E";
            let y = y + u16::from(large);
            f.render_widget(
                Span::styled(name, style),
                Rect {
                    y,
                    ..middle(width(name) as u16)
                },
            );
        }
    }
    if let Some(y) = plan.says {
        f.render_widget(
            Span::styled(SAYS, Style::default().fg(t.text)),
            Rect {
                y,
                ..middle(width(SAYS) as u16)
            },
        );
    }

    // The ways in. In a window with fewer rows than that, the ones around
    // the picked one.
    let column = middle(COLUMN.min(body.width.saturating_sub(4).max(1)));
    let (top, gap) = plan.ways;
    let seen = (body.bottom().saturating_sub(top) as usize).min(WAYS.len());
    let first = kit::first_shown(sel, WAYS.len(), seen);
    for (i, way) in WAYS.iter().enumerate().skip(first).take(seen) {
        let y = top + (i - first) as u16 + u16::from(gap && i >= QUIETER);
        let at = Rect { y, ..column };
        let room = at.width as usize;
        let key = way
            .key
            .map_or(String::new(), |c| format!("{}{c}", app.mod_label()));
        f.render_widget(kit::keyed_row(i == sel, way.name, &key, room, t), at);
        app.lands(at, Hit::Choose(i));
    }

    // What the picked one does; or, for as long as it's there, what the
    // desk has to say.
    let Some((y, rows)) = plan.about else {
        return;
    };
    let under = Rect {
        x: column.x + 2.min(column.width),
        y,
        width: column.width.saturating_sub(2),
        height: rows + if plan.promise.is_some() { 2 } else { 0 },
    };
    if app.msg.is_empty() || !here {
        let about = WAYS.get(sel).map_or("", |w| w.about);
        f.render_widget(
            Paragraph::new(wrapped(about, under.width)).style(Style::default().fg(t.dim)),
            Rect {
                height: rows,
                ..under
            },
        );
        if let Some(y) = plan.promise {
            f.render_widget(
                Span::styled(PROMISE, Style::default().fg(t.dim)),
                Rect {
                    y,
                    ..middle(width(PROMISE) as u16)
                },
            );
        }
    } else {
        f.render_widget(
            Paragraph::new(wrapped(&app.msg, under.width)).style(Style::default().fg(t.accent)),
            under,
        );
        app.lands(under, Hit::Hush);
    }
}

/// What the desk has to say while a box is up over the page: along the
/// bottom, where the desk says it too.
pub(crate) fn draw_said(f: &mut Frame, app: &App, t: &Theme) {
    let area = f.area();
    if app.msg.is_empty() || area.width < 4 {
        return;
    }
    let said = wrapped(&app.msg, area.width - 4);
    let h = (said.len() as u16).min(area.height / 3);
    let at = Rect::new(2, area.height - h, area.width - 4, h);
    f.render_widget(
        Clear,
        Rect {
            x: 0,
            width: area.width,
            ..at
        },
    );
    f.render_widget(
        Paragraph::new(said).style(Style::default().fg(t.accent)),
        at,
    );
    app.lands(at, Hit::Hush);
}

fn wrapped(words: &str, room: u16) -> Vec<Line<'static>> {
    let sentence = kit::sentence(words);
    wrap_words(&sentence, room as usize)
        .into_iter()
        .map(Line::from)
        .collect()
}

/// The world of the theme, as wide as the window: in the middle as the
/// Pomodoro draws it, and to both sides the same country, going off into the
/// window's own colour. It grows while it's looked at, then stays.
fn draw_world(f: &mut Frame, app: &App, at: Rect, t: &Theme) {
    let grown = (app.frame as f64 / GROWN).min(1.0);
    let place = Scenery::for_theme(t.world());
    let mut world = scene::render(place, Phase::Focus, grown, false, app.frame);
    // The Pomodoro marks on the ground how far along it is. Here the ground
    // is only ground, as it is when no timer runs.
    let still = scene::render(place, Phase::Idle, 0.0, false, app.frame);
    world[scene::H - 1].clone_from(&still[scene::H - 1]);
    let around = country(&world, place);
    let (w, h) = (scene::W as i32, scene::H as u16);
    let left = at.x as i32 + (at.width as i32 - w) / 2;
    // The sky goes up as far as there is window.
    let ground = at.bottom() - 1;
    let reach = (at.width as i32 / 2).clamp(1, 78) as f32;
    let buf = f.buffer_mut();
    for y in 0..=ground {
        let up = ground - y;
        for x in at.x..at.right() {
            let dx = x as i32 - left;
            let here = (0..w).contains(&dx);
            let away = if here {
                0.0
            } else {
                let past = if dx < 0 { -dx } else { dx - w + 1 };
                (past as f32 / (reach - w as f32 / 2.0).max(1.0)).min(1.0)
            };
            let drawn = if here { &world } else { &around };
            let cell = (up < h && up < at.height)
                .then(|| drawn[(h - 1 - up) as usize][dx.rem_euclid(w) as usize])
                .filter(|(ch, _)| *ch != ' ');
            let (ch, colour) = match cell {
                Some((ch, ink)) => (ch, crate::ui::scene_colour(ink, t, false)),
                None if !here || up >= h => match star(x, y, app.frame) {
                    Some((ch, bright)) => (ch, mix(t.ground, t.dim, bright)),
                    None => continue,
                },
                None => continue,
            };
            let colour = if away > 0.0 {
                mix(colour, t.ground, 0.25 + 0.75 * away)
            } else {
                colour
            };
            if colour != Color::Reset
                && let Some(c) = buf.cell_mut((x, y))
            {
                c.set_char(ch).set_fg(colour);
            }
        }
    }
}

/// The country on both sides of the world in the middle: the same hills and
/// trees, without what was built there, and the ground whole where it stood.
fn country(world: &[Vec<Cell>], place: Scenery) -> Vec<Vec<Cell>> {
    // A mountain is one of a range. A cabin is the only one for miles, and
    // so are a lone peak, a lighthouse and a boat.
    let stays = |(ch, ink): Cell| match (place, ink) {
        (Scenery::Peaks, Ink::Stone) => ch == '█',
        (Scenery::Peaks | Scenery::Lake, Ink::Trunk) => ch == '┃',
        (Scenery::Wave, Ink::Snow | Ink::Trunk) | (Scenery::Lighthouse, Ink::Snow) => false,
        (Scenery::Synthwave, Ink::Accent) => matches!(ch, '━' | '─'),
        // Of the farm, only the fence, and of the cats, only their table.
        (Scenery::Farm, _) => ch == '┼' || (ink, ch) == (Ink::Trunk, '─') || ink == Ink::Ground,
        (Scenery::Synthwave | Scenery::Cats, Ink::Flower) => false,
        (Scenery::Balloons, Ink::Flower | Ink::Trunk) => false,
        _ => stands_still(ink),
    };
    // What a hole is filled with, by what is on both sides of it.
    let calm = |ch| matches!(ch, '≈' | '~' | '◠');
    let between = |a: Cell, b: Cell| match (a.1, b.1) {
        _ if calm(a.0) && calm(b.0) => Some(('≈', Ink::Water)),
        (one, other) if one == other && place != Scenery::Cats => {
            let solid = |ch| matches!(ch, '▁'..='█' | '▌' | '▐' | '━' | '─');
            let fill = if a.0 == b.0 { a.0 } else { '█' };
            (solid(a.0) && solid(b.0)).then_some((fill, one))
        }
        _ => None,
    };
    let whole = |row: &Vec<Cell>| {
        let mut out: Vec<Cell> = row
            .iter()
            .map(|c| if stays(*c) { *c } else { (' ', Ink::Sky) })
            .collect();
        for a in 0..out.len() {
            let next = (a + 1..out.len()).find(|x| out[*x].0 != ' ');
            if let Some(b) = next.filter(|b| (2..=8).contains(&(b - a)))
                && let Some(cell) = between(out[a], out[b])
            {
                out[a..=b].fill(cell);
            }
        }
        out
    };
    world.iter().map(whole).collect()
}

/// What there can be more than one of: the country goes on to both sides,
/// and the sun, the moon and whoever lives there don't.
fn stands_still(ink: Ink) -> bool {
    matches!(
        ink,
        Ink::Tree
            | Ink::Trunk
            | Ink::Flower
            | Ink::Ground
            | Ink::Water
            | Ink::Foam
            | Ink::Snow
            | Ink::Sand
            | Ink::Glow(_)
    )
}

/// A star here, and how bright: few, far apart, each breathing in its own
/// time.
fn star(x: u16, y: u16, frame: u64) -> Option<(char, f32)> {
    let mut n = (u32::from(x) << 16 | u32::from(y)).wrapping_mul(0x9E37_79B1);
    n ^= n >> 15;
    n = n.wrapping_mul(0x85EB_CA77);
    n ^= n >> 13;
    if !n.is_multiple_of(61) {
        return None;
    }
    let slow = 60 + (n >> 8) % 70;
    let at = (frame as f32 + (n >> 4) as f32 % 997.0) / slow as f32;
    let bright = 0.35 + 0.35 * (at * std::f32::consts::TAU).sin().abs();
    Some((
        if (n >> 16).is_multiple_of(5) {
            '+'
        } else {
            '·'
        },
        bright,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What a way does is said whole: two rows is all it has.
    #[test]
    fn what_a_way_does_fits_its_two_rows() {
        for way in &WAYS {
            let rows = wrapped(way.about, COLUMN - 2);
            assert!(rows.len() <= 2, "{}: {rows:?}", way.name);
        }
    }

    /// Every row a piece of the page takes, so none may be named twice.
    fn rows(p: &Plan) -> Vec<u16> {
        let mut out = Vec::new();
        if let Some((y, n)) = p.picture {
            out.extend(y..y + n);
        }
        if let Some((y, large)) = p.name {
            out.extend(y..y + if large { 3 } else { 1 });
        }
        out.extend(p.says);
        let (y, gap) = p.ways;
        for i in 0..WAYS.len() {
            out.push(y + i as u16 + u16::from(gap && i >= QUIETER));
        }
        if let Some((y, n)) = p.about {
            out.extend(y..y + n);
        }
        out.extend(p.promise);
        out
    }

    #[test]
    fn the_page_fits_any_window_and_nothing_lies_on_anything() {
        for room in WAYS.len() as u16..90 {
            let p = plan(room);
            let mut all = rows(&p);
            let n = all.len();
            assert!(all.is_sorted(), "{room}: {p:?}");
            all.dedup();
            assert_eq!(all.len(), n, "two on one row at {room}: {p:?}");
            assert!(all.last() < Some(&room), "{room}: {p:?}");
        }
    }

    /// The tower, the castle and the cabin stand once, and there's no hole
    /// in the hills beside them where they'd have been.
    #[test]
    fn the_country_goes_on_without_what_was_built_there() {
        let around = |place| country(&scene::render(place, Phase::Focus, 1.0, false, 0), place);
        for place in [Scenery::Tower, Scenery::Castle, Scenery::Lighthouse] {
            for row in around(place) {
                let hills: String = row.iter().map(|c| c.0).collect();
                assert!(!hills.trim().contains(' '), "{place:?}: {hills}");
                let built = |c: &Cell| matches!(c.1, Ink::Stone | Ink::Snow | Ink::Warn);
                assert!(!row.iter().any(built), "{place:?}: {hills}");
            }
        }
        for alone in [Scenery::Cats, Scenery::Balloons, Scenery::Farm] {
            let left = around(alone).concat();
            let whose = |c: &Cell| c.1 == Ink::Flower || matches!(c.0, '▄' | '▟' | '▙' | '│');
            let kept = left.iter().filter(|c| whose(c) && c.1 != Ink::Tree);
            assert_eq!(kept.count(), 0, "{alone:?} has company: {left:?}");
        }
        let peaks: Vec<Cell> = around(Scenery::Peaks).concat();
        assert!(peaks.iter().any(|(_, ink)| *ink == Ink::Stone), "no range");
        assert!(!peaks.contains(&('▙', Ink::Trunk)), "a cabin on every hill");
    }

    #[test]
    fn more_room_never_takes_a_piece_away() {
        let pieces = |p: &Plan| {
            [
                p.name.is_some(),
                p.about.is_some(),
                p.says.is_some(),
                p.picture.is_some(),
                p.promise.is_some(),
                p.name.is_some_and(|(_, large)| large),
            ]
        };
        for room in WAYS.len() as u16..90 {
            let (less, more) = (pieces(&plan(room)), pieces(&plan(room + 1)));
            for (a, b) in less.iter().zip(more) {
                assert!(
                    !*a || b,
                    "{room}: {:?} then {:?}",
                    plan(room),
                    plan(room + 1)
                );
            }
        }
    }
}
