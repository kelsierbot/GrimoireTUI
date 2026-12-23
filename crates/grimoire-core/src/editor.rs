//! A small word-wrapping text buffer.
//!
//! Prose is stored as logical lines (a paragraph is one long line). The editor
//! lays those out into *visual* rows for a given width, and cursor movement is
//! visual — pressing Down inside a wrapped paragraph moves one screen row, not
//! one paragraph, which is the only behaviour that feels right for prose.

use crate::letters;
use std::time::{Duration, Instant};

/// Typing pauses longer than this start a new undo step.
const PAUSE: Duration = Duration::from_millis(1200);
/// How many steps back a scene keeps. A step holds only the paragraphs it
/// changed, so a long chapter goes back as far as a short one.
const DEPTH: usize = 2_000;
/// And how much they may weigh, for steps that change a whole long scene.
const HISTORY_BYTES: usize = 8 * 1024 * 1024;

/// What an edit was, for deciding where one undo step ends and the next begins.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Edit {
    /// A letter, digit or punctuation mark.
    Letter,
    /// A space typed after a word: it belongs to that word's step.
    Space,
    Delete,
    /// Selected words taken out. What goes in their place belongs with it.
    Cut,
    /// A new paragraph or a paste.
    Put,
    /// A replace, a spelling fix, a restore: always its own step.
    Whole,
}

impl Edit {
    /// Whether this edit, made where `last` left the cursor and right after
    /// it, is part of the same step. A word and the space after it are one; a
    /// change from typing to deleting, a new paragraph or a paste start
    /// another.
    fn goes_on_from(self, last: Edit) -> bool {
        use Edit::*;
        matches!(
            (last, self),
            (Cut, Letter | Space | Put)
                | (Letter, Letter | Space)
                | (Space, Space)
                | (Delete, Delete)
        )
    }
}

/// One step of undo: some paragraphs, and what stood in their place before.
#[derive(Debug, Clone)]
struct Step {
    /// The first paragraph that changed.
    at: usize,
    /// What stood there.
    was: Vec<String>,
    /// How many paragraphs stand there now.
    now: usize,
    /// The cursor, before the change.
    cursor: (usize, usize),
}

/// What some paragraphs weigh in memory.
fn weight(lines: &[String]) -> usize {
    lines
        .iter()
        .map(|s| std::mem::size_of::<String>() + s.len())
        .sum()
}

/// How many paragraphs are the same at the start of both texts, and how many
/// at the end.
fn same_ends(a: &[String], b: &[String]) -> (usize, usize) {
    let head = a.iter().zip(b).take_while(|(x, y)| x == y).count();
    let tail = a[head..]
        .iter()
        .rev()
        .zip(b[head..].iter().rev())
        .take_while(|(x, y)| x == y)
        .count();
    (head, tail)
}

/// The place in `now` just after the words that aren't in `was`.
fn after_change(was: &str, now: &str) -> usize {
    let ends = was.chars().rev().zip(now.chars().rev());
    now.chars().count() - ends.take_while(|(a, b)| a == b).count()
}

/// A scene's undo and redo, kept when you switch to another scene so coming
/// back still undoes.
#[derive(Debug, Clone, Default)]
pub struct History {
    undo: Vec<Step>,
    redo: Vec<Step>,
    /// The last edit, when it was, and where it left the cursor.
    last: Option<(Edit, Instant, (usize, usize))>,
    /// When it was put away, and the text its steps belong to.
    parked: Option<(Instant, Vec<String>)>,
}

impl History {
    pub fn bytes(&self) -> usize {
        let steps = self.undo.iter().chain(&self.redo).map(|s| weight(&s.was));
        steps.sum::<usize>() + self.parked.as_ref().map_or(0, |(_, l)| weight(l))
    }

    pub fn parked_at(&self) -> Option<Instant> {
        self.parked.as_ref().map(|(when, _)| *when)
    }

    /// Start a step, letting go of the oldest ones when there are too many.
    /// The newest always stays, however much it holds.
    fn push(&mut self, step: Step) {
        let newest = self.undo.len();
        self.undo.push(step);
        let mut bytes = self.bytes();
        let mut old = 0;
        while old < newest && (bytes > HISTORY_BYTES || newest - old >= DEPTH) {
            bytes -= weight(&self.undo[old].was);
            old += 1;
        }
        self.undo.drain(..old);
    }
}

/// One visual row: a char range within a logical line.
#[derive(Debug, Clone, Copy)]
pub struct VisRow {
    pub line: usize,
    pub start: usize,
    pub end: usize,
}

pub struct Editor {
    pub lines: Vec<String>,
    /// Logical line index.
    pub cy: usize,
    /// Char index within the logical line.
    pub cx: usize,
    /// Visual row scroll offset.
    pub scroll: usize,
    /// Remembered column for vertical movement.
    goal: Option<usize>,
    /// The cursor is at the end of a row that wraps without a space (Chinese,
    /// one very long word), not at the start of the next. In the text the two
    /// are the same place.
    at_end: bool,
    /// Where a drag started, as (line, char). Selection runs from here to the
    /// cursor, in whichever order they happen to be.
    anchor: Option<(usize, usize)>,
    hist: History,
}

fn paragraphs(text: &str) -> Vec<String> {
    text.split('\n').map(str::to_string).collect()
}

impl Editor {
    pub fn from_text(s: &str) -> Self {
        Self {
            lines: paragraphs(s),
            cy: 0,
            cx: 0,
            scroll: 0,
            goal: None,
            at_end: false,
            anchor: None,
            hist: History::default(),
        }
    }

    pub fn text(&self) -> String {
        self.lines.join("\n")
    }

    // ---- undo ------------------------------------------------------------

    /// Put this scene's undo away, with the text it belongs to.
    pub fn take_history(&mut self) -> History {
        let mut h = std::mem::take(&mut self.hist);
        if !(h.undo.is_empty() && h.redo.is_empty()) {
            h.parked = Some((Instant::now(), self.lines.clone()));
        }
        h
    }

    /// Take up an undo that was put away. If the scene was changed meanwhile
    /// (by another program, or a replace across the book), that change is a
    /// step of its own: undoing it takes back that and nothing else.
    pub fn set_history(&mut self, h: History) {
        self.hist = h;
        self.hist.last = None;
        let Some((_, then)) = self.hist.parked.take() else {
            return;
        };
        if then != self.lines {
            let (head, tail) = same_ends(&then, &self.lines);
            let was = then[head..then.len() - tail].to_vec();
            self.hist.redo.clear();
            self.hist.push(Step {
                at: head,
                was,
                now: self.lines.len() - tail - head,
                cursor: (self.cy, self.cx),
            });
        }
    }

