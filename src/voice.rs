//! Reading a scene aloud, a sentence at a time, with the sentence being read
//! highlighted on the page. Hearing prose catches what the eye skips.
//!
//! The voice is whatever the computer has: Piper (natural, and offline) when
//! it's installed with a voice, otherwise the system's own — `say` on a Mac,
//! Speech Dispatcher or eSpeak on Linux, the Windows voice. Grimoire only
//! hands it text; nothing leaves the computer.

use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::Duration;

use grimoire_core::notes::MarkKind;
use grimoire_core::prose::without_links;

/// One sentence of the scene: where it sits in the editor (a line and a
/// char range in it), and the words that are said.
#[derive(Debug, Clone, PartialEq)]
pub struct Sentence {
    pub line: usize,
    pub start: usize,
    pub end: usize,
    pub text: String,
}

/// Words that end in a full stop without ending the sentence.
const ABBREVIATIONS: &[&str] = &[
    "mr", "mrs", "ms", "dr", "st", "mt", "jr", "sr", "prof", "vs", "etc", "e.g", "i.e",
];

/// The scene's sentences, in order. Notes (`%% … %%`) and Markdown's marks
/// aren't said, a `[[link]]` is said as its words (`name` knows what a link
/// to a file is called), and a sentence with nothing left to say is skipped.
pub fn sentences(lines: &[String], name: impl Fn(&str) -> String) -> Vec<Sentence> {
    let mut out = Vec::new();
    // Asked for the whole scene at once: a note can go on over the next line.
    let notes = grimoire_core::notes::line_spans(lines);
    for (line, (text, spans)) in lines.iter().zip(notes).enumerate() {
        let chars: Vec<char> = text.chars().collect();
        let notes: Vec<(usize, usize)> = spans
            .into_iter()
            .filter(|(_, _, kind)| *kind == MarkKind::Note)
            .map(|(a, b, _)| (a, b))
            .collect();
        let mut push = |start: usize, end: usize| {
            let quiet = |i: usize| notes.iter().any(|&(a, b)| (a..b).contains(&i));
            let raw: String = (start..end)
                .filter(|&i| !quiet(i))
                .map(|i| chars[i])
                .collect();
            let said = without_links(&raw, &name).replace(['*', '_', '#'], "");
            let said = said.split_whitespace().collect::<Vec<_>>().join(" ");
            if said.chars().any(char::is_alphanumeric) {
                let first = (start..end).find(|&i| !quiet(i) && !chars[i].is_whitespace());
                out.push(Sentence {
                    line,
                    start: first.unwrap_or(start),
                    end,
                    text: said,
                });
            }
        };
        // The sign before a quoted line is how it looks on the page.
        let sign = |c: &char| *c == '>' || c.is_whitespace();
        let mut start = match text.trim_start().starts_with('>') {
            true => chars.iter().take_while(|c| sign(c)).count(),
            false => 0,
        };
        let mut i = start;
        while i < chars.len() {
            // No sentence ends in a note or in a link.
            if let Some(&(_, b)) = notes.iter().find(|&&(a, b)| (a..b).contains(&i)) {
                i = b;
            } else if let Some(end) = link_end(&chars, i) {
                i = end;
            } else if let Some(end) = sentence_end(&chars, start, i) {
                push(start, end);
                start = end;
                i = end;
            } else {
                i += 1;
            }
        }
        push(start, chars.len());
    }
    out
}

/// Where the `[[link]]` that begins at `i` ends.
fn link_end(chars: &[char], i: usize) -> Option<usize> {
    let inside = chars[i..].strip_prefix(&['[', '['])?;
    let len = inside.windows(2).position(|w| w == [']', ']'])?;
    Some(i + 2 + len + 2)
}

