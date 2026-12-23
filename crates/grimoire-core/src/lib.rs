//! Grimoire's heart: the book on disk, and everything that reads or changes it.
//!
//! No terminal, no windows, no audio — nothing here knows how it is being
//! shown. That is what lets the same code back the terminal app on a desktop
//! and an Android app on a phone, with the book itself staying plain Markdown
//! either way.

mod alike;
pub mod atomic;
pub mod cloud;
pub mod codex;
pub mod cork;
pub mod create;
pub mod days;
#[cfg(test)]
mod dice;
pub mod editor;
pub mod export;
pub mod export_print;
mod front;
pub mod history;
pub mod import;
pub mod letters;
pub mod made;
pub mod manuscript;
mod moving;
pub mod names;
pub mod notes;
pub mod novel_toml;
pub mod paths;
pub mod pdf;
pub mod project;
pub mod prose;
pub mod recovery;
mod rename;
pub mod resume;
pub mod revision;
pub mod search;
pub mod sessions;
pub mod settings;
pub mod shelf;
pub mod spell;
pub mod submission;
pub mod sync;
pub mod titles;
pub mod typeset;
mod walk;