    /// The one way the text changes: the `many` paragraphs from `at` become
    /// `with`, and the cursor goes to `to`. What they were is kept for undo,
    /// in the last step when this edit goes on from it, else in a new one.
    fn change(
        &mut self,
        kind: Edit,
        at: usize,
        many: usize,
        with: Vec<String>,
        to: (usize, usize),
    ) {
        let now = Instant::now();
        let here = (self.cy, self.cx);
        let goes_on = self.hist.last.is_some_and(|(last, when, left)| {
            left == here && now.duration_since(when) <= PAUSE && kind.goes_on_from(last)
        });
        self.hist.redo.clear();
        let stand = with.len();
        let mut out: Vec<String> = self.lines.splice(at..at + many, with).collect();
        match self.hist.undo.last_mut() {
            Some(step) if goes_on && at <= step.at + step.now && step.at <= at + many => {
                // The paragraphs the step already covers were kept when it
                // first changed them. Any on either side are new to it.
                let (from, end) = (step.at, step.at + step.now);
                if at + many > end {
                    step.was.extend(out.split_off(end - at));
                }
                if at < from {
                    out.truncate(from - at);
                    step.was.splice(0..0, out);
                }
                step.at = from.min(at);
                step.now = end.max(at + many) - step.at - many + stand;
            }
            _ => self.hist.push(Step {
                at,
                was: out,
                now: stand,
                cursor: here,
            }),
        }
        (self.cy, self.cx) = to;
        self.settle();
        self.anchor = None;
        self.hist.last = Some((kind, now, to));
    }

    /// Put back what stood where `step` changed the text. Gives the step that
    /// changes it again, or None if the step has no place in this text.
    fn put_back(&mut self, step: Step) -> Option<Step> {
        let end = step.at + step.now;
        if end > self.lines.len() {
            return None;
        }
        let (at, now) = (step.at, step.was.len());
        let was: Vec<String> = self.lines.splice(at..end, step.was).collect();
        let cursor = (self.cy, self.cx);
        (self.cy, self.cx) = step.cursor;
        if !(at..at + now).contains(&self.cy) {
            // The cursor was elsewhere, so go to the words that changed.
            let (_, tail) = same_ends(&was, &self.lines[at..at + now]);
            let y = (at + now).saturating_sub(tail + 1).max(at);
            self.cy = y.min(self.lines.len() - 1);
            let old = was.len().checked_sub(tail + 1).map_or("", |i| &was[i]);
            self.cx = after_change(old, &self.lines[self.cy]);
        }
        self.cy = self.cy.min(self.lines.len() - 1);
        self.cx = self.cx.min(self.line_len(self.cy));
        self.settle();
        self.anchor = None;
        self.hist.last = None;
        Some(Step {
            at,
            was,
            now,
            cursor,
        })
    }

    /// Step back. False when there's nothing left to undo.
    pub fn undo(&mut self) -> bool {
        while let Some(step) = self.hist.undo.pop() {
            let Some(again) = self.put_back(step) else {
                break;
            };
            // Words cut and pasted straight back changed nothing: go on to
            // the step before.
            if again.was != self.lines[again.at..again.at + again.now] {
                self.hist.redo.push(again);
                return true;
            }
        }
        self.hist.undo.clear();
        false
    }

    pub fn redo(&mut self) -> bool {
        let Some(step) = self.hist.redo.pop() else {
            return false;
        };
        let Some(back) = self.put_back(step) else {
            self.hist.redo.clear();
            return false;
        };
        self.hist.undo.push(back);
        true
    }

    /// Replace the whole text as one undoable step — restoring a version,
    /// replacing across the scene. The cursor stays with its paragraph.
    pub fn set_text(&mut self, text: &str) {
        let mut new = paragraphs(text);
        self.settle();
        self.anchor = None;
        if new == self.lines {
            return;
        }
        let (head, tail) = same_ends(&self.lines, &new);
        let (old_len, new_len) = (self.lines.len(), new.len());
        let mut cy = self.cy.min(old_len - 1);
        if cy >= old_len - tail {
            cy = cy + new_len - old_len;
        }
        cy = cy.min(new_len - 1);
        let cx = self.cx.min(new[cy].chars().count());
        new.truncate(new_len - tail);
        let with = new.split_off(head);
        self.change(Edit::Whole, head, old_len - head - tail, with, (cy, cx));
    }

    /// Put the cursor at (line, char), clamped, with nothing selected.
    pub fn place(&mut self, line: usize, ch: usize) {
        self.cy = line.min(self.lines.len().saturating_sub(1));
        self.cx = ch.min(self.line_len(self.cy));
        self.settle();
        self.anchor = None;
    }

    /// The cursor has gone somewhere new: forget what Up and Down were
    /// aiming for.
    fn settle(&mut self) {
        self.goal = None;
        self.at_end = false;
    }

    /// Select from (line, char) to (line, char), cursor at the end.
    pub fn select(&mut self, from: (usize, usize), to: (usize, usize)) {
        self.place(to.0, to.1);
        let line = from.0.min(self.lines.len().saturating_sub(1));
        self.anchor = Some((line, from.1.min(self.line_len(line))));
    }

    /// Delete whatever is selected, as the start of an undo step that what
    /// goes in its place joins — so typing or pasting over a selection undoes
    /// in one go. False if nothing was selected.
    pub fn delete_selection(&mut self) -> bool {
        let Some(((l0, c0), (l1, c1))) = self.selection() else {
            return false;
        };
        let mut left = self.lines[l0][..self.byte(l0, c0)].to_string();
        left.push_str(&self.lines[l1][self.byte(l1, c1)..]);
        self.change(Edit::Cut, l0, l1 - l0 + 1, vec![left], (l0, c0));
        true
    }

    /// Replace chars `start..end` of paragraph `line` with `with` — a
    /// spelling fix — as one undo step. The cursor lands after the new word.
    pub fn replace_in_line(&mut self, line: usize, start: usize, end: usize, with: &str) {
        if line >= self.lines.len() {
            return;
        }
        let len = self.line_len(line);
        let (start, end) = (start.min(len), end.min(len));
        if start > end {
            return;
        }
        let new = self.with_chars(line, start, end, with);
        let to = (line, start + with.chars().count());
        self.change(Edit::Whole, line, 1, vec![new], to);
    }

    /// Paragraph `y` with chars `start..end` of it swapped for `with`.
    fn with_chars(&self, y: usize, start: usize, end: usize, with: &str) -> String {
        let line = &self.lines[y];
        let (a, b) = (self.byte(y, start), self.byte(y, end));
        [&line[..a], with, &line[b..]].concat()
    }

    /// Select the whole scene.
    pub fn select_all(&mut self) {
        let last = self.lines.len().saturating_sub(1);
        let end = self.line_len(last);
        self.select((0, 0), (last, end));
    }

    /// The word the cursor is in or touching, as (line, start, end).
    fn word_at_cursor(&self) -> Option<(usize, usize, usize)> {
        let chars: Vec<char> = self.lines.get(self.cy)?.chars().collect();
        let mut start = self.cx.min(chars.len());
        while start > 0 && letters::in_word(&chars, start - 1) {
            start -= 1;
        }
        let mut end = self.cx.min(chars.len());
        while end < chars.len() && letters::in_word(&chars, end) {
            end += 1;
        }
        (end > start).then_some((self.cy, start, end))
    }

