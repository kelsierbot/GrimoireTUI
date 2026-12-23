//! The boxes that come up over the desk. Each module holds one overlay (or a
//! tight group of them): the keys it answers to and how it is drawn, side by
//! side. A child of `app`, so the key handlers work on the App's own state.

use super::*;
use crate::hint::{hint_line, key_style};
use crate::music::State as MusicState;
use crate::text::{count, thousands, truncate, wrap_words};
use crate::ui::{centred, pane_block};
use ratatui::Frame;
use ratatui::layout::{Constraint, Layout};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Clear, Paragraph};
pub(in crate::app) use readers::HowMuch;

mod about;
mod cards;
mod command;
mod conflicts;
mod details;
mod find;
mod help;
pub(crate) mod kept;
mod kit;
mod line;
mod looks;
mod marks;
mod menu;
mod naming;
mod new_book;
mod pages;
mod picking;
mod player;
mod progress;
mod readers;
mod reading;
mod recover;
mod session_list;
mod shelf;
mod spelling;
mod versions;
pub(crate) mod welcome;

pub use details::Field as DetailField;
#[cfg(test)]
pub(crate) use help::lay_out as help_lay_out;
pub(in crate::app) use menu::Led;
#[cfg(test)]
pub(crate) use menu::about_row;

impl Overlay {
    /// Whether what's up takes the whole of the attention: the desk behind it
    /// goes quiet and takes no clicks. Not the ones that are about the desk:
    /// the find bar, a word's spellings, the bar that reads aloud, and the
    /// colours being tried on.
    pub fn stands_alone(&self) -> bool {
        !matches!(
            self,
            Overlay::None
                | Overlay::Find { .. }
                | Overlay::Spelling { .. }
                | Overlay::Reading
                | Overlay::Themes { .. }
                | Overlay::Custom { .. }
        )
    }

    /// The row that's picked in the box that's up, if it has rows.
    pub(super) fn row_mut(&mut self) -> Option<&mut usize> {
        match self {
            // The scenes of one session lie over the list of sessions.
            Overlay::Sessions {
                changes: Some((_, _, sel)),
                ..
            } => Some(sel),
            Overlay::Custom { field: sel, .. } => Some(sel),
            Overlay::Menu { sel }
            | Overlay::Welcome { sel }
            | Overlay::Sub { sel, .. }
            | Overlay::NewBook { sel, .. }
            | Overlay::Details { sel, .. }
            | Overlay::Goals { sel, .. }
            | Overlay::Sprint { sel, .. }
            | Overlay::Voices { sel, .. }
            | Overlay::Pick { sel, .. }
            | Overlay::Themes { sel, .. }
            | Overlay::Sources { sel }
            | Overlay::Conflicts { sel }
            | Overlay::Settle { sel, .. }
            | Overlay::Help { sel, .. }
            | Overlay::Recover { sel, .. }
            | Overlay::Marks { sel, .. }
            | Overlay::Palette { sel, .. }
            | Overlay::FindBook { sel, .. }
            | Overlay::Names { sel, .. }
            | Overlay::Sessions { sel, .. }
            | Overlay::Export { sel, .. }
            | Overlay::Look { sel, .. }
            | Overlay::Paperback { sel, .. }
            | Overlay::Ebook { sel, .. }
            | Overlay::Author { sel, .. }
            | Overlay::Kept { sel, .. }
            | Overlay::Taught { sel, .. }
            | Overlay::Spelling { sel, .. }
            | Overlay::Cork { sel, .. }
            | Overlay::History { sel, .. }
            | Overlay::Player { sel, .. } => Some(sel),
            _ => None,
        }
    }
}

impl App {
    /// Words pasted or dropped on the window: into the box that's up, when it
    /// has somewhere for them, and onto the page when there's no box.
    pub fn on_paste(&mut self, text: &str) {
        self.go_on();
        if matches!(self.overlay, Overlay::None) {
            self.paste(text);
        } else if self.overlay_takes_text() {
            self.paste_in_box(text);
        }
    }

    /// Paste into the box that's up. Its rows are one line each, so a line
    /// break in the middle becomes a space, and so does a tab: words that
    /// were apart stay apart.
    pub fn paste_in_box(&mut self, text: &str) {
        if matches!(self.overlay, Overlay::Welcome { .. }) {
            return self.paste_at_the_door(text);
        }
        if matches!(self.overlay, Overlay::Pick { .. }) {
            return self.paste_in_pick(text);
        }
        if let Overlay::NewBook { sel, .. } = &mut self.overlay {
            *sel = 0;
        }
        let text = text.replace("\r\n", "\n").replace('\r', "\n");
        for c in text.trim_end_matches('\n').chars() {
            let c = if matches!(c, '\n' | '\t') { ' ' } else { c };
            if !c.is_control() {
                self.on_overlay_key(Key::Char(c));
            }
        }
    }

