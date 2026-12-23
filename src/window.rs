//! The terminal's window: what colour it is, and what it sends.
//!
//! Grimoire paints no background of its own. The page is the terminal's
//! window, dark or light, and the theme's colours are fitted to whichever it
//! is (`Theme::on`). To know, it asks: most terminals answer the question
//! `OSC 11 ; ?` with their background colour.
//!
//! The answer comes back the way keys do, and crossterm hands it over as
//! typing: Alt-`]`, then `11;rgb:1a1a/1b1b/2020` a character at a time, then
//! Ctrl-G. So [`Events`] stands between the terminal and the desk, takes the
//! answer out, and lets everything a person typed through. An answer that
//! reached the page would be junk in somebody's novel, so once one has
//! plainly begun it's never let go of as typing, however slowly it arrives.
//!
//! Windows' console has ways of its own. It has no word for a paste and types
//! it, a letter at a time; and it tells when a key is let go. So there
//! [`Events`] puts the paste together again.

use std::collections::VecDeque;
use std::io::Write;
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::time::{Duration, Instant};

use ratatui::crossterm::event::{self, Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use ratatui::style::Color;

use crate::theme;
use grimoire_core::settings;

const QUESTION: &[u8] = b"\x1b]11;?\x07";
/// How an answer starts. The Esc and the bracket can arrive apart.
const OPENS: &str = "\x1b]11;";

/// How long the first frame waits to hear. A terminal that answers does it
/// within a few milliseconds; one that never does costs this once.
const PATIENCE: Duration = Duration::from_millis(150);
/// An Esc on its own: the rest of an answer would be right behind it.
const ESC_PAUSE: Duration = Duration::from_millis(25);
/// The start of what looks like an answer, before it's plain that it is one.
const PAUSE: Duration = Duration::from_millis(500);
/// The window can change while a book is open (many turn dark at sunset), so
/// a terminal that has answered once is asked again.
const AGAIN: Duration = Duration::from_secs(3);

/// This many letters waiting at once were pasted: nobody types as fast.
const A_PASTE: usize = 12;
/// How long the next letter of a paste can take.
const NEXT_LETTER: Duration = Duration::from_millis(15);
/// A very long paste goes in piece by piece, so the page shows it coming.
const A_PIECE: Duration = Duration::from_millis(500);

/// What's known about the window.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Window {
    /// What the writer says it is, which wins.
    pub said: settings::Window,
    /// What the terminal answered, or a guess until it does.
    pub heard: Option<Color>,
    /// Only the 256 colours of old: full colour comes out as garbage here.
    pub few_colours: bool,
}

impl Window {
    /// The background everything is drawn on.
    pub fn ground(&self) -> Color {
        let light = match self.said {
            settings::Window::Auto => return self.heard.unwrap_or(theme::DARK),
            settings::Window::Dark => false,
            settings::Window::Light => true,
        };
        match self.heard {
            // The terminal's own shade, when the two agree.
            Some(c) if theme::is_light(c) == light => c,
            _ if light => theme::LIGHT,
            _ => theme::DARK,
        }
    }
}

/// What the keys held back look like so far.
#[derive(Debug, PartialEq)]
enum Heard {
    /// Somebody typing.
    No,
    /// It could still go either way.
    Perhaps,
    /// An answer, not all of it here yet.
    Plainly,
    /// A whole answer, and the colour in it if it named one.
    Answer(Option<Color>),
}

/// Keys, the mouse and everything else the terminal sends, with its answers
/// about the window taken out.
pub struct Events {
    from: Receiver<std::io::Result<Event>>,
    /// Let through, and waiting their turn.
    ready: VecDeque<std::io::Result<Event>>,
    /// Keys that might turn out to be an answer.
    held: Vec<KeyEvent>,
    /// An Esc has just been let through: a `]` now could still belong to it.
    after_esc: bool,
    /// A question is out, and nothing has come back yet.
    asked: bool,
    /// This terminal has answered before, and when it was last asked.
    answers: bool,
    last_asked: Instant,
    /// Windows' console: a paste is typed, and keys are let go.
    console: bool,
    /// The keys that are down there, by what they typed.
    down: Vec<char>,
    /// What the window's colour is, once the terminal has said.
    pub ground: Option<Color>,
}