    /// Put `mark` on both sides of the selection (or the word at the cursor),
    /// or take it off if it's already there: `*` for italics, `**` for bold.
    /// One paragraph at a time. The words stay selected, so pressing it
    /// again undoes it. False if there was nothing to mark.
    pub fn toggle_wrap(&mut self, mark: &str) -> bool {
        let (line, a, b) = match self.selection() {
            Some(((l0, c0), (l1, c1))) if l0 == l1 && c0 < c1 => (l0, c0, c1),
            Some(_) => return false,
            None => match self.word_at_cursor() {
                Some(w) => w,
                None => return false,
            },
        };
        let chars: Vec<char> = self.lines[line].chars().collect();
        // "*very *" isn't italic to anything that reads Markdown, so a space
        // picked up with the words stays outside the marks.
        let (mut a, mut b) = (a, b);
        while a < b && chars[a].is_whitespace() {
            a += 1;
        }
        while b > a && chars[b - 1].is_whitespace() {
            b -= 1;
        }
        if a == b {
            return false;
        }
        let m: Vec<char> = mark.chars().collect();
        let n = m.len();
        // A single * mustn't be mistaken for half of a **: italics are on
        // when the stars either side number one, or three (bold italic).
        let lead = chars[..a].iter().rev().take_while(|c| **c == '*').count();
        let trail = chars[b..].iter().take_while(|c| **c == '*').count();
        let around = a >= n
            && b + n <= chars.len()
            && chars[a - n..a] == m[..]
            && chars[b..b + n] == m[..]
            && !(n == 1 && !matches!(lead.min(trail), 1 | 3));
        let inside = b - a >= 2 * n
            && chars[a..a + n] == m[..]
            && chars[b - n..b] == m[..]
            && !(n == 1
                && (chars.get(a + 1) == Some(&'*') || chars.get(b.wrapping_sub(2)) == Some(&'*')));
        let (start, end, with, sel) = if around {
            let inner: String = chars[a..b].iter().collect();
            (a - n, b + n, inner, (a - n, b - n))
        } else if inside {
            let inner: String = chars[a + n..b - n].iter().collect();
            (a, b, inner, (a, b - 2 * n))
        } else {
            let inner: String = chars[a..b].iter().collect();
            (a, b, format!("{mark}{inner}{mark}"), (a + n, b + n))
        };
        self.replace_in_line(line, start, end, &with);
        self.select((line, sel.0), (line, sel.1));
        true
    }

    /// Insert text that may span paragraphs, as one undo step. Pasted text
    /// comes in clean: a tab becomes a space, whatever another program ends a
    /// line with a new paragraph, and other control characters, which the
    /// screen can't show, are left out.
    pub fn insert_str(&mut self, text: &str) {
        let text: String = text
            .replace("\r\n", "\n")
            .chars()
            .filter_map(|c| match c {
                '\t' => Some(' '),
                // Word's line break inside a paragraph, a page break, and the
                // three that Unicode has of its own.
                '\n' | '\r' | '\u{b}' | '\u{c}' | '\u{85}' | '\u{2028}' | '\u{2029}' => Some('\n'),
                c if c.is_control() => None,
                c => Some(c),
            })
            .collect();
        if text.is_empty() {
            return;
        }
        let at = self.byte(self.cy, self.cx);
        let (head, tail) = self.lines[self.cy].split_at(at);
        let mut parts = paragraphs(&text);
        let last = parts.len() - 1;
        let mut col = parts[last].chars().count();
        if last == 0 {
            col += head.chars().count();
        }
        parts[0].insert_str(0, head);
        parts[last].push_str(tail);
        self.change(Edit::Put, self.cy, 1, parts, (self.cy + last, col));
    }

    fn line_chars(&self, y: usize) -> Vec<char> {
        self.lines[y].chars().collect()
    }

    fn line_len(&self, y: usize) -> usize {
        self.lines[y].chars().count()
    }

    /// The byte where char `x` of paragraph `y` begins, or its end.
    fn byte(&self, y: usize, x: usize) -> usize {
        let line = &self.lines[y];
        line.char_indices().nth(x).map_or(line.len(), |(i, _)| i)
    }

    // ---- layout -----------------------------------------------------------

    /// Wrap every logical line to `width`, producing the visual row list.
    pub fn layout(&self, width: usize) -> Vec<VisRow> {
        let width = width.max(1);
        let mut rows = Vec::with_capacity(self.lines.len());
        for (line, text) in self.lines.iter().enumerate() {
            let chars: Vec<char> = text.chars().collect();
            let columns = letters::widths(&chars);
            let mut start = 0;
            loop {
                let mut w = 0;
                let mut end = start;
                let mut good_break = None;
                while end < chars.len() && w + columns[end] <= width {
                    w += columns[end];
                    end += 1;
                    if end < chars.len() && letters::may_break(&chars, end) {
                        good_break = Some(end);
                    }
                }
                if end < chars.len() {
                    // A word longer than the row breaks where the row ends,
                    // and a row holds one letter at least.
                    end = good_break.unwrap_or(end.max(letters::after(&chars, start)));
                }
                rows.push(VisRow { line, start, end });
                start = end;
                if start >= chars.len() {
                    break;
                }
            }
        }
        rows
    }

    /// Whether the paragraph goes on in the row after row `i`.
    fn wraps_on(&self, rows: &[VisRow], i: usize) -> bool {
        rows.get(i + 1).is_some_and(|n| n.line == rows[i].line)
    }

    /// Which visual row the cursor sits on, and its display column.
    pub fn cursor_vis(&self, rows: &[VisRow]) -> (usize, usize) {
        let here = (self.cy, self.cx);
        let mut i = rows
            .partition_point(|r| (r.line, r.start) <= here)
            .saturating_sub(1);
        if self.at_end
            && i > 0
            && (rows[i].line, rows[i].start) == here
            && self.wraps_on(rows, i - 1)
        {
            i -= 1;
        }
        let r = rows[i];
        let columns = letters::widths(&self.line_chars(r.line));
        let upto = self.cx.min(columns.len()).max(r.start);
        (i, columns[r.start..upto].iter().sum())
    }

    /// Put the cursor on row `i`, at the letter nearest to column `col`. Past
    /// the end of a row that wraps, that is after its last word: the place
    /// after the space is the start of the next row.
    fn go_to(&mut self, rows: &[VisRow], i: usize, col: usize) {
        let r = rows[i];
        let chars = self.line_chars(r.line);
        let columns = letters::widths(&chars);
        let mut w = 0;
        let mut x = r.start;
        while x < r.end {
            let next = letters::after(&chars, x).min(r.end);
            w += columns[x..next].iter().sum::<usize>();
            if w > col {
                break;
            }
            x = next;
        }
        self.settle();
        if x == r.end && self.wraps_on(rows, i) {
            if chars[x - 1] == ' ' {
                x -= 1;
            } else {
                self.at_end = true;
            }
        }
        (self.cy, self.cx) = (r.line, x);
    }

    // ---- editing ----------------------------------------------------------

    pub fn insert(&mut self, ch: char) {
        match ch {
            '\n' | '\r' => return self.newline(),
            c if c.is_control() && c != '\t' => return,
            _ => {}
        }
        let kind = if ch.is_whitespace() {
            Edit::Space
        } else {
            Edit::Letter
        };
        let cx = self.cx.min(self.line_len(self.cy));
        let new = self.with_chars(self.cy, cx, cx, ch.encode_utf8(&mut [0; 4]));
        self.change(kind, self.cy, 1, vec![new], (self.cy, cx + 1));
    }