    /// Whether the box that's up has somewhere for typed words to go. A
    /// paste only ever goes into one of those: pasted over a list, every
    /// letter would run as a key ("Tuesday" on the corkboard sends a scene
    /// to the Trash and answers yes).
    pub fn overlay_takes_text(&self) -> bool {
        match &self.overlay {
            Overlay::RenameBook { .. }
            | Overlay::Welcome { .. }
            | Overlay::NewBook { .. }
            | Overlay::Pick { .. }
            | Overlay::Custom { .. }
            | Overlay::Create { .. }
            | Overlay::Rename { .. }
            | Overlay::Marks { .. }
            | Overlay::Sprint { .. }
            | Overlay::Palette { .. }
            | Overlay::Find { .. }
            | Overlay::Ebook { .. }
            | Overlay::Author { .. } => true,
            Overlay::FindBook { confirm, .. } => !confirm,
            Overlay::Details { sel, fields, .. } => details::typed_in(&fields[*sel]),
            Overlay::Goals { sel, .. } => *sel != progress::START_FROM,
            Overlay::Look { sel, .. } => *sel == pages::KEYWORD,
            Overlay::Paperback { sel, .. } => pages::typed_on_paper(*sel),
            Overlay::Help { reading, .. } => !reading,
            Overlay::Cork { typing, .. } => typing.is_some(),
            Overlay::Player { typing, .. } => *typing,
            _ => false,
        }
    }

    /// A key while an overlay is up goes to that overlay alone.
    pub fn on_overlay_key(&mut self, key: Key) {
        let closing_help = matches!(self.overlay, Overlay::Help { .. });
        let was = std::mem::discriminant(&self.overlay);
        self.route_overlay_key(key);
        // A different box starts with its caret at the end of its words.
        if !closing_help && std::mem::discriminant(&self.overlay) != was {
            self.caret = None;
        }
        // With its box gone, the look round for a file comes to an end.
        if !matches!(self.overlay, Overlay::Pick { .. } | Overlay::Help { .. }) {
            self.picking = None;
        }
        // Something the corkboard asked for is done or answered: back to it.
        // (Help opened over one of those questions is still that question.)
        if self.cork_back.is_some()
            && !matches!(
                self.overlay,
                Overlay::Create { .. }
                    | Overlay::Rename { .. }
                    | Overlay::Confirm { .. }
                    | Overlay::Details { .. }
                    | Overlay::Help { .. }
            )
        {
            self.back_to_cork();
        }
    }

