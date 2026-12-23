//! Where things live on disk, for the parts of Grimoire that have no terminal.
//!
//! Split out of `main.rs` when the core became its own crate, so the library
//! and every front end that uses it agree on one answer.

use std::path::PathBuf;

/// The user's home folder. `$HOME` on macOS and Linux; on Windows, where
/// `HOME` usually isn't set at all, the profile folder (`C:\Users\name`).
/// On Android there is no home in that sense: the app passes its own base
/// directory instead, so nothing here assumes this path is writable.
pub fn home() -> PathBuf {
    std::env::home_dir().unwrap_or_else(|| PathBuf::from("."))
}

/// The folder of what a writer chooses once for every book: the theme, the
/// settings, the music, the word list and which book was open last.
/// `~/.config/grimoire` on every system.
///
/// Only a launch asks for it. Everything that reads or writes in there is
/// handed the folder, so a test can never reach the one of whoever runs it.
pub fn config_dir() -> PathBuf {
    home().join(".config").join("grimoire")
}

static DATA_DIR: std::sync::RwLock<Option<PathBuf>> = std::sync::RwLock::new(None);

/// Where Grimoire keeps things of its own that don't belong in a book and
/// don't travel with it — per machine. The platform's usual place:
/// `$XDG_DATA_HOME/grimoire` or `~/.local/share/grimoire` on Linux,
/// `~/Library/Application Support/grimoire` on macOS, `%APPDATA%\grimoire` on
/// Windows. A front end with its own idea (the phone) sets it with
/// [`set_data_dir`], and so do tests.
pub fn data_dir() -> PathBuf {
    if let Some(d) = DATA_DIR.read().ok().and_then(|d| d.clone()) {
        return d;
    }
    // A test never touches the data of whoever runs it.
    if cfg!(test) {
        return std::env::temp_dir().join(format!("grimoire-test-data-{}", std::process::id()));
    }
    if cfg!(target_os = "macos") {
        return home().join("Library/Application Support/grimoire");
    }
    if cfg!(windows)
        && let Some(app) = std::env::var_os("APPDATA")
    {
        return PathBuf::from(app).join("grimoire");
    }
    match std::env::var_os("XDG_DATA_HOME").filter(|v| !v.is_empty()) {
        Some(x) => PathBuf::from(x).join("grimoire"),
        None => home().join(".local/share/grimoire"),
    }
}

/// A new folder for a moment's work, called after `name`, that only this
/// person can look into or put anything in. The system's own folder for
/// temporary files is shared by every account on many computers. Whoever asks
/// for one deletes it.
pub fn private_temp_dir(name: &str) -> std::io::Result<PathBuf> {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    let dir = std::env::temp_dir().join(format!("{name}-{}-{now}", std::process::id()));
    #[allow(unused_mut, reason = "changed on Unix only")]
    let mut make = std::fs::DirBuilder::new();
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut make, 0o700);
    make.create(&dir)?;
    Ok(dir)
}

/// Use `dir` for [`data_dir`] from now on.
pub fn set_data_dir(dir: PathBuf) {
    if let Ok(mut d) = DATA_DIR.write() {
        *d = Some(dir);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_folder_for_a_moment_is_new_and_private() {
        let one = private_temp_dir("grimoire-moment").unwrap();
        let two = private_temp_dir("grimoire-moment").unwrap();
        assert_ne!(one, two);
        for dir in [one, two] {
            assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 0);
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                let mode = std::fs::metadata(&dir).unwrap().permissions().mode();
                assert_eq!(mode & 0o777, 0o700, "{mode:o}");
            }
            std::fs::remove_dir(&dir).unwrap();
        }
    }
}