/// Where the sentence from `start` ends, when the sign at `i` ends it: after
/// all its signs, and the quotes and brackets that close with it.
fn sentence_end(chars: &[char], start: usize, i: usize) -> Option<usize> {
    let sign = |c: &char| matches!(c, '.' | '!' | '?' | '…' | '।' | '؟' | '۔');
    // Pages in Chinese and Japanese have no spaces to wait for.
    let wide = |c: &char| matches!(c, '。' | '！' | '？' | '．' | '｡');
    let closing = |c: &char| {
        matches!(
            c,
            '"' | '\'' | '”' | '’' | '“' | '‘' | '»' | '«' | '›' | '‹' | ')' | ']' | '*' | '_'
        ) || matches!(c, '」' | '』' | '）' | '》' | '〉' | '】')
    };
    let c = chars[i];
    if !sign(&c) && !wide(&c) {
        return None;
    }
    let run = |from: usize, of: &dyn Fn(&char) -> bool| {
        from + chars[from..].iter().take_while(|c| of(c)).count()
    };
    let signs = run(i, &|c| sign(c) || wide(c));
    let end = run(signs, &closing);
    if end < chars.len() && !chars[end].is_whitespace() && !chars[i..signs].iter().any(wide) {
        return None;
    }
    // French has a space before the mark that closes: « Oui. »
    let gap = run(end, &|c| c.is_whitespace());
    if gap > end && matches!(chars.get(gap), Some('»' | '›')) {
        return Some(gap + 1);
    }
    if c != '.' {
        return Some(end);
    }
    let from = chars[start..i]
        .iter()
        .rposition(|c| c.is_whitespace())
        .map_or(start, |at| start + at + 1);
    let word: String = chars[from..i].iter().collect();
    let word = word.trim_start_matches(['"', '“', '„', '«', '(', '\'', '‘', '*', '_']);
    let small = word.to_lowercase();
    // `No. 7` is a number, and `No. Never.` is an answer.
    let number = small == "no" && chars.get(gap).is_some_and(char::is_ascii_digit);
    // The initials of J. R. Finch, but not the end of `It was I.`
    let initials = word != "I"
        && word
            .split('.')
            .all(|w| w.chars().count() == 1 && w.chars().all(char::is_uppercase));
    (!number && !initials && !ABBREVIATIONS.contains(&small.as_str())).then_some(end)
}

/// A voice to read with.
#[derive(Debug, Clone, PartialEq)]
pub enum Engine {
    /// Piper, with one of its voice models.
    Piper { program: PathBuf, model: PathBuf },
    /// macOS's own voice.
    Say,
    /// Linux's Speech Dispatcher (`spd-say`), with whatever voice it's set to.
    SpeechDispatcher,
    /// eSpeak NG.
    Espeak,
    /// The Windows voice, through PowerShell.
    Windows,
    /// Says nothing, and moves on only when told: for tests, which must
    /// never make a sound.
    Silent,
}

impl Engine {
    /// How the choice is kept in settings.toml.
    pub fn key(&self) -> String {
        match self {
            Engine::Piper { model, .. } => model.display().to_string(),
            Engine::Say => "say".into(),
            Engine::SpeechDispatcher => "spd-say".into(),
            Engine::Espeak => "espeak-ng".into(),
            Engine::Windows => "windows".into(),
            Engine::Silent => "silent".into(),
        }
    }

    pub fn name(&self) -> String {
        match self {
            Engine::Piper { model, .. } => {
                // "en_US-lessac-high" is "Lessac (Piper, high quality)".
                let stem = model
                    .file_stem()
                    .map(|s| s.to_string_lossy().to_string())
                    .unwrap_or_default();
                let mut bits = stem.split('-');
                let _lang = bits.next();
                let who = bits.next().unwrap_or(&stem);
                let quality = bits.next().unwrap_or("");
                let who = who
                    .split('_')
                    .map(|w| {
                        let mut c = w.chars();
                        c.next()
                            .map(|f| f.to_uppercase().collect::<String>() + c.as_str())
                            .unwrap_or_default()
                    })
                    .collect::<Vec<_>>()
                    .join(" ");
                if quality.is_empty() {
                    format!("{who} (Piper)")
                } else {
                    format!("{who} (Piper, {quality} quality)")
                }
            }
            Engine::Say => "The Mac's voice".into(),
            Engine::SpeechDispatcher => "Speech Dispatcher".into(),
            Engine::Espeak => "eSpeak".into(),
            Engine::Windows => "The Windows voice".into(),
            Engine::Silent => "Silent".into(),
        }
    }
}

/// A program on the PATH, or in the usual place `pipx` and `pip --user` put
/// them.
fn program(name: &str) -> Option<PathBuf> {
    let exe = if cfg!(windows) {
        format!("{name}.exe")
    } else {
        name.to_string()
    };
    let path = std::env::var_os("PATH").unwrap_or_default();
    std::env::split_paths(&path)
        .chain([grimoire_core::paths::home().join(".local").join("bin")])
        .map(|d| d.join(&exe))
        .find(|p| p.is_file())
}