impl Events {
    /// Start reading keys and the mouse, on a thread of their own. When the
    /// terminal window closes, crossterm 0.29's reader spins forever on the
    /// dead tty instead of returning; on this thread that can't stop the
    /// desk from seeing the hang-up, saving, and leaving (which ends the
    /// spinning thread).
    pub fn listen() -> Events {
        let (tx, from) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            loop {
                let ev = event::read();
                let failed = ev.is_err();
                if tx.send(ev).is_err() || failed {
                    break;
                }
            }
        });
        let mut events = Events::over(from);
        events.console = cfg!(windows);
        events
    }

    fn over(from: Receiver<std::io::Result<Event>>) -> Events {
        Events {
            from,
            ready: VecDeque::new(),
            held: Vec::new(),
            after_esc: false,
            asked: false,
            answers: false,
            last_asked: Instant::now(),
            console: false,
            down: Vec::new(),
            ground: None,
        }
    }

    /// Ask what colour the window is and give the terminal a moment to say,
    /// so the first frame is already right. What's typed meanwhile keeps.
    pub fn ask(&mut self) {
        let var = |k: &str| std::env::var(k).ok();
        self.ground = guess(var);
        if !can_be_asked(var) {
            return;
        }
        self.put_the_question();
        let until = Instant::now() + PATIENCE;
        while self.asked {
            let left = until.saturating_duration_since(Instant::now());
            match self.from.recv_timeout(left) {
                Ok(ev) => self.hear(ev),
                Err(_) => break,
            }
        }
    }

    fn put_the_question(&mut self) {
        let mut out = std::io::stdout();
        self.last_asked = Instant::now();
        self.asked = out.write_all(QUESTION).and_then(|()| out.flush()).is_ok();
    }

    /// The next key, click, paste or resize, waiting up to `wait` for one.
    /// Hearing that the window has changed colour counts as nothing
    /// happening, only sooner: the desk draws itself again, in colours that
    /// suit.
    pub fn next(&mut self, wait: Duration) -> Result<std::io::Result<Event>, RecvTimeoutError> {
        match self.one(wait)? {
            Ok(Event::Key(k)) if self.console => Ok(Ok(self.paste_from(k))),
            ev => Ok(ev),
        }
    }

    /// The paste that begins with this letter, if there is one. With a page
    /// drawn for every letter a long paste would stand still for minutes, a
    /// Tab in it would go to the next pane, and what follows would run there
    /// as keys.
    fn paste_from(&mut self, first: KeyEvent) -> Event {
        let Some(c) = types(&first) else {
            return Event::Key(first);
        };
        let began = Instant::now();
        let mut keys = vec![first];
        let mut text = String::from(c);
        let mut wait = match c {
            '\t' => NEXT_LETTER,
            _ => Duration::ZERO,
        };
        while began.elapsed() < A_PIECE
            && let Ok(ev) = self.one(wait)
        {
            match &ev {
                Ok(Event::Key(k)) if types(k).is_some() => {
                    text.extend(types(k));
                    keys.push(*k);
                }
                _ => {
                    self.ready.push_front(ev);
                    break;
                }
            }
            if keys.len() == A_PASTE {
                // One key held down is no paste, however many it sends.
                if text.chars().all(|other| other == c) {
                    break;
                }
                wait = NEXT_LETTER;
            }
        }
        if keys.len() > A_PASTE || (keys.len() == A_PASTE && text.chars().any(|other| other != c)) {
            return Event::Paste(text);
        }
        for k in keys.drain(1..).rev() {
            self.ready.push_front(Ok(Event::Key(k)));
        }
        Event::Key(first)
    }

    /// A key let go is nothing new, except a sign that no key was pressed
    /// for: one typed by its number (Alt with 0151 is a dash), or one in a
    /// paste that the keyboard doesn't have, like a curly quote.
    fn pressed(&mut self, ev: std::io::Result<Event>) -> Option<std::io::Result<Event>> {
        let k = match &ev {
            Ok(Event::Key(k)) => *k,
            Ok(Event::FocusGained | Event::FocusLost) => {
                self.down.clear();
                return Some(ev);
            }
            _ => return Some(ev),
        };
        let up = k.kind == KeyEventKind::Release;
        let KeyCode::Char(c) = k.code else {
            return (!up).then_some(ev);
        };
        if !up {
            if !self.down.contains(&c) {
                self.down.push(c);
            }
            return Some(ev);
        }
        // With Shift let go first, a key goes up under another name.
        if !self.down.is_empty() {
            let i = self.down.iter().position(|&d| d == c).unwrap_or(0);
            self.down.remove(i);
            return None;
        }
        // The window may have taken the press for itself (Ctrl-Shift-V), and
        // an accent waits for its letter: never those, they'd be stray.
        let accent = matches!(c, '¨' | '¯' | '´' | '¸' | '\u{2c2}'..='\u{2ff}' | '΄' | '΅');
        let sign = !c.is_ascii() && !c.is_alphanumeric() && !accent;
        sign.then(|| Ok(Event::Key(k.code.into())))
    }

    /// The same, one key at a time.
    fn one(&mut self, wait: Duration) -> Result<std::io::Result<Event>, RecvTimeoutError> {
        if self.answers && !self.asked && self.last_asked.elapsed() >= AGAIN {
            self.put_the_question();
        }
        let until = Instant::now() + wait;
        loop {
            if let Some(ev) = self.ready.pop_front() {
                return Ok(ev);
            }
            let pause = self.pause();
            let left = until.saturating_duration_since(Instant::now());
            match self.from.recv_timeout(pause.unwrap_or(left)) {
                Ok(ev) => {
                    let before = self.ground;
                    self.hear(ev);
                    if self.ground != before {
                        return Err(RecvTimeoutError::Timeout);
                    }
                }
                Err(RecvTimeoutError::Timeout) if pause.is_some() => self.let_go(),
                Err(e) => return Err(e),
            }
        }
    }

    /// How long to hold on to what's held before taking it for typing. The
    /// terminal always sends the rest of an answer it has begun.
    fn pause(&self) -> Option<Duration> {
        match self.held.as_slice() {
            [] => None,
            [k] if k.code == KeyCode::Esc => Some(ESC_PAUSE),
            _ if self.read() == Heard::Plainly => None,
            _ => Some(PAUSE),
        }
    }

    /// One more thing from the terminal.
    fn hear(&mut self, ev: std::io::Result<Event>) {
        let ev = match self.console {
            true => match self.pressed(ev) {
                Some(ev) => ev,
                None => return,
            },
            false => ev,
        };
        let key = match &ev {
            Ok(Event::Key(k)) if self.asked => *k,
            _ => {
                self.ready.push_back(ev);
                return;
            }
        };
        self.held.push(key);
        match self.read() {
            Heard::Perhaps | Heard::Plainly => {}
            Heard::Answer(colour) => {
                self.held.clear();
                self.after_esc = false;
                self.asked = false;
                if colour.is_some() {
                    self.ground = colour;
                    self.answers = true;
                }
            }
            Heard::No => {
                self.held.pop();
                self.let_go();
                // What didn't fit may itself be where an answer starts.
                self.held.push(key);
                if self.read() == Heard::No {
                    self.let_go();
                }
            }
        }
    }

    /// It was somebody typing: let it through. Unless it plainly was an
    /// answer, broken off: that's the terminal's, and never the writer's.
    fn let_go(&mut self) {
        if self.held.is_empty() {
            return;
        }
        if self.read() == Heard::Plainly {
            self.held.clear();
            return;
        }
        self.after_esc = matches!(self.held.as_slice(), [k] if k.code == KeyCode::Esc);
        self.ready
            .extend(self.held.drain(..).map(|k| Ok(Event::Key(k))));
    }

    /// What the held keys say, put back into the characters they came as.
    fn read(&self) -> Heard {
        let mut said = String::new();
        for k in &self.held {
            let plain = k.modifiers.difference(KeyModifiers::SHIFT).is_empty();
            match k.code {
                KeyCode::Esc if plain => said.push('\x1b'),
                KeyCode::Char(c @ (']' | '\\')) if k.modifiers == KeyModifiers::ALT => {
                    said.extend(['\x1b', c]);
                }
                KeyCode::Char('g') if k.modifiers == KeyModifiers::CONTROL => said.push('\x07'),
                KeyCode::Char(c) if plain => said.push(c),
                _ => return Heard::No,
            }
        }
        if self.after_esc && said.starts_with(']') {
            said.insert(0, '\x1b');
        }
        if said.is_empty() {
            return Heard::No;
        }
        if OPENS.starts_with(&said) {
            return Heard::Perhaps;
        }
        let Some(body) = said.strip_prefix(OPENS) else {
            return Heard::No;
        };
        let end = body
            .strip_suffix('\x07')
            .or_else(|| body.strip_suffix("\x1b\\"));
        if let Some(colour) = end {
            return Heard::Answer(colour_named(colour));
        }
        let body = body.strip_suffix('\x1b').unwrap_or(body);
        let part = |c: char| c.is_ascii_hexdigit() || "rg:/#".contains(c);
        if body.len() <= 40 && body.chars().all(part) {
            Heard::Plainly
        } else {
            Heard::No
        }
    }
}