    pub fn newline(&mut self) {
        let at = self.byte(self.cy, self.cx);
        let (head, tail) = self.lines[self.cy].split_at(at);
        let both = vec![head.to_string(), tail.to_string()];
        self.change(Edit::Put, self.cy, 1, both, (self.cy + 1, 0));
    }

    pub fn backspace(&mut self) {
        if self.cx > 0 {
            let chars = self.line_chars(self.cy);
            let cx = self.cx.min(chars.len());
            let from = letters::rubbed_out(&chars, cx);
            let new = self.with_chars(self.cy, from, cx, "");
            self.change(Edit::Delete, self.cy, 1, vec![new], (self.cy, from));
        } else if self.cy > 0 {
            self.join(self.cy - 1);
        }
    }

    pub fn delete(&mut self) {
        let chars = self.line_chars(self.cy);
        if self.cx < chars.len() {
            let to = letters::after(&chars, self.cx);
            let new = self.with_chars(self.cy, self.cx, to, "");
            self.change(Edit::Delete, self.cy, 1, vec![new], (self.cy, self.cx));
        } else if self.cy + 1 < self.lines.len() {
            self.join(self.cy);
        }
    }

    /// Make paragraph `y` and the one after it one, with the cursor between.
    fn join(&mut self, y: usize) {
        let both = self.lines[y..=y + 1].concat();
        self.change(Edit::Delete, y, 2, vec![both], (y, self.line_len(y)));
    }

    // ---- movement ---------------------------------------------------------

    pub fn left(&mut self) {
        if self.cx > 0 {
            self.cx = letters::before(&self.line_chars(self.cy), self.cx);
        } else if self.cy > 0 {
            self.cy -= 1;
            self.cx = self.line_len(self.cy);
        }
        self.settle();
    }

    pub fn right(&mut self) {
        let chars = self.line_chars(self.cy);
        if self.cx < chars.len() {
            self.cx = letters::after(&chars, self.cx);
        } else if self.cy + 1 < self.lines.len() {
            self.cy += 1;
            self.cx = 0;
        }
        self.settle();
    }

    /// Back to the start of this word, or the one before.
    pub fn word_left(&mut self) {
        if self.cx == 0 {
            self.left();
            return;
        }
        let chars = self.line_chars(self.cy);
        let mut i = self.cx.min(chars.len());
        while i > 0 && !letters::in_word(&chars, i - 1) {
            i -= 1;
        }
        while i > 0 && letters::in_word(&chars, i - 1) {
            i -= 1;
        }
        self.cx = i;
        self.settle();
    }

    /// On to the end of this word, or the next.
    pub fn word_right(&mut self) {
        let chars = self.line_chars(self.cy);
        if self.cx >= chars.len() {
            self.right();
            return;
        }
        let mut i = self.cx;
        while i < chars.len() && !letters::in_word(&chars, i) {
            i += 1;
        }
        while i < chars.len() && letters::in_word(&chars, i) {
            i += 1;
        }
        self.cx = i;
        self.settle();
    }

    /// Delete back to the start of the word, as one undo step.
    pub fn delete_word_back(&mut self) {
        let end = (self.cy, self.cx);
        self.word_left();
        if (self.cy, self.cx) != end {
            let start = (self.cy, self.cx);
            self.select(start, end);
            self.delete_selection();
        }
    }

    /// Delete on to the end of the word, as one undo step.
    pub fn delete_word_forward(&mut self) {
        let start = (self.cy, self.cx);
        self.word_right();
        if (self.cy, self.cx) != start {
            let end = (self.cy, self.cx);
            self.select(end, start);
            self.delete_selection();
        }
    }

    /// The very top of the scene, or the very end. A selection being made
    /// with Shift stays.
    pub fn scene_start(&mut self) {
        (self.cy, self.cx) = (0, 0);
        self.settle();
    }

    pub fn scene_end(&mut self) {
        let last = self.lines.len().saturating_sub(1);
        (self.cy, self.cx) = (last, self.line_len(last));
        self.settle();
    }

    /// The start of this paragraph, or the one before.
    pub fn paragraph_up(&mut self) {
        if self.cx == 0 && self.cy > 0 {
            self.cy -= 1;
        }
        self.cx = 0;
        self.settle();
    }

    /// The start of the next paragraph.
    pub fn paragraph_down(&mut self) {
        if self.cy + 1 < self.lines.len() {
            self.cy += 1;
            self.cx = 0;
        } else {
            self.cx = self.line_len(self.cy);
        }
        self.settle();
    }

    /// Start a selection here if there isn't one, so a move grows it.
    pub fn extend_from_here(&mut self) {
        if self.anchor.is_none() {
            self.anchor = Some((self.cy, self.cx));
        }
    }

    /// Select the word at the cursor (a double click); true if there was one.
    pub fn select_word(&mut self) -> bool {
        match self.word_at_cursor() {
            Some((line, a, b)) => {
                self.select((line, a), (line, b));
                true
            }
            None => false,
        }
    }

    /// Select the paragraph the cursor is in (a triple click).
    pub fn select_paragraph(&mut self) {
        let len = self.line_len(self.cy);
        self.select((self.cy, 0), (self.cy, len));
    }

    pub fn home(&mut self, rows: &[VisRow]) {
        let (r, _) = self.cursor_vis(rows);
        self.cx = rows[r].start;
        self.settle();
    }

    /// The end of the row: after its last word, on a row that wraps.
    pub fn end(&mut self, rows: &[VisRow]) {
        let (r, _) = self.cursor_vis(rows);
        self.go_to(rows, r, usize::MAX);
        let start = rows[r].start;
        let chars = self.line_chars(self.cy);
        if self.wraps_on(rows, r) && chars[start..self.cx].iter().any(|c| *c != ' ') {
            while chars[self.cx - 1] == ' ' {
                self.cx -= 1;
            }
        }
    }

    pub fn up(&mut self, rows: &[VisRow]) {
        self.vmove(rows, -1);
    }

    pub fn down(&mut self, rows: &[VisRow]) {
        self.vmove(rows, 1);
    }

    fn vmove(&mut self, rows: &[VisRow], delta: isize) {
        let (r, col) = self.cursor_vis(rows);
        let goal = self.goal.unwrap_or(col);
        let target = r as isize + delta;
        if target < 0 || target as usize >= rows.len() {
            return;
        }
        self.go_to(rows, target as usize, goal);
        self.goal = Some(goal);
    }

    // ---- selection ---------------------------------------------------

    pub fn begin_select(&mut self) {
        self.anchor = Some((self.cy, self.cx));
    }

    pub fn clear_selection(&mut self) {
        self.anchor = None;
    }

    pub fn has_selection(&self) -> bool {
        self.selection().is_some()
    }

    /// Ordered ((line, char), (line, char)), or None if nothing is selected.
    pub fn selection(&self) -> Option<((usize, usize), (usize, usize))> {
        let a = self.anchor?;
        let b = (self.cy, self.cx);
        if a == b {
            return None;
        }
        Some(if a <= b { (a, b) } else { (b, a) })
    }

