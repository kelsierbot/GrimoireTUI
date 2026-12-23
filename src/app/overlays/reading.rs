//! Reading the scene aloud: the sentence being read is highlighted on the
//! page, and a line along the bottom says what the keys do. And choosing the
//! voice.

use super::*;
use crate::app::click::Hit;
use crate::voice::{self, Engine, Event};

impl App {
    /// Read the open scene aloud from the sentence the cursor is in.
    pub fn start_reading(&mut self) {
        if self.open.is_none() {
            self.msg = "open a scene to read it aloud".into();
            return;
        }
        let sentences = voice::sentences(&self.editor.lines, |link| {
            grimoire_core::codex::link_name(&self.project, link)
        });
        if sentences.is_empty() {
            self.msg = "there's nothing in this scene to read yet".into();
            return;
        }
        let here = (self.editor.cy, self.editor.cx);
        let from = sentences
            .iter()
            .position(|s| (s.line, s.end) > here)
            .unwrap_or(0);
        // Tests never make a sound.
        let engine = if self.background {
            match voice::choose(&Settings::load().voice) {
                Some(e) => e,
                None => {
                    self.msg = voice::how_to_get_one().into();
                    return;
                }
            }
        } else {
            Engine::Silent
        };
        let name = engine.name();
        let speed = Settings::load().voice_speed;
        let texts = sentences.iter().map(|s| s.text.clone()).collect();
        self.reading = Some(Reading {
            reader: voice::Reader::start(engine.clone(), texts, from, speed),
            sentences,
            at: from,
            voice: name.clone(),
            engine,
            speed,
        });
        self.focus = Focus::Editor;
        self.show_sentence(from);
        self.overlay = Overlay::Reading;
        self.msg = format!("reading aloud · {name}");
    }

    fn show_sentence(&mut self, i: usize) {
        if let Some(s) = self.reading.as_ref().and_then(|r| r.sentences.get(i)) {
            let (line, start, end) = (s.line, s.start, s.end);
            self.editor.select((line, start), (line, end));
        }
    }

    /// What the voice has been up to since the last look.
    pub fn tick_reading(&mut self) {
        let Some(r) = &mut self.reading else {
            return;
        };
        for event in r.reader.events() {
            match event {
                Event::Reading(i) => {
                    if let Some(r) = &mut self.reading {
                        r.at = i;
                    }
                    self.show_sentence(i);
                }
                Event::Done => {
                    self.stop_reading("that's the end of the scene");
                    return;
                }
                Event::Failed(why) => {
                    let retry = self
                        .reading
                        .as_ref()
                        .and_then(|r| r.sentences.get(r.at))
                        .map(|s| (s.line, s.start));
                    self.stop_reading(&format!("{why}. Choose Read aloud to retry this sentence."));
                    if let Some((line, column)) = retry {
                        self.editor.place(line, column);
                    }
                    return;
                }
            }
        }
        // Put away some other way (a book switched, say): stop.
        if !matches!(self.overlay, Overlay::Reading | Overlay::Help { .. }) {
            self.stop_reading("stopped reading");
        }
    }

    /// Stop, leaving the cursor at the end of the sentence it was on.
    pub fn stop_reading(&mut self, note: &str) {
        if self.reading.take().is_some() {
            self.editor.clear_selection();
            if self.overlay == Overlay::Reading {
                self.overlay = Overlay::None;
            }
            self.msg = note.to_string();
        }
    }