/// Piper voice models: an `.onnx` with its `.onnx.json` beside it, in the
/// places voices are usually downloaded to.
fn piper_voices() -> Vec<PathBuf> {
    let home = grimoire_core::paths::home();
    let roots = [
        grimoire_core::paths::data_dir().join("voices"),
        home.join(".local/share/piper-voices"),
        home.join(".local/share/piper"),
        home.join("piper-voices"),
        home.join("Models"),
        home.join("models"),
    ];
    let mut out = Vec::new();
    fn walk(dir: &Path, depth: usize, out: &mut Vec<PathBuf>) {
        let Ok(rd) = std::fs::read_dir(dir) else {
            return;
        };
        for e in rd.flatten() {
            let p = e.path();
            if p.is_dir() && depth > 0 {
                walk(&p, depth - 1, out);
            } else if p.extension().is_some_and(|x| x == "onnx") {
                let config = p.with_extension("onnx.json");
                // A Piper voice's config names its phonemes; other models don't.
                if std::fs::read_to_string(&config).is_ok_and(|c| c.contains("\"espeak\"")) {
                    out.push(p);
                }
            }
        }
    }
    for r in roots {
        walk(&r, 3, &mut out);
    }
    out.sort();
    out.dedup();
    out
}

/// Every voice this computer has, the most natural first.
pub fn available() -> Vec<Engine> {
    let mut out = Vec::new();
    if let Some(piper) = program("piper") {
        for model in piper_voices() {
            out.push(Engine::Piper {
                program: piper.clone(),
                model,
            });
        }
    }
    if cfg!(target_os = "macos") {
        out.push(Engine::Say);
    }
    if cfg!(windows) {
        out.push(Engine::Windows);
    }
    if cfg!(all(unix, not(target_os = "macos"))) {
        if program("spd-say").is_some() {
            out.push(Engine::SpeechDispatcher);
        }
        if program("espeak-ng").is_some() {
            out.push(Engine::Espeak);
        }
    }
    out
}

/// The voice to read with: the one chosen in Settings if it's still here,
/// otherwise the most natural one available.
pub fn choose(setting: &str) -> Option<Engine> {
    let all = available();
    all.iter()
        .find(|e| !setting.is_empty() && e.key() == setting)
        .or(all.first())
        .cloned()
}