/// What a key types, when it does nothing but type.
fn types(k: &KeyEvent) -> Option<char> {
    let with = k.modifiers.difference(KeyModifiers::SHIFT);
    // AltGr arrives as Ctrl and Alt.
    let alt_gr = with == KeyModifiers::CONTROL | KeyModifiers::ALT;
    match k.code {
        KeyCode::Char(c) if with.is_empty() || (alt_gr && !c.is_ascii_alphanumeric()) => Some(c),
        KeyCode::Enter if with.is_empty() => Some('\n'),
        KeyCode::Tab if with.is_empty() => Some('\t'),
        _ => None,
    }
}

/// `rgb:1a1a/1b1b/2020` (one to four digits each), `rgba:` with an alpha
/// after, or `#1a1b20`.
fn colour_named(s: &str) -> Option<Color> {
    let one = |h: &str| {
        let most = (1u32 << (4 * h.len().min(4))) - 1;
        let v = u32::from_str_radix(h, 16).ok()?;
        (h.len() <= 4).then_some((v * 255 / most) as u8)
    };
    let parts: Vec<&str> = match s.strip_prefix("rgb:").or_else(|| s.strip_prefix("rgba:")) {
        Some(rest) => rest.split('/').collect(),
        None => {
            let hex = s.strip_prefix('#')?;
            if hex.is_empty() || !hex.is_ascii() || hex.len() % 3 != 0 {
                return None;
            }
            let n = hex.len() / 3;
            vec![&hex[..n], &hex[n..2 * n], &hex[2 * n..]]
        }
    };
    let [r, g, b] = parts.get(..3)?.try_into().ok()?;
    Some(Color::Rgb(one(r)?, one(g)?, one(b)?))
}