    /// The selected slice of a single visual row, for painting a background.
    pub fn row_selection(&self, r: VisRow) -> Option<(usize, usize)> {
        let ((l0, c0), (l1, c1)) = self.selection()?;
        if r.line < l0 || r.line > l1 {
            return None;
        }
        let from = if r.line == l0 {
            c0.max(r.start)
        } else {
            r.start
        };
        let to = if r.line == l1 { c1.min(r.end) } else { r.end };
        (from < to).then_some((from, to))
    }

    pub fn selected_text(&self) -> Option<String> {
        let ((l0, c0), (l1, c1)) = self.selection()?;
        let take = |line: usize, from: usize, to: usize| -> String {
            self.lines[line]
                .chars()
                .skip(from)
                .take(to.saturating_sub(from))
                .collect()
        };
        if l0 == l1 {
            return Some(take(l0, c0, c1));
        }
        let mut out = take(l0, c0, self.line_len(l0));
        for line in &self.lines[l0 + 1..l1] {
            out.push('\n');
            out.push_str(line);
        }
        out.push('\n');
        out.push_str(&take(l1, 0, c1));
        Some(out)
    }

    /// Put the cursor where the pointer landed.
    pub fn click(&mut self, rows: &[VisRow], vis_row: usize, col: usize) {
        self.move_to(rows, vis_row, col);
        self.begin_select();
    }

    /// Same as click but leaves the anchor alone, extending the selection.
    pub fn drag(&mut self, rows: &[VisRow], vis_row: usize, col: usize) {
        if self.anchor.is_none() {
            self.begin_select();
        }
        self.move_to(rows, vis_row, col);
    }

    fn move_to(&mut self, rows: &[VisRow], vis_row: usize, col: usize) {
        if rows.is_empty() {
            return;
        }
        self.go_to(rows, vis_row.min(rows.len() - 1), col);
    }

    /// Keep the cursor row inside the viewport.
    pub fn clamp_scroll(&mut self, rows: &[VisRow], height: usize) {
        let (r, _) = self.cursor_vis(rows);
        let height = height.max(1);
        if r < self.scroll {
            self.scroll = r;
        } else if r >= self.scroll + height {
            self.scroll = r + 1 - height;
        }
        let max = rows.len().saturating_sub(1);
        if self.scroll > max {
            self.scroll = max;
        }
    }

    /// Scroll so at least `below` rows show under the cursor, so a writer
    /// isn't drafting on the pane's last row. Only ever scrolls down; the
    /// room shrinks on a pane too short to spare it.
    pub fn keep_room_below(&mut self, rows: &[VisRow], height: usize, below: usize) {
        self.clamp_scroll(rows, height);
        let height = height.max(1);
        let below = below.min(height.saturating_sub(1) / 2);
        let (r, _) = self.cursor_vis(rows);
        if r + below >= self.scroll + height {
            self.scroll = r + below + 1 - height;
        }
    }