/// What to do when there's no voice at all.
pub fn how_to_get_one() -> &'static str {
    if cfg!(target_os = "macos") || cfg!(windows) {
        "no voice to read with was found"
    } else {
        "no voice to read with yet · install espeak-ng, or Piper for a natural one (Help › Revision)"
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Event {
    /// Sentence `i` has started.
    Reading(usize),
    /// The last sentence is done.
    Done,
    Failed(String),
}

enum Cmd {
    Pause,
    Resume,
    Jump(usize),
    Stop,
}

/// A reading in progress, on a thread of its own. Dropping it stops it.
pub struct Reader {
    tx: Sender<Cmd>,
    rx: Receiver<Event>,
    pub paused: bool,
    worker: Option<std::thread::JoinHandle<()>>,
}

impl Reader {
    /// `speed` is how fast to read: 1.0 is the voice's own pace.
    pub fn start(engine: Engine, texts: Vec<String>, from: usize, speed: f32) -> Reader {
        let (tx, cmds) = mpsc::channel();
        let (events, rx) = mpsc::channel();
        let worker = std::thread::spawn(move || {
            let result = match engine {
                Engine::Silent => silent(&texts, from, &cmds, &events),
                Engine::Piper { program, model } => {
                    piper(&program, &model, &texts, from, speed, &cmds, &events)
                }
                Engine::Windows => windows(&texts, from, speed, &cmds, &events),
                other => one_at_a_time(&other, &texts, from, speed, &cmds, &events),
            };
            if let Err(e) = result {
                let _ = events.send(Event::Failed(e));
            }
        });
        Reader {
            tx,
            rx,
            paused: false,
            worker: Some(worker),
        }
    }

    pub fn pause_or_resume(&mut self) {
        self.paused = !self.paused;
        let _ = self
            .tx
            .send(if self.paused { Cmd::Pause } else { Cmd::Resume });
    }

    pub fn jump(&mut self, i: usize) {
        let _ = self.tx.send(Cmd::Jump(i));
    }

    pub fn events(&self) -> Vec<Event> {
        self.rx.try_iter().collect()
    }
}

impl Drop for Reader {
    /// Stops the voice and gives it a moment to hush and clear its files
    /// away, so quitting mid-sentence leaves nothing talking and no audio of
    /// the book in the temp folder. Never waits long: a voice that won't
    /// answer mustn't hold up closing.
    fn drop(&mut self) {
        let _ = self.tx.send(Cmd::Stop);
        if let Some(worker) = self.worker.take() {
            let until = std::time::Instant::now() + Duration::from_millis(600);
            while !worker.is_finished() && std::time::Instant::now() < until {
                std::thread::sleep(Duration::from_millis(5));
            }
            if worker.is_finished() {
                let _ = worker.join();
            }
        }
    }
}

const POLL: Duration = Duration::from_millis(25);

fn silent(
    texts: &[String],
    from: usize,
    cmds: &Receiver<Cmd>,
    events: &Sender<Event>,
) -> Result<(), String> {
    let _ = events.send(Event::Reading(from));
    while let Ok(cmd) = cmds.recv() {
        match cmd {
            Cmd::Jump(j) if j < texts.len() => {
                let _ = events.send(Event::Reading(j));
            }
            Cmd::Jump(_) => {
                let _ = events.send(Event::Done);
                return Ok(());
            }
            Cmd::Stop => return Ok(()),
            Cmd::Pause | Cmd::Resume => {}
        }
    }
    Ok(())
}

/// Voices that say one thing and exit: a process per sentence, the text on
/// its standard input.
fn one_at_a_time(
    engine: &Engine,
    texts: &[String],
    from: usize,
    speed: f32,
    cmds: &Receiver<Cmd>,
    events: &Sender<Event>,
) -> Result<(), String> {
    let spawn = |text: &str| -> Result<Child, String> {
        let mut c = match engine {
            // Each voice counts its pace its own way: words a minute for
            // `say` and espeak-ng, -100 to 100 for Speech Dispatcher.
            Engine::Say => {
                let mut c = Command::new("say");
                c.args(["-r", &format!("{:.0}", 175.0 * speed)]);
                c
            }
            Engine::SpeechDispatcher => {
                let mut c = Command::new("spd-say");
                c.args(["-w", "-e"]);
                c.args([
                    "-r",
                    &format!("{:.0}", ((speed - 1.0) * 100.0).clamp(-100.0, 100.0)),
                ]);
                c
            }
            _ => {
                let mut c = Command::new("espeak-ng");
                c.arg("--stdin");
                c.args(["-s", &format!("{:.0}", 175.0 * speed)]);
                c
            }
        };
        let mut child = c
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| format!("couldn't start the voice ({e})"))?;
        if let Some(mut input) = child.stdin.take() {
            let _ = writeln!(input, "{text}");
        }
        Ok(child)
    };
    // Speech Dispatcher keeps talking after its client is gone.
    let hushed = || {
        if *engine == Engine::SpeechDispatcher {
            let _ = Command::new("spd-say")
                .arg("-C")
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status();
        }
    };
    each_in_turn(texts, from, cmds, events, spawn, hushed)
}

/// Say `texts` from the one at `from`, each with a program that `spawn`
/// starts. `hushed` is called when one was stopped in the middle.
fn each_in_turn(
    texts: &[String],
    from: usize,
    cmds: &Receiver<Cmd>,
    events: &Sender<Event>,
    spawn: impl Fn(&str) -> Result<Child, String>,
    hushed: impl Fn(),
) -> Result<(), String> {
    let hush = |child: &mut Option<Child>| {
        if let Some(mut c) = child.take() {
            let _ = c.kill();
            let _ = c.wait();
            hushed();
        }
    };
    let (mut i, mut paused, mut child): (usize, bool, Option<Child>) = (from, false, None);
    loop {
        while let Ok(cmd) = cmds.try_recv() {
            match cmd {
                // Paused mid-sentence, it starts that sentence again.
                Cmd::Pause => {
                    hush(&mut child);
                    paused = true;
                }
                Cmd::Resume => paused = false,
                Cmd::Jump(j) => {
                    hush(&mut child);
                    i = j;
                    if paused && j < texts.len() {
                        let _ = events.send(Event::Reading(j));
                    }
                }
                Cmd::Stop => {
                    hush(&mut child);
                    return Ok(());
                }
            }
        }
        if !paused && child.is_none() {
            if i >= texts.len() {
                let _ = events.send(Event::Done);
                return Ok(());
            }
            let _ = events.send(Event::Reading(i));
            child = Some(spawn(&texts[i])?);
        }
        if let Some(c) = &mut child
            && let Some(end) = c.try_wait().ok().flatten()
        {
            // Said nothing: the next one would say nothing too, and the marks
            // would race to the end of the scene.
            if !end.success() {
                return Err(format!("the voice stopped ({end})"));
            }
            child = None;
            i += 1;
        }
        std::thread::sleep(POLL);
    }
}