/// The Linux console and a dumb terminal would print the question, and
/// Windows' console has its own way with answers.
fn can_be_asked(var: impl Fn(&str) -> Option<String>) -> bool {
    !cfg!(windows) && !matches!(var("TERM").as_deref(), None | Some("" | "dumb" | "linux"))
}

/// What some terminals leave in the environment: `COLORFGBG=0;15` is black on
/// white. It's only there to start from; the terminal's own answer wins.
fn guess(var: impl Fn(&str) -> Option<String>) -> Option<Color> {
    let said = var("COLORFGBG")?;
    match said.rsplit(';').next()?.parse::<u8>().ok()? {
        7 | 15 => Some(theme::LIGHT),
        0..=15 => Some(theme::DARK),
        _ => None,
    }
}

/// The Mac's own Terminal had only 256 colours until macOS 26, and reads a
/// full colour as something else entirely (blinking, reversed). It says so
/// when it can do better.
pub fn few_colours() -> bool {
    few(|k| std::env::var(k).ok())
}

fn few(var: impl Fn(&str) -> Option<String>) -> bool {
    let full = matches!(var("COLORTERM").as_deref(), Some("truecolor" | "24bit"));
    !full && var("TERM_PROGRAM").as_deref() == Some("Apple_Terminal")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc::{Sender, channel};

    const WHITE: Color = Color::Rgb(255, 255, 255);

    /// A terminal that has just been asked, and the keys it will send.
    fn asked() -> (Sender<std::io::Result<Event>>, Events) {
        let (tx, rx) = channel();
        let mut e = Events::over(rx);
        e.asked = true;
        (tx, e)
    }

    /// Keys the way crossterm hands over these bytes when they come in one
    /// go: an Esc makes the next character an Alt, a control byte a Ctrl.
    fn keys(bytes: &str) -> Vec<KeyEvent> {
        let mut out = Vec::new();
        let mut esc = false;
        for c in bytes.chars() {
            let (code, mut mods) = match c {
                '\x1b' => {
                    esc = true;
                    continue;
                }
                '\x07' => (KeyCode::Char('g'), KeyModifiers::CONTROL),
                c if c.is_ascii_uppercase() => (KeyCode::Char(c), KeyModifiers::SHIFT),
                c => (KeyCode::Char(c), KeyModifiers::NONE),
            };
            if std::mem::take(&mut esc) {
                mods |= KeyModifiers::ALT;
            }
            out.push(KeyEvent::new(code, mods));
        }
        if esc {
            out.push(KeyCode::Esc.into());
        }
        out
    }

    fn send(tx: &Sender<std::io::Result<Event>>, bytes: &str) {
        for k in keys(bytes) {
            tx.send(Ok(Event::Key(k))).unwrap();
        }
    }

    /// Windows' console, with this pasted into it: every letter is a key that
    /// goes down and up again, and one that the keyboard doesn't have only
    /// goes up.
    fn pasted(tx: &Sender<std::io::Result<Event>>, text: &str) {
        for c in text.chars() {
            let code = match c {
                '\n' => KeyCode::Enter,
                '\t' => KeyCode::Tab,
                c => KeyCode::Char(c),
            };
            for kind in [KeyEventKind::Press, KeyEventKind::Release] {
                if c < '\u{a0}' || c.is_alphabetic() || kind == KeyEventKind::Release {
                    let k = KeyEvent::new_with_kind(code, KeyModifiers::NONE, kind);
                    tx.send(Ok(Event::Key(k))).unwrap();
                }
            }
        }
    }

    fn console() -> (Sender<std::io::Result<Event>>, Events) {
        let (tx, rx) = channel();
        let mut e = Events::over(rx);
        e.console = true;
        (tx, e)
    }

    fn all(e: &mut Events) -> Vec<Event> {
        std::iter::from_fn(|| e.next(Duration::ZERO).ok().and_then(Result::ok)).collect()
    }

    #[test]
    fn a_paste_typed_by_the_console_is_one_paste() {
        let (tx, mut e) = console();
        let text = "\tShe said: “No — never.”\n\n\t« L’été »\u{a0}: nobody’s fault…\n";
        pasted(&tx, text);
        tx.send(Ok(Event::Resize(80, 24))).unwrap();
        pasted(&tx, "\tAnd then it rained.");
        assert_eq!(
            all(&mut e),
            [
                Event::Paste(text.into()),
                Event::Resize(80, 24),
                Event::Paste("\tAnd then it rained.".into())
            ]
        );
        // One of a whole chapter, while it's still being typed.
        let (tx, mut e) = console();
        let chapter = "The lamp went out and nobody said a word.\n".repeat(400);
        let typed = chapter.clone();
        let typist = std::thread::spawn(move || pasted(&tx, &typed));
        let mut page = String::new();
        let mut pieces = 0;
        while page.len() < chapter.len() {
            match e.next(Duration::from_secs(5)).unwrap().unwrap() {
                Event::Paste(text) => page += &text,
                Event::Key(k) => page.extend(types(&k)),
                other => panic!("{other:?}"),
            }
            pieces += 1;
        }
        typist.join().unwrap();
        assert_eq!(page, chapter);
        assert!(pieces < 200, "{pieces} pages for one paste");
    }

    #[test]
    fn what_somebody_types_stays_typing_on_windows() {
        let (tx, mut e) = console();
        // Quick keys while the desk was busy, and keys held down.
        let typed = "Tuesday\tjj";
        pasted(&tx, typed);
        let mut want: Vec<Event> = Vec::new();
        for c in typed.chars() {
            let code = match c {
                '\t' => KeyCode::Tab,
                c => KeyCode::Char(c),
            };
            want.push(Event::Key(code.into()));
        }
        let mut hold = |code: KeyCode, mods: KeyModifiers| {
            for _ in 0..40 {
                let k = Event::Key(KeyEvent::new(code, mods));
                tx.send(Ok(k.clone())).unwrap();
                want.push(k);
            }
            let up = KeyEvent::new_with_kind(code, mods, KeyEventKind::Release);
            tx.send(Ok(Event::Key(up))).unwrap();
        };
        hold(KeyCode::Down, KeyModifiers::NONE);
        hold(KeyCode::Char('k'), KeyModifiers::NONE);
        hold(KeyCode::Char('z'), KeyModifiers::CONTROL);
        hold(KeyCode::Enter, KeyModifiers::NONE);
        assert_eq!(all(&mut e), want);
    }

    #[test]
    fn a_key_let_go_types_only_what_no_key_was_pressed_for() {
        let (tx, mut e) = console();
        let send = |c: char, kind: KeyEventKind| {
            let k = KeyEvent::new_with_kind(KeyCode::Char(c), KeyModifiers::NONE, kind);
            tx.send(Ok(Event::Key(k))).unwrap();
        };
        let (press, release) = (KeyEventKind::Press, KeyEventKind::Release);
        // Shift let go before the letter; a French 2, which is an é without it.
        for (down, up) in [('A', 'a'), ('2', 'é'), ('"', '\'')] {
            send(down, press);
            send(up, release);
        }
        // Two keys that overlap.
        send('t', press);
        send('H', press);
        send('t', release);
        send('h', release);
        // An accent on its way to its letter, the key that opened the desk,
        // and a V whose press the window took: here, and in Moscow.
        for up in ['^', '´', '¨', '`', '\'', 'g', 'v', 'м'] {
            send(up, release);
        }
        // By their numbers.
        for up in ['—', '«', '\u{a0}', '“', '…'] {
            send(up, release);
        }
        let typed: String = all(&mut e)
            .iter()
            .map(|ev| match ev {
                Event::Key(k) if k.kind == press => types(k).unwrap(),
                other => panic!("{other:?}"),
            })
            .collect();
        assert_eq!(typed, "A2\"tH—«\u{a0}“…");
    }

    /// Everything that reaches the desk, until there's nothing left to come
    /// and nothing held back that a pause would let go.
    fn through(e: &mut Events) -> Vec<KeyEvent> {
        let mut out = Vec::new();
        loop {
            let before = e.ground;
            match e.next(Duration::ZERO) {
                Ok(Ok(Event::Key(k))) => out.push(k),
                Err(_) if e.ground == before => return out,
                _ => {}
            }
        }
    }

    #[test]
    fn an_answer_is_taken_out_and_the_typing_round_it_goes_through() {
        for answer in [
            "\x1b]11;rgb:ffff/ffff/ffff\x07",
            "\x1b]11;rgb:FFFF/FFFF/FFFF\x1b\\",
            "\x1b]11;rgb:ff/ff/ff\x07",
            "\x1b]11;rgba:ffff/ffff/ffff/ffff\x07",
            "\x1b]11;#ffffff\x1b\\",
        ] {
            let (tx, mut e) = asked();
            send(&tx, &format!("ab{answer}c"));
            assert_eq!(through(&mut e), keys("abc"), "{answer:?}");
            assert_eq!(e.ground, Some(WHITE), "{answer:?}");
            assert!(e.answers && !e.asked);
        }
    }

    #[test]
    fn an_answer_cut_in_two_is_still_an_answer() {
        let whole = "\x1b]11;rgb:1a1a/1b1b/2020\x1b\\";
        for cut in 1..whole.len() {
            let (tx, mut e) = asked();
            send(&tx, &whole[..cut]);
            send(&tx, &whole[cut..]);
            assert_eq!(through(&mut e), [], "cut at {cut}");
            assert_eq!(e.ground, Some(Color::Rgb(0x1a, 0x1b, 0x20)), "cut at {cut}");
        }
    }

    /// Over a slow line the pieces can be a while apart. Not one character of
    /// an answer may ever land in the page.
    #[test]
    fn an_answer_that_dawdles_never_becomes_typing() {
        let (tx, mut e) = asked();
        send(&tx, "\x1b");
        assert_eq!(through(&mut e), keys("\x1b"), "an Esc is let go of soon");
        send(&tx, "]11;rgb:ff");
        assert_eq!(through(&mut e), []);
        send(&tx, "ff/ffff/ffff");
        assert_eq!(through(&mut e), []);
        send(&tx, "\x07ok");
        assert_eq!(through(&mut e), keys("ok"));
        assert_eq!(e.ground, Some(WHITE));
    }

    #[test]
    fn what_only_looks_like_an_answer_is_typing() {
        for typed in [
            "\x1b",
            "\x1b]",
            "\x1b]1",
            "\x1b]1x",
            "\x1b]12;a",
            "]11;",
            "11;rgb:ff",
        ] {
            let (tx, mut e) = asked();
            send(&tx, typed);
            assert_eq!(through(&mut e), keys(typed), "{typed:?}");
            assert_eq!(e.ground, None);
        }
        // An Esc, and then the real thing.
        let (tx, mut e) = asked();
        tx.send(Ok(Event::Key(KeyCode::Esc.into()))).unwrap();
        send(&tx, "\x1b]11;#ffffff\x07");
        assert_eq!(through(&mut e), [KeyEvent::from(KeyCode::Esc)]);
        assert_eq!(e.ground, Some(WHITE));
    }

    #[test]
    fn an_answer_broken_off_is_dropped_and_the_typing_after_it_kept() {
        let (tx, mut e) = asked();
        send(&tx, "\x1b]11;rgb:ffff/ff");
        send(&tx, "the");
        assert_eq!(through(&mut e), keys("the"));
    }

    #[test]
    fn nothing_is_held_back_when_nothing_was_asked() {
        let (tx, mut e) = asked();
        e.asked = false;
        let typed = "\x1b]11;rgb:ffff/ffff/ffff\x07";
        send(&tx, typed);
        assert_eq!(through(&mut e), keys(typed));
        assert_eq!(e.ground, None);
    }

    #[test]
    fn a_window_that_changes_wakes_the_desk() {
        let (tx, mut e) = asked();
        e.ground = Some(WHITE);
        send(&tx, "\x1b]11;#000000\x07");
        let from = Instant::now();
        assert!(matches!(
            e.next(Duration::from_secs(5)),
            Err(RecvTimeoutError::Timeout)
        ));
        assert!(from.elapsed() < Duration::from_secs(2));
        assert_eq!(e.ground, Some(Color::Rgb(0, 0, 0)));
    }

    #[test]
    fn what_the_writer_says_the_window_is_wins() {
        let mut w = Window::default();
        assert_eq!(w.ground(), theme::DARK, "dark until told otherwise");
        w.heard = Some(WHITE);
        assert_eq!(w.ground(), WHITE);
        w.said = settings::Window::Dark;
        assert_eq!(w.ground(), theme::DARK);
        w.heard = Some(Color::Rgb(20, 20, 60));
        assert_eq!(w.ground(), Color::Rgb(20, 20, 60), "its own shade of dark");
        w.said = settings::Window::Light;
        assert_eq!(w.ground(), theme::LIGHT);
    }

    #[test]
    fn the_environment_says_what_it_can() {
        let env = |pairs: &'static [(&str, &str)]| {
            move |k: &str| {
                let hit = pairs.iter().find(|(n, _)| *n == k)?;
                Some(hit.1.to_string())
            }
        };
        assert_eq!(guess(env(&[("COLORFGBG", "0;15")])), Some(theme::LIGHT));
        assert_eq!(
            guess(env(&[("COLORFGBG", "15;default;0")])),
            Some(theme::DARK)
        );
        assert_eq!(guess(env(&[("COLORFGBG", "15;default")])), None);
        assert_eq!(guess(env(&[])), None);
        assert!(!can_be_asked(env(&[("TERM", "linux")])));
        assert!(!can_be_asked(env(&[])));
        assert_eq!(
            can_be_asked(env(&[("TERM", "xterm-256color")])),
            !cfg!(windows)
        );
        assert!(few(env(&[("TERM_PROGRAM", "Apple_Terminal")])));
        assert!(!few(env(&[
            ("TERM_PROGRAM", "Apple_Terminal"),
            ("COLORTERM", "truecolor")
        ])));
        assert!(!few(env(&[("TERM", "xterm-256color")])));
    }
}
