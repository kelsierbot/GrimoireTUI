//! About Grimoire: which version this is, and who made it — with a way to
//! the studio's site.

use super::kit::Sheet;
use super::*;
use crate::app::click::Hit;
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

/// The studio that makes Grimoire, and where to find it.
pub(crate) const STUDIO: &str = "Catfinity Studios";
pub(crate) const STUDIO_URL: &str = "https://catfinity.com";
/// The studio's game, and its page: everyone who opens About meets it.
pub(crate) const GAME_URL: &str = "https://catfinity.com/catfinity/";
/// Where a donation goes.
pub(crate) const KOFI_URL: &str = "https://ko-fi.com/F2F21E0DK0";
const SITE: &str = "grimoiretui.com";
const SOURCE: &str = "github.com/kelsierbot/GrimoireTUI";

impl App {
    pub(crate) fn open_about(&mut self) {
        self.overlay = Overlay::About;
    }

    pub(super) fn on_about_key(&mut self, key: Key) {
        match key {
            Key::Enter | Key::Char('o') => self.open_studio_site(),
            Key::Char('c') => self.open_game(),
            Key::Char('d') => self.overlay = Overlay::Donate,
            Key::Char('l') => self.open_help(Some("license")),
            Key::Esc | Key::Char('q') => self.overlay = Overlay::None,
            _ => {}
        }
    }

    pub(super) fn on_donate_key(&mut self, key: Key) {
        match key {
            Key::Enter | Key::Char('o') => self.open_kofi(),
            Key::Esc | Key::Char('q') => self.overlay = Overlay::None,
            _ => {}
        }
    }

    /// The Ko-fi page, in the browser.
    pub(crate) fn open_kofi(&mut self) {
        self.open_external(KOFI_URL, "opening Ko-fi, thank you");
    }

    pub(crate) fn open_game(&mut self) {
        self.open_external(GAME_URL, "opening Catfinity, the idle cat RPG");
    }

    pub(crate) fn open_studio_site(&mut self) {
        self.open_external(STUDIO_URL, "opening the Catfinity website");
    }

    pub(super) fn open_external(&mut self, target: &str, message: &str) {
        self.last_opened = Some(target.to_owned());
        self.msg = message.to_owned();
        if cfg!(test) {
            return;
        }
        let mut cmd = if cfg!(target_os = "macos") {
            std::process::Command::new("open")
        } else if cfg!(windows) {
            let mut cmd = std::process::Command::new("powershell");
            cmd.args([
                "-NoProfile",
                "-NonInteractive",
                "-Command",
                "$ErrorActionPreference='Stop'; Start-Process -FilePath $env:GRIMOIRE_OPEN_TARGET",
            ]);
            cmd.env("GRIMOIRE_OPEN_TARGET", target);
            cmd
        } else {
            std::process::Command::new("xdg-open")
        };
        if !cfg!(windows) {
            cmd.arg(target);
        }
        self.openers.push(wait_for_opener(cmd, target.to_owned()));
    }

    pub(crate) fn tick_openers(&mut self) {
        self.openers.retain(|rx| match rx.try_recv() {
            Ok(Err(why)) => {
                self.msg = why;
                false
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => true,
            _ => false,
        });
    }
}

fn wait_for_opener(
    mut cmd: std::process::Command,
    target: String,
) -> std::sync::mpsc::Receiver<Result<(), String>> {
    use std::process::Stdio;
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let result = cmd
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .map_err(|e| e.to_string())
            .and_then(|status| {
                if status.success() {
                    Ok(())
                } else {
                    Err(status.to_string())
                }
            });
        let _ = tx.send(result.map_err(|why| format!("Couldn't open {target}: {why}")));
    });
    rx
}

#[cfg(all(test, unix))]
mod opener_tests {
    #[test]
    fn unsuccessful_launcher_is_reaped_and_reported() {
        let mut cmd = std::process::Command::new("sh");
        cmd.args(["-c", "exit 7"]);
        let error = super::wait_for_opener(cmd, "book folder".into())
            .recv()
            .unwrap()
            .unwrap_err();
        assert!(error.contains("book folder") && error.contains('7'));
    }
}