/// The Windows voice, kept open in one PowerShell: it says each line it's
/// given and answers `done`.
fn windows(
    texts: &[String],
    from: usize,
    speed: f32,
    cmds: &Receiver<Cmd>,
    events: &Sender<Event>,
) -> Result<(), String> {
    // The Windows voice counts its pace from -10 to 10, 0 being its own.
    let rate = ((speed - 1.0) * 10.0).round().clamp(-10.0, 10.0) as i32;
    let script = format!(
        "Add-Type -AssemblyName System.Speech; \
        $s = New-Object System.Speech.Synthesis.SpeechSynthesizer; $s.Rate = {rate}; {LOOP}"
    );
    // Read as UTF-8: the console's own way of reading is an old code page,
    // where every curly apostrophe is three other signs.
    const LOOP: &str = "\
        $page = New-Object System.IO.StreamReader([Console]::OpenStandardInput(), [System.Text.Encoding]::UTF8); \
        while ($null -ne ($l = $page.ReadLine())) { $s.Speak($l); [Console]::Out.WriteLine('done'); [Console]::Out.Flush() }";
    struct Voice {
        child: Child,
        input: ChildStdin,
        done: Receiver<()>,
    }
    impl Drop for Voice {
        fn drop(&mut self) {
            let _ = self.child.kill();
            let _ = self.child.wait();
        }
    }
    let open = || -> Result<Voice, String> {
        let mut child = Command::new("powershell")
            .args(["-NoProfile", "-NonInteractive", "-Command", &script])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| format!("couldn't start the Windows voice ({e})"))?;
        let input = child.stdin.take().ok_or("no input to the voice")?;
        let output = child.stdout.take().ok_or("no answer from the voice")?;
        let (tx, done) = mpsc::channel();
        std::thread::spawn(move || {
            for line in std::io::BufReader::new(output).lines() {
                if line.is_err() || tx.send(()).is_err() {
                    break;
                }
            }
        });
        Ok(Voice { child, input, done })
    };
    let (mut i, mut paused, mut speaking) = (from, false, false);
    let mut voice: Option<Voice> = None;
    loop {
        while let Ok(cmd) = cmds.try_recv() {
            match cmd {
                Cmd::Pause => {
                    voice.take();
                    speaking = false;
                    paused = true;
                }
                Cmd::Resume => paused = false,
                Cmd::Jump(j) => {
                    voice.take();
                    speaking = false;
                    i = j;
                    if paused && j < texts.len() {
                        let _ = events.send(Event::Reading(j));
                    }
                }
                Cmd::Stop => {
                    voice.take();
                    return Ok(());
                }
            }
        }
        if speaking
            && let Some(v) = voice.as_mut()
            && sentence_finished(&v.done, &mut v.child)?
        {
            speaking = false;
            i += 1;
        }
        if !paused && !speaking {
            if i >= texts.len() {
                voice.take();
                let _ = events.send(Event::Done);
                return Ok(());
            }
            if voice.is_none() {
                voice = Some(open()?);
            }
            let v = voice.as_mut().expect("just opened");
            // One line each: the voice reads to the end of the line.
            writeln!(v.input, "{}", texts[i].replace(['\r', '\n'], " "))
                .and_then(|()| v.input.flush())
                .map_err(|e| format!("the voice stopped ({e})"))?;
            let _ = events.send(Event::Reading(i));
            speaking = true;
        }
        std::thread::sleep(POLL);
    }
}

fn sentence_finished(done: &Receiver<()>, child: &mut Child) -> Result<bool, String> {
    match done.try_recv() {
        Ok(()) => Ok(true),
        Err(mpsc::TryRecvError::Empty) => Ok(false),
        Err(mpsc::TryRecvError::Disconnected) => {
            let status = child
                .try_wait()
                .map_err(|e| e.to_string())?
                .map(|s| s.to_string())
                .unwrap_or_else(|| "output closed".into());
            Err(format!("The Windows voice stopped ({status})"))
        }
    }
}