    pub(super) fn on_reading_key(&mut self, key: Key) {
        let Some(r) = &mut self.reading else {
            self.overlay = Overlay::None;
            return;
        };
        match key {
            Key::Char(' ') => {
                r.reader.pause_or_resume();
                self.msg = if r.reader.paused {
                    "paused · space goes on".into()
                } else {
                    format!("reading aloud · {}", r.voice)
                };
            }
            Key::Left | Key::Up => {
                let i = r.at.saturating_sub(1);
                r.reader.jump(i);
            }
            Key::Right | Key::Down => {
                let i = r.at + 1;
                r.reader.jump(i);
            }
            // Slower or faster, a tenth at a time. The voice starts the
            // sentence it's on again at the new pace, and the pace is kept
            // for next time.
            Key::Char('-' | '_' | '+' | '=') => {
                let (lo, hi) = grimoire_core::settings::VOICE_SPEEDS;
                let step = if matches!(key, Key::Char('-' | '_')) {
                    -0.1
                } else {
                    0.1
                };
                let speed = ((r.speed + step) * 10.0).round() / 10.0;
                let speed = speed.clamp(lo, hi);
                if speed != r.speed {
                    r.speed = speed;
                    let texts = r.sentences.iter().map(|s| s.text.clone()).collect();
                    let at = r.at.min(r.sentences.len().saturating_sub(1));
                    r.reader = voice::Reader::start(r.engine.clone(), texts, at, speed);
                    if self.background {
                        let mut s = Settings::load();
                        s.voice_speed = speed;
                        let _ = s.save();
                    }
                }
                self.msg = format!("reading aloud · {} · speed {speed:.1}×", r.voice);
            }
            _ => self.stop_reading("stopped reading"),
        }
    }

    pub fn open_voices(&mut self) {
        let list = if self.background {
            voice::available()
        } else {
            vec![Engine::Silent]
        };
        let chosen = if self.background {
            Settings::load().voice
        } else {
            String::new()
        };
        // The first row is "the most natural one here"; then each voice.
        let sel = list
            .iter()
            .position(|e| !chosen.is_empty() && e.key() == chosen)
            .map_or(0, |i| i + 1);
        self.overlay = Overlay::Voices { sel, list };
    }

    pub(super) fn on_voices_key(&mut self, key: Key) {
        let Overlay::Voices { sel, list } = &mut self.overlay else {
            return;
        };
        if list_nav(key, sel, list.len() + 1, RING) {
            return;
        }
        match key {
            Key::Enter | Key::Char(' ') => {
                let (key, name) = match list.get(sel.wrapping_sub(1)) {
                    Some(e) if *sel > 0 => (e.key(), e.name()),
                    _ => (String::new(), "the most natural voice here".to_string()),
                };
                if self.background {
                    Self::save_voice(key);
                }
                self.overlay = Overlay::None;
                self.msg = format!("Read aloud will use {name}");
            }
            Key::Esc => self.overlay = Overlay::None,
            _ => {}
        }
    }

    fn save_voice(key: String) {
        let mut s = Settings::load();
        s.voice = key;
        let _ = s.save();
    }
}

/// Along the bottom, in place of the numbers: which sentence is being read,
/// and the keys.
pub(super) fn draw_reading(f: &mut Frame, app: &App, area: Rect, t: &Theme) {
    let Some(r) = &app.reading else {
        return;
    };
    let y = area.bottom().saturating_sub(1);
    let row = Rect::new(area.x, y, area.width, 1);
    f.render_widget(Clear, row);
    let doing = if r.reader.paused {
        "paused"
    } else {
        "reading aloud"
    };
    let place = format!("sentence {} of {}", r.at + 1, r.sentences.len());
    let voice = format!("{} at {:.1}×", r.voice, r.speed);
    let keys = if r.reader.paused {
        "Space go on   ←→ sentence   +/- speed   Esc stop"
    } else {
        "Space pause   ←→ sentence   +/- speed   Esc stop"
    };
    crate::status::draw_row(f, app, row, &[doing, &place, &voice], keys, t);
}

pub(super) fn draw_voices(f: &mut Frame, app: &App, area: Rect, t: &Theme) {
    let Overlay::Voices { sel, list } = &app.overlay else {
        return;
    };
    let len = list.len() + 1;
    let body = kit::Sheet {
        title: "READING VOICE",
        says: if list.is_empty() {
            "There's no voice on this computer yet. F1 says how to get a good one, free."
        } else {
            "Who reads your scenes aloud."
        },
        foot: "↑↓ choose   Enter use it   Esc close",
        width: 64,
        rows: len as u16,
    }
    .open(f, app, area, t);
    kit::list(
        f,
        app,
        body,
        (*sel, len),
        Hit::Row,
        t,
        |i, on, room| match i.checked_sub(1).and_then(|i| list.get(i)) {
            Some(voice) => kit::row(on, &voice.name(), "", room, t),
            None => kit::row(on, "Automatic", "the most natural one here", room, t),
        },
    );
}