    fn route_overlay_key(&mut self, key: Key) {
        match self.overlay {
            Overlay::None => {}
            Overlay::Welcome { .. } => self.on_welcome_key(key),
            Overlay::Marks { .. } => self.on_marks_key(key),
            Overlay::Sprint { .. } => self.on_sprint_key(key),
            Overlay::Palette { .. } => self.on_palette_key(key),
            Overlay::Find { .. } => self.on_find_key(key),
            Overlay::FindBook { .. } => self.on_find_book_key(key),
            Overlay::Cork { .. } => self.on_cork_key(key),
            Overlay::SessionsOff => self.on_sessions_off_key(key),
            Overlay::Sessions { .. } => self.on_sessions_key(key),
            Overlay::SessionDiff { .. } => self.on_session_diff_key(key),
            Overlay::Export { .. } => self.on_export_key(key),
            Overlay::Look { .. } => self.on_look_key(key),
            Overlay::Paperback { .. } => self.on_paperback_key(key),
            Overlay::Ebook { .. } => self.on_ebook_key(key),
            Overlay::Author { .. } => self.on_author_key(key),
            Overlay::Spelling { .. } => self.on_spelling_key(key),
            Overlay::Names { .. } => self.on_names_key(key),
            Overlay::Recover { .. } => self.on_recover_key(key),
            Overlay::History { .. } => self.on_history_key(key),
            Overlay::Menu { .. } | Overlay::Sub { .. } => self.on_menu_key(key),
            Overlay::RenameBook { .. } => self.on_book_title_key(key),
            Overlay::NewBook { .. } => self.on_new_book_key(key),
            Overlay::Pick { .. } => self.on_pick_key(key),
            Overlay::Reading => self.on_reading_key(key),
            Overlay::Goals { .. } => self.on_goals_key(key),
            Overlay::Details { .. } => self.on_details_key(key),
            Overlay::Voices { .. } => self.on_voices_key(key),
            Overlay::Taught { .. } => self.on_taught_key(key),
            Overlay::Kept { .. } => self.on_kept_key(key),
            Overlay::Progress => match key {
                Key::Char('g') => self.open_goals(),
                Key::Esc | Key::Enter | Key::Char('q' | ' ') => self.overlay = Overlay::None,
                _ => {}
            },
            Overlay::Sources { .. } => self.on_sources_key(key),
            Overlay::Themes { .. } => self.on_themes_key(key),
            Overlay::Custom { .. } => self.on_custom_key(key),
            Overlay::Player { .. } => self.on_player_key(key),
            Overlay::Create { .. } => self.on_create_key(key),
            Overlay::Rename { .. } => self.on_rename_key(key),
            Overlay::Confirm { .. } => self.on_confirm_key(key),
            Overlay::Conflicts { .. } => self.on_conflicts_key(key),
            Overlay::Settle { .. } => self.on_settle_key(key),
            Overlay::Help { .. } => self.on_help_key(key),
            Overlay::StatusMessage { ref mut scroll, .. } => {
                let HelpFit { max, page, .. } = self.help_fit.get();
                let visible = page.max(1);
                *scroll = (*scroll).min(max);
                match key {
                    Key::Down => *scroll = (*scroll + 1).min(max),
                    Key::Up => *scroll = scroll.saturating_sub(1),
                    Key::PageDown => *scroll = (*scroll + visible).min(max),
                    Key::PageUp => *scroll = scroll.saturating_sub(visible),
                    Key::Esc | Key::Enter | Key::F(10) => self.overlay = Overlay::None,
                    _ => {}
                }
            }
            Overlay::About => self.on_about_key(key),
            Overlay::Donate => self.on_donate_key(key),
        }
    }
}

/// How a list answers the keys that move through it.
#[derive(Debug, Clone, Copy)]
struct Nav {
    /// j and k move too — not in a list you type a filter into.
    letters: bool,
    /// Past either end, go round to the other.
    wrap: bool,
    /// PgUp/PgDn move by ten and Home/End go to the ends — unless the
    /// overlay pages through something else with them.
    pages: bool,
}

/// An ordinary list.
const LIST: Nav = Nav {
    letters: true,
    wrap: false,
    pages: true,
};
/// A short menu that goes round.
const RING: Nav = Nav {
    letters: true,
    wrap: true,
    pages: false,
};
/// A list under a box you type into: letters are for typing.
const TYPED: Nav = Nav {
    letters: false,
    wrap: false,
    pages: true,
};
/// A list beside something PgUp/PgDn scroll.
const LINES: Nav = Nav {
    letters: true,
    wrap: false,
    pages: false,
};

/// Move `sel` through a list of `len` rows for ↑↓ — and j/k, PgUp/PgDn and
/// Home/End as `nav` allows. True if `key` was one of them, so the overlay
/// can stop there.
fn list_nav(key: Key, sel: &mut usize, len: usize, nav: Nav) -> bool {
    let step: isize = match key {
        Key::Down => 1,
        Key::Up => -1,
        Key::Char('j') if nav.letters => 1,
        Key::Char('k') if nav.letters => -1,
        Key::PageDown if nav.pages => 10,
        Key::PageUp if nav.pages => -10,
        Key::Home if nav.pages => {
            *sel = 0;
            return true;
        }
        Key::End if nav.pages => {
            *sel = len.saturating_sub(1);
            return true;
        }
        _ => return false,
    };
    if len == 0 {
        *sel = 0;
    } else if nav.wrap {
        *sel = (*sel as isize + step).rem_euclid(len as isize) as usize;
    } else {
        *sel = (*sel as isize + step).clamp(0, len as isize - 1) as usize;
    }
    true
}