#[cfg(all(test, unix))]
#[test]
fn closed_voice_pipe_reports_the_process_exit() {
    let (tx, rx) = mpsc::channel();
    drop(tx);
    let mut child = Command::new("sh").args(["-c", "exit 7"]).spawn().unwrap();
    child.wait().unwrap();
    assert!(
        sentence_finished(&rx, &mut child)
            .unwrap_err()
            .contains('7')
    );
}

#[cfg(all(test, unix))]
#[test]
fn a_voice_that_fails_says_so_and_does_not_race_through_the_scene() {
    let texts: Vec<String> = ["One.", "Two.", "Three."].map(String::from).to_vec();
    let (_tx, cmds) = mpsc::channel();
    let (events, rx) = mpsc::channel();
    let broken = |_: &str| {
        Command::new("sh")
            .args(["-c", "exit 3"])
            .spawn()
            .map_err(|e| e.to_string())
    };
    let end = each_in_turn(&texts, 0, &cmds, &events, broken, || {});
    assert_eq!(rx.try_iter().collect::<Vec<_>>(), [Event::Reading(0)]);
    assert!(end.unwrap_err().contains("exit status: 3"));
}

/// A window that was closed, or a crash, mid-sentence leaves that reading's
/// audio behind. Anything of ours over half a day old goes.
#[cfg(feature = "audio")]
fn sweep_stale_voice_dirs() {
    let old = Duration::from_secs(12 * 60 * 60);
    for entry in std::fs::read_dir(std::env::temp_dir())
        .into_iter()
        .flatten()
        .flatten()
    {
        let ours = entry
            .file_name()
            .to_str()
            .is_some_and(|n| n.starts_with("grimoire-voice-"));
        let stale = entry
            .metadata()
            .and_then(|m| m.modified())
            .ok()
            .and_then(|at| at.elapsed().ok())
            .is_some_and(|age| age > old);
        if ours && stale && entry.path().is_dir() {
            let _ = std::fs::remove_dir_all(entry.path());
        }
    }
}

/// A new folder that only this person can look into: the scene, read aloud,
/// is in it for a while.
#[cfg(feature = "audio")]
fn private_dir(dir: &Path) -> std::io::Result<()> {
    #[allow(unused_mut, reason = "changed on Unix only")]
    let mut make = std::fs::DirBuilder::new();
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut make, 0o700);
    make.create(dir)
}