    /// Typewriter scrolling: put the cursor's row in the middle of the pane
    /// (or as near as the top of the scene allows).
    pub fn centre_on_cursor(&mut self, rows: &[VisRow], height: usize) {
        let (r, _) = self.cursor_vis(rows);
        self.scroll = r.saturating_sub(height.max(1) / 2);
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn words_are_stepped_over_and_deleted_whole() {
        let mut e = Editor::from_text("She didn't look back.");
        e.place(0, 21);
        e.word_left();
        assert_eq!(e.cx, 16, "the start of back");
        e.word_left();
        assert_eq!(e.cx, 11, "look");
        e.word_left();
        assert_eq!(e.cx, 4, "didn't is one word");
        e.word_right();
        assert_eq!(e.cx, 10);
        e.place(0, 16);
        e.delete_word_back();
        assert_eq!(e.lines[0], "She didn't back.");
        assert!(e.undo());
        assert_eq!(e.lines[0], "She didn't look back.");
        e.place(0, 4);
        e.delete_word_forward();
        assert_eq!(e.lines[0], "She  look back.");
        e.scene_end();
        assert_eq!((e.cy, e.cx), (0, 15));
        e.place(0, 6);
        assert!(e.select_word());
        assert_eq!(e.selected_text().as_deref(), Some("look"));
    }

    #[test]
    fn italics_and_bold_go_on_and_come_off() {
        let mut e = Editor::from_text("It was very late.");
        e.select((0, 7), (0, 11));
        assert!(e.toggle_wrap("*"));
        assert_eq!(e.lines[0], "It was *very* late.");
        assert_eq!(e.selected_text().as_deref(), Some("very"));
        assert!(e.toggle_wrap("*"), "again takes it off");
        assert_eq!(e.lines[0], "It was very late.");
        // No selection: the word at the cursor.
        e.clear_selection();
        e.place(0, 13);
        assert!(e.toggle_wrap("**"));
        assert_eq!(e.lines[0], "It was very **late**.");
        // Italic inside bold isn't mistaken for taking the bold off.
        e.select((0, 14), (0, 18));
        assert!(e.toggle_wrap("*"));
        assert_eq!(e.lines[0], "It was very ***late***.");
        assert!(e.toggle_wrap("*"), "and off again, leaving the bold");
        assert_eq!(e.lines[0], "It was very **late**.");
        let mut e = Editor::from_text("so ***bright*** now");
        e.place(0, 8);
        assert!(e.toggle_wrap("*"));
        assert_eq!(e.lines[0], "so **bright** now");
        // Selected with its marks, too.
        let mut e = Editor::from_text("a *word* here");
        e.select((0, 2), (0, 8));
        assert!(e.toggle_wrap("*"));
        assert_eq!(e.lines[0], "a word here");
        assert!(e.undo());
        assert_eq!(e.lines[0], "a *word* here", "one undo step");
    }

    #[test]
    fn select_all_takes_every_paragraph() {
        let mut e = Editor::from_text("One.\n\nTwo.");
        e.select_all();
        assert_eq!(e.selected_text().as_deref(), Some("One.\n\nTwo."));
    }

    use super::*;

    #[test]
    fn a_word_replaced_in_place_comes_back_with_one_undo() {
        let mut e = Editor::from_text("Teh cat sat.");
        e.replace_in_line(0, 0, 3, "The");
        assert_eq!(e.text(), "The cat sat.");
        assert_eq!((e.cy, e.cx), (0, 3));
        assert!(e.undo());
        assert_eq!(e.text(), "Teh cat sat.", "one step back is the whole fix");
        assert!(e.redo());
        assert_eq!(e.text(), "The cat sat.");
    }

    fn ed(s: &str) -> Editor {
        Editor::from_text(s)
    }

    fn numbered(n: usize) -> Editor {
        ed(&(0..n)
            .map(|i| format!("line {i}"))
            .collect::<Vec<_>>()
            .join("\n"))
    }

    #[test]
    fn room_is_kept_below_the_cursor() {
        let mut e = numbered(40);
        let rows = e.layout(80);
        e.cy = 9;
        // Plain clamping leaves the cursor on the last of 10 rows...
        e.clamp_scroll(&rows, 10);
        assert_eq!(e.scroll, 0);
        // ...keeping room scrolls so three rows show beneath it.
        e.keep_room_below(&rows, 10, 3);
        assert_eq!(e.scroll, 3);
        assert_eq!(e.scroll + 10 - 1 - e.cy, 3);
        // Moving up inside the view doesn't scroll back.
        e.cy = 6;
        e.keep_room_below(&rows, 10, 3);
        assert_eq!(e.scroll, 3);
    }

    #[test]
    fn room_below_shrinks_on_a_short_pane() {
        let mut e = numbered(40);
        let rows = e.layout(80);
        e.cy = 3;
        e.keep_room_below(&rows, 4, 3);
        // A four-row pane can spare one row, not three.
        assert_eq!(e.scroll, 1);
    }

    #[test]
    fn typewriter_keeps_the_cursor_mid_pane() {
        let mut e = numbered(40);
        let rows = e.layout(80);
        e.cy = 25;
        e.centre_on_cursor(&rows, 11);
        assert_eq!(e.cy - e.scroll, 5);
        // Near the top there's nothing to scroll past.
        e.cy = 2;
        e.centre_on_cursor(&rows, 11);
        assert_eq!(e.scroll, 0);
    }

    #[test]
    fn no_selection_until_the_cursor_moves_off_the_anchor() {
        let mut e = ed("hello world");
        e.cx = 3;
        e.begin_select();
        assert!(!e.has_selection(), "anchor == cursor is not a selection");
        e.cx = 7;
        assert!(e.has_selection());
    }

    #[test]
    fn selection_is_ordered_regardless_of_drag_direction() {
        let mut e = ed("hello world");
        e.cx = 8;
        e.begin_select();
        e.cx = 2; // dragged backwards
        assert_eq!(e.selection(), Some(((0, 2), (0, 8))));
        assert_eq!(e.selected_text().as_deref(), Some("llo wo"));
    }

    #[test]
    fn selection_spans_lines() {
        let mut e = ed("one\ntwo\nthree");
        e.cy = 0;
        e.cx = 1;
        e.begin_select();
        e.cy = 2;
        e.cx = 3;
        assert_eq!(e.selected_text().as_deref(), Some("ne\ntwo\nthr"));
    }

    #[test]
    fn row_selection_clips_to_the_visual_row() {
        let mut e = ed("aaaabbbbcccc");
        e.cx = 2;
        e.begin_select();
        e.cx = 10;
        // A wrapped row covering chars 4..8 is entirely inside the selection.
        let mid = VisRow {
            line: 0,
            start: 4,
            end: 8,
        };
        assert_eq!(e.row_selection(mid), Some((4, 8)));
        // The first row is only selected from char 2.
        let first = VisRow {
            line: 0,
            start: 0,
            end: 4,
        };
        assert_eq!(e.row_selection(first), Some((2, 4)));
        // A row past the selection end is untouched.
        let last = VisRow {
            line: 0,
            start: 10,
            end: 12,
        };
        assert_eq!(e.row_selection(last), None);
    }

    #[test]
    fn rows_outside_the_selected_lines_are_untouched() {
        let mut e = ed("one\ntwo\nthree");
        e.cy = 1;
        e.cx = 0;
        e.begin_select();
        e.cy = 1;
        e.cx = 3;
        assert_eq!(
            e.row_selection(VisRow {
                line: 0,
                start: 0,
                end: 3
            }),
            None
        );
        assert_eq!(
            e.row_selection(VisRow {
                line: 2,
                start: 0,
                end: 5
            }),
            None
        );
        assert_eq!(
            e.row_selection(VisRow {
                line: 1,
                start: 0,
                end: 3
            }),
            Some((0, 3))
        );
    }

    fn typed(e: &mut Editor, s: &str) {
        for c in s.chars() {
            e.insert(c);
        }
    }

    #[test]
    fn undo_takes_back_a_word_at_a_time() {
        let mut e = ed("");
        typed(&mut e, "Wren ran ");
        typed(&mut e, "home");
        assert_eq!(e.text(), "Wren ran home");
        assert!(e.undo());
        assert_eq!(e.text(), "Wren ran ", "the last word goes first");
        assert!(e.undo());
        assert_eq!(e.text(), "Wren ", "a word and its space are one step");
        assert!(e.undo());
        assert_eq!(e.text(), "");
        assert!(!e.undo(), "nothing left");
        assert!(e.redo());
        assert!(e.redo());
        assert_eq!(e.text(), "Wren ran ");
    }

    #[test]
    fn deleting_is_its_own_step_and_a_new_edit_clears_redo() {
        let mut e = ed("");
        typed(&mut e, "hello");
        e.backspace();
        e.backspace();
        assert_eq!(e.text(), "hel");
        assert!(e.undo());
        assert_eq!(e.text(), "hello", "both backspaces undo together");
        assert!(e.undo());
        assert_eq!(e.text(), "");
        assert!(e.redo());
        typed(&mut e, "!");
        assert!(!e.redo(), "typing after an undo drops the redo");
    }

    #[test]
    fn typing_over_a_selection_replaces_it_and_undoes_in_one_step() {
        let mut e = ed("the grey lot");
        e.select((0, 4), (0, 8));
        assert_eq!(e.selected_text().as_deref(), Some("grey"));
        assert!(e.delete_selection());
        typed(&mut e, "empty");
        assert_eq!(e.text(), "the empty lot");
        assert!(e.undo());
        assert_eq!(e.text(), "the grey lot");
    }

    #[test]
    fn a_multi_paragraph_paste_lands_as_one_step_with_the_cursor_after_it() {
        let mut e = ed("ab");
        e.cx = 1;
        e.insert_str("1\n2\n3");
        assert_eq!(e.text(), "a1\n2\n3b");
        assert_eq!((e.cy, e.cx), (2, 1));
        assert!(e.undo());
        assert_eq!(e.text(), "ab");
    }

    #[test]
    fn replacing_the_whole_text_undoes() {
        let mut e = ed("old words");
        e.set_text("new words entirely");
        assert!(e.undo());
        assert_eq!(e.text(), "old words");
    }

    #[test]
    fn a_selection_across_paragraphs_deletes_cleanly() {
        let mut e = ed("one\ntwo\nthree");
        e.select((0, 1), (2, 2));
        assert!(e.delete_selection());
        assert_eq!(e.text(), "oree");
        assert_eq!((e.cy, e.cx), (0, 1));
    }

    #[test]
    fn clearing_drops_the_selection() {
        let mut e = ed("hello");
        e.begin_select();
        e.cx = 4;
        assert!(e.has_selection());
        e.clear_selection();
        assert!(!e.has_selection());
        assert_eq!(e.selected_text(), None);
    }

    #[test]
    fn pasted_text_comes_in_clean() {
        let mut e = Editor::from_text("Ada said ");
        e.place(0, 9);
        e.insert_str("hi\tthere\u{7}\r\nnext\rlast\u{1b}");
        assert_eq!(e.lines, vec!["Ada said hi there", "next", "last"]);
        assert_eq!((e.cy, e.cx), (2, 4), "the cursor ends after what went in");
    }

    #[test]
    fn a_tab_in_a_loaded_scene_stays_and_takes_no_room() {
        let mut e = Editor::from_text("a\tb");
        assert_eq!(e.lines[0], "a\tb", "loading never changes the words");
        let rows = e.layout(2);
        assert_eq!(
            rows.len(),
            1,
            "the tab draws as nothing, so a and b fit: {rows:?}"
        );
        e.place(0, 3);
        assert_eq!(e.cursor_vis(&rows), (0, 2));
    }

    #[test]
    fn the_cursor_and_the_wrap_agree_on_accents() {
        // "café" written with a combining accent: four letters, five chars.
        let text = "cafe\u{301} cafe\u{301}";
        let mut e = Editor::from_text(text);
        let rows = e.layout(4);
        assert_eq!((rows[0].start, rows[0].end), (0, 5), "{rows:?}");
        let wide = e.layout(20);
        e.place(0, 11);
        assert_eq!(e.cursor_vis(&wide), (0, 9), "the end of the second café");
        // Down and up land after the accent, never between it and its letter.
        e.go_to(&wide, 0, 4);
        assert_eq!(e.cx, 5);
        e.go_to(&wide, 0, 9);
        assert_eq!(e.cx, 11);
    }

    /// A long chapter in one file fills the undo budget. Stepping back must
    /// never cost the words a step forward would bring back.
    #[test]
    fn redo_brings_back_the_newest_words_of_a_long_scene() {
        let chapter = "The rain kept on over the harbour all night.\n".repeat(4_000);
        let mut e = ed(&chapter);
        e.scene_end();
        for i in 0..60 {
            e.insert_str(&format!("line {i}\n"));
        }
        e.insert_str(&chapter);
        e.insert_str("the newest words");
        let newest = e.text();
        assert!(e.undo(), "the last line");
        assert!(e.undo(), "the chapter that was pasted in");
        assert!(e.redo());
        assert!(e.redo(), "both steps come back");
        assert!(e.text() == newest, "with the newest words");
    }

    /// The same for undo: how far it reaches doesn't hang on how long the
    /// scene is, only on how much was changed.
    #[test]
    fn undo_reaches_as_far_back_in_a_long_scene() {
        let mut e = ed(&"The rain kept on over the harbour all night.\n".repeat(40_000));
        let first = e.text();
        for i in 0..250 {
            e.place(i * 100, 4);
            e.insert_str("cold ");
        }
        let mut back = 0;
        while e.undo() {
            back += 1;
        }
        assert_eq!(back, 250);
        assert!(e.text() == first);
    }

    /// Pasting over a selection is one thing to the writer who did it.
    #[test]
    fn a_paste_over_a_selection_is_one_step() {
        let mut e = ed("the grey lot");
        e.select((0, 4), (0, 8));
        e.delete_selection();
        e.insert_str("long\nempty");
        assert_eq!(e.text(), "the long\nempty lot");
        assert!(e.undo());
        assert_eq!(e.text(), "the grey lot");
        assert!(!e.undo(), "and there was nothing before it");
        // A cut and a paste somewhere else are two.
        e.select((0, 0), (0, 4));
        e.delete_selection();
        e.scene_end();
        e.insert_str(" the ");
        assert!(e.undo());
        assert_eq!(e.text(), "grey lot");
    }

    /// Typing here, then there, is two steps, however quickly it's done.
    #[test]
    fn typing_in_two_places_is_two_steps() {
        let mut e = ed("one\ntwo");
        e.place(0, 3);
        typed(&mut e, "a");
        e.place(1, 3);
        typed(&mut e, "b");
        assert_eq!(e.text(), "onea\ntwob");
        assert!(e.undo());
        assert_eq!(e.text(), "onea\ntwo");
        assert!(e.undo());
        assert_eq!(e.text(), "one\ntwo");
    }

    #[test]
    fn end_stays_on_the_row_it_was_pressed_on() {
        let mut e = ed("one two three four five six");
        let rows = e.layout(10);
        assert!(rows.len() > 2, "{rows:?}");
        e.place(0, 1);
        e.end(&rows);
        assert_eq!(e.cursor_vis(&rows).0, 0, "still the first row");
        assert_eq!(e.cx, 7, "after the last word that shows on it");
        e.end(&rows);
        assert_eq!(e.cx, 7, "and pressing it again stays there");
        // The last row has nothing after it: its end is the paragraph's.
        e.scene_end();
        e.home(&rows);
        e.end(&rows);
        assert_eq!(e.cx, 27);
    }

    #[test]
    fn up_never_sticks_on_a_row_shorter_than_where_you_were() {
        // The second row is much shorter than the third.
        let mut e = ed("aaaa bbbb cc dddddddddd eeeeeeeee");
        let rows = e.layout(10);
        e.scene_end();
        let mut at = e.cursor_vis(&rows).0;
        while at > 0 {
            e.up(&rows);
            assert_eq!(e.cursor_vis(&rows).0, at - 1, "one row up: {rows:?}");
            at -= 1;
        }
        for want in 1..rows.len() {
            e.down(&rows);
            assert_eq!(e.cursor_vis(&rows).0, want, "one row down");
        }
    }

    #[test]
    fn a_click_past_the_end_of_a_wrapped_row_stays_on_it() {
        let mut e = ed("one two three four five six");
        let rows = e.layout(10);
        e.click(&rows, 0, 60);
        assert_eq!(e.cursor_vis(&rows).0, 0);
    }

    #[test]
    fn every_kind_of_line_break_in_a_paste_is_a_line_break() {
        // Word's manual line break is a vertical tab, and a web page can hold
        // the Unicode ones. Left out, they run two words into one.
        for br in [
            "\n", "\r", "\r\n", "\u{b}", "\u{c}", "\u{85}", "\u{2028}", "\u{2029}",
        ] {
            let mut e = ed("");
            e.insert_str(&format!("the first line{br}the second"));
            assert_eq!(e.lines, ["the first line", "the second"], "{br:?}");
        }
    }

    #[test]
    fn a_word_with_its_accent_in_two_pieces_is_one_word() {
        // How a Mac spells "cafés" in a file: the accent is its own letter.
        let word = "cafe\u{301}s";
        let mut e = ed(&format!("{word} open"));
        e.word_right();
        assert_eq!(e.cx, 6);
        e.place(0, 2);
        assert!(e.toggle_wrap("*"));
        assert_eq!(e.lines[0], format!("*{word}* open"));
        let mut e = ed(&format!("two {word} open"));
        e.place(0, 4);
        e.delete_word_forward();
        assert_eq!(e.lines[0], "two  open", "no accent left on its own");
    }

    /// The cursor moves by what a reader sees as a letter: an accent or a
    /// joined emoji is never stopped inside, where the next letter typed
    /// would pull it apart.
    #[test]
    fn left_and_right_step_over_a_whole_letter() {
        for letter in ["e\u{301}", "❤\u{fe0f}", "👩\u{200d}🚀", "क\u{94d}"] {
            let n = letter.chars().count();
            let mut e = ed(&format!("a{letter}b"));
            e.place(0, 1);
            e.right();
            assert_eq!(e.cx, 1 + n, "right over {letter:?}");
            e.left();
            assert_eq!(e.cx, 1, "left over {letter:?}");
        }
    }

    fn some_text(d: &mut crate::dice::Dice, most: usize) -> String {
        (0..d.below(most + 1))
            .map(|_| {
                if d.often(6) {
                    "\n"
                } else {
                    *d.pick(crate::dice::LETTERS)
                }
            })
            .collect()
    }

    /// The scene was closed, another program (or a replace across the book)
    /// changed it, and it was opened again.
    #[test]
    fn a_change_from_outside_is_an_undo_step_of_its_own() {
        let mut e = ed("One.\n\nTwo.\n\nThree.");
        e.place(0, 4);
        e.insert_str(" Mine.");
        let mine = e.text();
        let h = e.take_history();

        let mut e = ed(&mine.replace("Three.", "Three, from the phone.\n\nFour."));
        e.set_history(h);
        assert!(e.undo());
        assert_eq!(e.text(), mine, "only what the phone wrote");
        assert!(e.redo());
        assert!(e.text().ends_with("the phone.\n\nFour."));
        assert!(e.undo() && e.undo());
        assert_eq!(e.text(), "One.\n\nTwo.\n\nThree.");
        assert!(!e.undo());

        // Opened again as it was: nothing is added, and redo still works.
        let h = e.take_history();
        let mut e = ed("One.\n\nTwo.\n\nThree.");
        e.set_history(h);
        assert!(!e.undo());
        assert!(e.redo());
        assert_eq!(e.text(), mine);
    }

    #[test]
    fn marks_go_against_the_words_not_the_spaces() {
        // A double click in many programs takes the space after the word too.
        let mut e = ed("It was very late.");
        e.select((0, 6), (0, 12));
        assert!(e.toggle_wrap("*"));
        assert_eq!(e.text(), "It was *very* late.");
        assert_eq!(e.selected_text().as_deref(), Some("very"));
        assert!(e.toggle_wrap("*"));
        assert_eq!(e.text(), "It was very late.");
        e.select((0, 6), (0, 7));
        assert!(!e.toggle_wrap("*"), "a space alone has nothing to mark");
        assert_eq!(e.text(), "It was very late.");
    }

    /// Words with their marks but none of the spaces and breaks between
    /// them: what a move, a cut or an undo must never lose.
    fn letters(s: &str) -> String {
        s.chars().filter(|c| !c.is_whitespace()).collect()
    }

    /// Two hundred thousand keys, pressed at random. Whatever is pressed:
    /// the page is laid out whole, the cursor is somewhere real, a cut put
    /// back is the same words, and undoing it all is the text it began with.
    #[test]
    fn random_keys_never_lose_a_word() {
        crate::dice::many(400, |seed, d| {
            let mut first = some_text(d, 160);
            let mut e = ed(&first);
            let width = 1 + d.below(40);
            let mut steps = 0;
            for turn in 0..500 {
                let rows = e.layout(width);
                let why = || format!("seed {seed}, key {turn}, width {width}");
                // Every letter is on one row, in order, and no row is too wide.
                let mut at = (0, 0);
                for r in &rows {
                    if r.line != at.0 {
                        assert_eq!(at.1, e.lines[at.0].chars().count(), "{}", why());
                        at = (at.0 + 1, 0);
                    }
                    assert_eq!((r.line, r.start), at, "{}", why());
                    let line = e.line_chars(r.line);
                    let row = &line[r.start..r.end];
                    let wide: usize = letters::widths(row).iter().sum();
                    let one = letters::after(row, 0) == row.len();
                    assert!(wide <= width || one, "{} {row:?}", why());
                    assert_eq!(letters::start_of(&line, r.start), r.start, "{}", why());
                    at.1 = r.end;
                }
                assert_eq!(at, (e.lines.len() - 1, e.line_len(e.lines.len() - 1)));
                let (row, _) = e.cursor_vis(&rows);
                assert_eq!(rows[row].line, e.cy, "{}", why());
                assert!(e.cx <= e.line_len(e.cy), "{}", why());

                let before = e.text();
                let depth = e.hist.undo.len();
                match d.below(27) {
                    0..=5 => e.insert(*d.pick(&['a', 'e', ' ', '\u{301}', '中', '*'])),
                    6 => e.newline(),
                    7 => e.backspace(),
                    8 => e.delete(),
                    9 => {
                        let paste = some_text(d, 30);
                        e.delete_selection();
                        let left = letters(&e.text()).chars().count();
                        e.insert_str(&paste);
                        let all = letters(&e.text()).chars().count();
                        assert_eq!(all, left + letters(&paste).chars().count(), "{}", why());
                    }
                    10 => {
                        // Cut, then paste in the same place.
                        let cut = e.selected_text().unwrap_or_default();
                        if e.delete_selection() {
                            e.insert_str(&cut);
                            assert_eq!(letters(&e.text()), letters(&before), "{}", why());
                        }
                    }
                    11 => {
                        if e.undo() {
                            assert!(e.redo(), "{}", why());
                            assert_eq!(e.text(), before, "{}", why());
                        }
                    }
                    12 => {
                        let mut n = 0;
                        while n < 4 && e.undo() {
                            n += 1;
                        }
                        for _ in 0..n {
                            assert!(e.redo(), "{}", why());
                        }
                        assert_eq!(e.text(), before, "{}", why());
                    }
                    13 => {
                        e.undo();
                    }
                    14 => {
                        e.up(&rows);
                        assert_eq!(e.cursor_vis(&rows).0, row.saturating_sub(1), "{}", why());
                    }
                    15 => {
                        e.down(&rows);
                        let want = (row + 1).min(rows.len() - 1);
                        assert_eq!(e.cursor_vis(&rows).0, want, "{}", why());
                    }
                    16 => {
                        e.end(&rows);
                        assert_eq!(e.cursor_vis(&rows).0, row, "{}", why());
                    }
                    17 => {
                        e.home(&rows);
                        assert_eq!(e.cursor_vis(&rows).0, row, "{}", why());
                    }
                    18 => {
                        e.left();
                        e.extend_from_here();
                    }
                    19 => e.word_left(),
                    20 => e.word_right(),
                    21 => {
                        let (r, c) = (d.below(rows.len() + 3), d.below(width + 9));
                        if d.often(50) {
                            e.click(&rows, r, c);
                        } else {
                            e.drag(&rows, r, c);
                        }
                    }
                    22 => {
                        let mark = *d.pick(&["*", "**"]);
                        e.toggle_wrap(mark);
                        let bare = |s: &str| s.replace('*', "");
                        assert_eq!(bare(&e.text()), bare(&before), "{}", why());
                    }
                    23 => e.delete_word_back(),
                    24 => e.delete_word_forward(),
                    25 => {
                        // Off to another scene and back, sometimes to find
                        // that another program wrote here meanwhile.
                        let mut now = before.clone();
                        if d.often(30) {
                            now.push_str(&some_text(d, 20));
                        }
                        let h = e.take_history();
                        if h.bytes() == 0 {
                            first = now.clone();
                        }
                        e = ed(&now);
                        e.set_history(h);
                        assert_eq!(e.text(), now, "{}", why());
                    }
                    _ => {
                        let n = d.below(before.chars().count() + 1);
                        e.set_text(&before.chars().rev().take(n).collect::<String>());
                    }
                }
                steps += usize::from(e.hist.undo.len() > depth);
            }
            if steps < DEPTH {
                while e.undo() {}
                assert_eq!(e.text(), first, "seed {seed}: undone to where it began");
            }
        });
    }
}