/// Draw whichever overlay is up, over the desk.
pub fn draw(f: &mut Frame, app: &App, area: Rect, t: &Theme) {
    match &app.overlay {
        // The page is what the window shows when there's no desk: ui::draw
        // paints it.
        Overlay::None | Overlay::Welcome { .. } => {}
        Overlay::Marks { .. } => marks::draw_marks(f, app, area, t),
        Overlay::Sprint { .. } => marks::draw_sprint(f, app, area, t),
        Overlay::Palette { .. } => command::draw_palette(f, app, area, t),
        Overlay::Find { .. } => find::draw_find(f, app, area, t),
        Overlay::FindBook { .. } => find::draw_find_book(f, app, area, t),
        Overlay::SessionsOff => session_list::draw_sessions_off(f, app, area, t),
        Overlay::Sessions { .. } => session_list::draw_sessions(f, app, area, t),
        Overlay::SessionDiff { .. } => session_list::draw_session_diff(f, app, area, t),
        Overlay::Export { .. } => readers::draw_export(f, app, area, t),
        Overlay::Look { .. } => pages::draw_look(f, app, area, t),
        Overlay::Paperback { .. } => pages::draw_paperback(f, app, area, t),
        Overlay::Ebook { .. } => pages::draw_ebook(f, app, area, t),
        Overlay::Author { .. } => pages::draw_author(f, app, area, t),
        Overlay::Spelling { .. } => spelling::draw_spelling(f, app, area, t),
        Overlay::Cork { .. } => cards::draw_cork(f, app, area, t),
        Overlay::Names { .. } => spelling::draw_names(f, app, area, t),
        Overlay::Recover { .. } => recover::draw_recover(f, app, area, t),
        Overlay::History { .. } => versions::draw_history(f, app, area, t),
        Overlay::Menu { .. } | Overlay::Sub { .. } => menu::draw_menu(f, app, area, t),
        Overlay::RenameBook { buf } => shelf::draw_book_title(f, app, area, t, buf),
        Overlay::NewBook { .. } => new_book::draw_new_book(f, app, area, t),
        Overlay::Pick { .. } => picking::draw_pick(f, app, area, t),
        Overlay::Progress => progress::draw_progress(f, app, area, t),
        Overlay::Reading => reading::draw_reading(f, app, area, t),
        Overlay::Goals { .. } => progress::draw_goals(f, app, area, t),
        Overlay::Details { .. } => details::draw_details(f, app, area, t),
        Overlay::Voices { .. } => reading::draw_voices(f, app, area, t),
        Overlay::Taught { .. } => spelling::draw_taught(f, app, area, t),
        Overlay::Kept { .. } => kept::draw_kept(f, app, area, t),
        Overlay::Player { .. } => player::draw_player(f, app, area, t),
        Overlay::Create { .. } => naming::draw_create(f, app, area, t),
        Overlay::Rename { .. } => naming::draw_rename(f, app, area, t),
        Overlay::Confirm { .. } => naming::draw_confirm(f, app, area, t),
        Overlay::Conflicts { .. } => conflicts::draw_conflicts(f, app, area, t),
        Overlay::Settle { .. } => conflicts::draw_settle(f, app, area, t),
        Overlay::Sources { .. } => looks::draw_sources(f, app, area, t),
        Overlay::Themes { .. } => looks::draw_themes(f, app, area, t),
        Overlay::Custom { .. } => looks::draw_custom(f, app, area, t),
        Overlay::Help { .. } => help::draw_help(f, app, area, t),
        Overlay::StatusMessage { text, scroll } => {
            let w = area.width.min(78);
            let lines = crate::ui::message_lines(text, w.saturating_sub(kit::EDGES) as usize);
            let len = lines.len();
            let fits = len + 4 <= area.height as usize;
            let body = kit::Sheet {
                title: "MESSAGE",
                says: "",
                foot: if fits {
                    "Esc close"
                } else {
                    "↑↓ scroll  PgDn a page  Esc close"
                },
                width: w,
                rows: len as u16,
            }
            .open(f, app, area, t);
            let page = body.height as usize;
            let max = len.saturating_sub(page);
            app.help_fit.set(HelpFit {
                max,
                page,
                wide: false,
            });
            let start = (*scroll).min(max);
            f.render_widget(
                Paragraph::new(lines.into_iter().skip(start).collect::<Vec<_>>())
                    .style(Style::default().fg(t.text)),
                body,
            );
            kit::thumb(f, body, start, len, t);
        }
        Overlay::About => about::draw_about(f, app, area, t),
        Overlay::Donate => about::draw_donate(f, app, area, t),
    }
}

/// "Today 9:14 pm", "Yesterday 6:02 pm", "Tue 16 Sep 9:14 pm".
fn when_label(dt: chrono::DateTime<chrono::Local>) -> String {
    let today = chrono::Local::now().date_naive();
    let clock = dt.format("%-I:%M %P").to_string();
    let day = dt.date_naive();
    if day == today {
        format!("Today {clock}")
    } else if Some(day) == today.pred_opt() {
        format!("Yesterday {clock}")
    } else {
        format!("{} {clock}", dt.format("%a %-d %b"))
    }
}