/// One line in the middle of a box's body, on row `y` of it.
fn centred_line(f: &mut Frame, body: Rect, y: u16, words: &str, style: Style) -> Rect {
    if y >= body.height {
        return Rect::default();
    }
    let w = (crate::text::width(words) as u16).min(body.width);
    let at = Rect::new(body.x + (body.width - w) / 2, body.y + y, w, 1);
    f.render_widget(Span::styled(words.to_string(), style), at);
    at
}

pub(super) fn draw_about(f: &mut Frame, app: &App, area: Rect, t: &Theme) {
    let dim = Style::default().fg(t.dim);
    let text = Style::default().fg(t.text);
    let accent = Style::default().fg(t.accent);
    let bold = accent.add_modifier(Modifier::BOLD);
    let link = accent.add_modifier(Modifier::UNDERLINED);
    let press = |c| Some(Hit::Key(KeyEvent::new(c, KeyModifiers::NONE)));
    let version = format!("version {}", env!("CARGO_PKG_VERSION"));
    let studio = format!("↗ {}", STUDIO_URL.trim_start_matches("https://"));
    let lines: [(&str, Style, Option<Hit>); 16] = [
        ("G R I M O I R E", bold, None),
        ("a terminal writing desk for novels", dim, None),
        (&version, text, None),
        ("", dim, None),
        ("Made by", dim, None),
        (STUDIO, text.add_modifier(Modifier::BOLD), None),
        (&studio, link, press(KeyCode::Enter)),
        ("makers of Catfinity, an idle cat RPG", dim, None),
        (
            "↗ play Catfinity on iPhone & Android",
            link,
            press(KeyCode::Char('c')),
        ),
        ("", dim, None),
        (SITE, dim, None),
        (SOURCE, dim, None),
        ("", dim, None),
        ("MIT License: free for commercial use,", dim, None),
        ("with credit. Donations welcome, never needed.", dim, None),
        ("", dim, None),
    ];
    // The spellbook heads it when there's room.
    let art = crate::ui::BOOK_ART.len() as u16 + 1;
    let art_h = if area.height >= lines.len() as u16 + art + 6 {
        art
    } else {
        0
    };
    let body = Sheet {
        title: "ABOUT",
        foot: "Enter the studio  c Catfinity  d donate  l license  Esc close",
        width: 66,
        rows: lines.len() as u16 - 1 + art_h,
        ..Sheet::default()
    }
    .open(f, app, area, t);
    if art_h > 0 {
        let at = Rect::new(body.x, body.y, body.width, art - 1).intersection(body);
        crate::ui::draw_book_art(f, at, t, app.frame);
    }
    for (i, (words, style, hit)) in lines.into_iter().enumerate() {
        let at = centred_line(f, body, art_h + i as u16, words, style);
        if let Some(hit) = hit {
            app.lands(at, hit);
        }
    }
}

pub(super) fn draw_donate(f: &mut Frame, app: &App, area: Rect, t: &Theme) {
    let dim = Style::default().fg(t.dim);
    let text = Style::default().fg(t.text);
    let accent = Style::default().fg(t.accent);
    let body = Sheet {
        title: "DONATE",
        foot: "Enter open Ko-fi  Esc close",
        width: 54,
        rows: 9,
        ..Sheet::default()
    }
    .open(f, app, area, t);
    let bold = accent.add_modifier(Modifier::BOLD);
    centred_line(f, body, 0, "♥  Support Grimoire", bold);
    let says = [
        "Grimoire is free, and a donation is never",
        "required. But it is appreciated: it goes",
        "toward Grimoire's development.",
    ];
    for (i, words) in says.into_iter().enumerate() {
        centred_line(f, body, 2 + i as u16, words, text);
    }
    let link = accent.add_modifier(Modifier::UNDERLINED);
    let at = centred_line(f, body, 6, "↗ ko-fi.com/F2F21E0DK0", link);
    app.lands(
        at,
        Hit::Key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE)),
    );
    centred_line(f, body, 8, "Thank you for writing with it.", dim);
}