/// Piper, kept running with the voice loaded, writes each line it's given
/// to a WAV file of its own in a folder; Grimoire plays them in order. After
/// each sentence it's also given a word to say that's never played: its file
/// appearing means the sentence's is finished.
#[cfg(feature = "audio")]
fn piper(
    program: &Path,
    model: &Path,
    texts: &[String],
    from: usize,
    speed: f32,
    cmds: &Receiver<Cmd>,
    events: &Sender<Event>,
) -> Result<(), String> {
    // The speakers first: with none (a remote shell, say) nothing has been
    // started yet that would need stopping.
    let device = rodio::DeviceSinkBuilder::open_default_sink()
        .map_err(|e| format!("no audio output available ({e})"))?;
    let player = rodio::Player::connect_new(device.mixer());
    sweep_stale_voice_dirs();
    let dir = std::env::temp_dir().join(format!(
        "grimoire-voice-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos())
    ));
    private_dir(&dir).map_err(|e| format!("couldn't make room for the voice ({e})"))?;
    let mut child = match Command::new(program)
        .arg("-m")
        .arg(model)
        .arg("-d")
        .arg(&dir)
        // Piper stretches each sound: under 1 is quicker, over 1 slower.
        .arg("--length-scale")
        .arg(format!("{:.2}", 1.0 / speed.clamp(0.5, 2.0)))
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
    {
        Ok(child) => child,
        Err(e) => {
            let _ = std::fs::remove_dir_all(&dir);
            return Err(format!("couldn't start Piper ({e})"));
        }
    };
    let Some(mut input) = child.stdin.take() else {
        let _ = child.kill();
        let _ = child.wait();
        let _ = std::fs::remove_dir_all(&dir);
        return Err("no input to Piper".to_string());
    };

    let files = |dir: &Path| -> Vec<PathBuf> {
        let mut v: Vec<(u128, PathBuf)> = std::fs::read_dir(dir)
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|e| {
                let p = e.path();
                let n = p.file_stem()?.to_str()?.parse::<u128>().ok()?;
                (p.extension()? == "wav").then_some((n, p))
            })
            .collect();
        v.sort();
        v.into_iter().map(|(_, p)| p).collect()
    };

    let result = (|| {
        let mut sent: Vec<usize> = Vec::new();
        let (mut i, mut paused) = (from, false);
        let mut playing: Option<usize> = None;
        loop {
            while let Ok(cmd) = cmds.try_recv() {
                match cmd {
                    Cmd::Pause => {
                        player.pause();
                        paused = true;
                    }
                    Cmd::Resume => {
                        player.play();
                        paused = false;
                    }
                    Cmd::Jump(j) => {
                        player.clear();
                        playing = None;
                        i = j;
                        if paused && j < texts.len() {
                            let _ = events.send(Event::Reading(j));
                        }
                    }
                    Cmd::Stop => return Ok(()),
                }
            }
            // Keep the voice a couple of sentences ahead of what's heard.
            for (k, text) in texts.iter().enumerate().skip(i).take(3) {
                if !sent.contains(&k) {
                    writeln!(input, "{}\na", text.replace(['\r', '\n'], " "))
                        .and_then(|()| input.flush())
                        .map_err(|e| format!("Piper stopped ({e})"))?;
                    sent.push(k);
                }
            }
            if child.try_wait().ok().flatten().is_some() {
                return Err("Piper stopped: is the voice file whole?".to_string());
            }
            if playing.is_some() && player.empty() {
                playing = None;
                i += 1;
            }
            if playing.is_none() && i >= texts.len() {
                let _ = events.send(Event::Done);
                return Ok(());
            }
            if playing.is_none() && !paused {
                let pair = sent.iter().position(|&k| k == i).unwrap_or(usize::MAX);
                let made = files(&dir);
                if let (Some(wav), Some(_after)) = (made.get(2 * pair), made.get(2 * pair + 1)) {
                    let file = std::fs::File::open(wav).map_err(|e| e.to_string())?;
                    let sound = rodio::Decoder::new(std::io::BufReader::new(file))
                        .map_err(|e| format!("couldn't play the voice ({e})"))?;
                    player.append(sound);
                    player.play();
                    playing = Some(i);
                    let _ = events.send(Event::Reading(i));
                }
            }
            std::thread::sleep(POLL);
        }
    })();
    let _ = child.kill();
    let _ = child.wait();
    let _ = std::fs::remove_dir_all(&dir);
    result
}