/// Lay a word diff out as wrapped lines. Returns the lines and the index of
/// the first line with a change, so the view can open where it matters.
fn diff_lines(
    pieces: &[grimoire_core::history::Piece],
    width: usize,
    t: &Theme,
) -> (Vec<Line<'static>>, usize) {
    use grimoire_core::history::Piece;

    struct Wrap {
        width: usize,
        lines: Vec<Line<'static>>,
        cur: Vec<Span<'static>>,
        used: usize,
        changed: bool,
        first_change: Option<usize>,
    }
    impl Wrap {
        fn end_line(&mut self) {
            if self.changed && self.first_change.is_none() {
                self.first_change = Some(self.lines.len());
            }
            self.lines.push(Line::from(std::mem::take(&mut self.cur)));
            self.used = 0;
            self.changed = false;
        }
        fn push(&mut self, token: &str, style: Style, changed: bool) {
            let w = crate::text::width(token);
            let space = token.chars().all(char::is_whitespace);
            if self.used + w > self.width && self.used > 0 {
                self.end_line();
                if space {
                    return;
                }
            }
            self.cur.push(Span::styled(token.to_string(), style));
            self.used += w;
            self.changed |= changed;
        }
    }

    let mut wrap = Wrap {
        width: width.max(10),
        lines: Vec::new(),
        cur: Vec::new(),
        used: 0,
        changed: false,
        first_change: None,
    };
    let plain = Style::default().fg(t.text);
    let gone = Style::default()
        .fg(t.warn)
        .add_modifier(Modifier::CROSSED_OUT);
    let new = Style::default()
        .fg(t.accent)
        .add_modifier(Modifier::UNDERLINED);

    for p in pieces {
        let (text, style, changed) = match p {
            Piece::Same(s) => (s.as_str(), plain, false),
            Piece::Removed(s) => (s.as_str(), gone, true),
            Piece::Added(s) => (s.as_str(), new, true),
        };
        let mut token = String::new();
        for ch in text.chars() {
            if ch == '\n' {
                if !token.is_empty() {
                    wrap.push(&token, style, changed);
                    token.clear();
                }
                wrap.changed |= changed;
                wrap.end_line();
                continue;
            }
            let boundary = token
                .chars()
                .last()
                .is_some_and(|c| c.is_whitespace() != ch.is_whitespace());
            if boundary {
                wrap.push(&token, style, changed);
                token.clear();
            }
            token.push(ch);
        }
        if !token.is_empty() {
            wrap.push(&token, style, changed);
        }
    }
    if !wrap.cur.is_empty() {
        wrap.end_line();
    }
    let first = wrap.first_change.unwrap_or(0);
    (wrap.lines, first)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn moved(key: Key, from: usize, len: usize, nav: Nav) -> Option<usize> {
        let mut sel = from;
        list_nav(key, &mut sel, len, nav).then_some(sel)
    }

    #[test]
    fn a_list_stops_at_its_ends_and_a_ring_goes_round() {
        assert_eq!(moved(Key::Down, 4, 5, LIST), Some(4));
        assert_eq!(moved(Key::Up, 0, 5, LIST), Some(0));
        assert_eq!(moved(Key::Down, 4, 5, RING), Some(0));
        assert_eq!(moved(Key::Up, 0, 5, RING), Some(4));
    }

    #[test]
    fn letters_move_only_where_nothing_is_typed() {
        assert_eq!(moved(Key::Char('j'), 1, 5, LIST), Some(2));
        assert_eq!(moved(Key::Char('k'), 1, 5, LIST), Some(0));
        assert_eq!(moved(Key::Char('j'), 1, 5, TYPED), None);
        assert_eq!(moved(Key::Down, 1, 5, TYPED), Some(2));
    }

    #[test]
    fn pages_and_ends_unless_the_overlay_pages_something_else() {
        assert_eq!(moved(Key::PageDown, 3, 40, LIST), Some(13));
        assert_eq!(moved(Key::PageDown, 35, 40, LIST), Some(39));
        assert_eq!(moved(Key::PageUp, 3, 40, LIST), Some(0));
        assert_eq!(moved(Key::End, 3, 40, LIST), Some(39));
        assert_eq!(moved(Key::Home, 30, 40, LIST), Some(0));
        assert_eq!(moved(Key::PageDown, 3, 40, LINES), None);
        assert_eq!(moved(Key::End, 3, 40, LINES), None);
    }

    #[test]
    fn an_empty_list_or_a_selection_past_the_end_lands_in_range() {
        assert_eq!(moved(Key::Down, 0, 0, LIST), Some(0));
        assert_eq!(moved(Key::Down, 0, 0, RING), Some(0));
        assert_eq!(moved(Key::Up, 9, 3, TYPED), Some(2));
    }
}