#[cfg(not(feature = "audio"))]
fn piper(
    _program: &Path,
    _model: &Path,
    _texts: &[String],
    _from: usize,
    _speed: f32,
    _cmds: &Receiver<Cmd>,
    _events: &Sender<Event>,
) -> Result<(), String> {
    Err("this build has no audio, so Piper can't be heard".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn said(lines: &[&str]) -> Vec<String> {
        let lines: Vec<String> = lines.iter().map(|s| s.to_string()).collect();
        let name = |file: &str| file.replace("characters/01-old-tom", "Old Tom");
        sentences(&lines, name)
            .into_iter()
            .map(|s| s.text)
            .collect()
    }

    #[test]
    fn prose_splits_into_sentences_quotes_and_all() {
        assert_eq!(
            said(&[
                "The rain had stopped. \"You're early,\" said a voice. Mr. Oren waited!",
                "",
                "Was it *really* nine? %% check the time %% It was…",
            ]),
            [
                "The rain had stopped.",
                "\"You're early,\" said a voice.",
                "Mr. Oren waited!",
                "Was it really nine?",
                "It was…",
            ]
        );
    }

    #[test]
    fn a_sentence_knows_where_it_is_on_the_page() {
        let lines = vec!["One. Two three.".to_string()];
        let s = sentences(&lines, str::to_string);
        assert_eq!((s[1].line, s[1].start, s[1].end), (0, 5, 15));
        assert_eq!(&lines[0][5..15], "Two three.");
        let lines = vec!["One. %% Why? %%  Two. ".to_string()];
        let s = sentences(&lines, str::to_string);
        assert_eq!(s.len(), 2);
        assert_eq!(&lines[0][s[1].start..s[1].end], "Two.");
    }

    #[test]
    fn the_sign_before_a_quoted_line_is_not_said_or_marked() {
        let lines = [
            "> Dear Mara, come home. Bring the key.",
            ">",
            "> > She waited.",
        ];
        let lines = lines.map(String::from);
        let said = sentences(&lines, str::to_string);
        let page: Vec<_> = said
            .iter()
            .map(|s| &lines[s.line][s.start..s.end])
            .collect();
        let words: Vec<_> = said.iter().map(|s| s.text.as_str()).collect();
        let want = ["Dear Mara, come home.", "Bring the key.", "She waited."];
        assert_eq!((page, words), (want.to_vec(), want.to_vec()));
    }

    #[test]
    fn a_note_on_its_own_is_never_said() {
        assert_eq!(
            said(&["%% fix this later %%", "Then she left."]),
            ["Then she left."]
        );
    }

    #[test]
    fn the_end_of_a_note_is_not_read_aloud() {
        assert_eq!(
            said(&["He sat. %% Check this. Was it nine? %% She left."]),
            ["He sat.", "She left."]
        );
        assert_eq!(
            said(&["One. %% A note", "over two lines. Yes. %% Two.", "Three."]),
            ["One.", "Two.", "Three."]
        );
    }

    #[test]
    fn a_link_is_read_as_its_words() {
        assert_eq!(
            said(&[
                "Then [[Mara]] saw [[characters/02-finch|Vess]]. [[St. Anne. The wall|It]] fell.",
                "He met [[characters/01-old-tom]] there."
            ]),
            ["Then Mara saw Vess.", "It fell.", "He met Old Tom there."]
        );
    }

    #[test]
    fn a_page_without_spaces_is_not_one_sentence() {
        assert_eq!(
            said(&["雨が止んだ。「早いね。」と声がした。本当に？"]),
            ["雨が止んだ。", "「早いね。」", "と声がした。", "本当に？"]
        );
        assert_eq!(said(&["वह गया। वह आया।"]), ["वह गया।", "वह आया।"]);
        assert_eq!(said(&["„Ja.“ Sie ging."]), ["„Ja.“", "Sie ging."]);
        assert_eq!(
            said(&["« Oui. » Elle sortit."]),
            ["« Oui. »", "Elle sortit."]
        );
    }

    #[test]
    fn a_full_stop_is_not_always_an_end() {
        assert_eq!(
            said(&["Was it J. R. Finch, of No. 7? \"No. It was I.\" E.L. Marsh left."]),
            [
                "Was it J. R. Finch, of No. 7?",
                "\"No.",
                "It was I.\"",
                "E.L. Marsh left."
            ]
        );
    }

    #[test]
    fn voices_are_named_for_people() {
        let e = Engine::Piper {
            program: "piper".into(),
            model: "/v/en_US-lessac-high.onnx".into(),
        };
        assert_eq!(e.name(), "Lessac (Piper, high quality)");
        assert_eq!(e.key(), "/v/en_US-lessac-high.onnx");
    }
}

/// Piper end to end, with sound going nowhere:
///
///     ALSA_CONFIG_PATH=<a config whose default PCM is `type null`> \
///     GRIMOIRE_VOICE_TEST=/path/to/en_US-voice.onnx \
///     cargo test --bin grimoire piper_reads -- --ignored
#[cfg(all(test, feature = "audio"))]
#[test]
#[ignore]
fn piper_reads_every_sentence_in_order() {
    let Ok(model) = std::env::var("GRIMOIRE_VOICE_TEST") else {
        return;
    };
    assert!(
        std::env::var("ALSA_CONFIG_PATH").is_ok(),
        "only with the null ALSA config: this must never reach real speakers"
    );
    let program = program("piper").expect("piper on the PATH");
    let texts: Vec<String> = ["The rain had stopped.", "Oren was late.", "She waited."]
        .iter()
        .map(|s| s.to_string())
        .collect();
    let r = Reader::start(
        Engine::Piper {
            program,
            model: model.into(),
        },
        texts,
        0,
        1.0,
    );
    let mut seen = Vec::new();
    let give_up = std::time::Instant::now() + Duration::from_secs(60);
    while std::time::Instant::now() < give_up {
        for e in r.events() {
            seen.push(e.clone());
            if matches!(e, Event::Done | Event::Failed(_)) {
                assert_eq!(
                    seen,
                    [
                        Event::Reading(0),
                        Event::Reading(1),
                        Event::Reading(2),
                        Event::Done
                    ]
                );
                return;
            }
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    panic!("no end: {seen:?}");
}
