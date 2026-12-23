//! Going through a book's folders. A folder may be a link: the research on
//! another drive, a chapter that two books share. The book reads through it,
//! and so does a saved copy. A link that leads back to a folder it sits in
//! ends there: followed, it shows the book inside itself again and again.

use std::fs;
use std::path::{Path, PathBuf};

/// The folders a walk is in, one inside the other.
pub(crate) struct Trail(Vec<Step>);

struct Step {
    /// The folder by the path the walk took.
    path: PathBuf,
    /// Where that really is on the disk.
    real: PathBuf,
    linked: bool,
}

/// Links behind links behind links: more than this is no book, and a drive
/// that can't say where a link leads still comes to an end.
const MOST_LINKS: usize = 8;

impl Trail {
    /// A walk that starts in `root`.
    pub(crate) fn from(root: &Path) -> Self {
        Trail(vec![Step {
            path: root.to_path_buf(),
            real: fs::canonicalize(root).unwrap_or_else(|_| root.to_path_buf()),
            linked: false,
        }])
    }

    /// Go into the folder `dir`, somewhere in the one the walk is in. `false`
    /// when that leads back to a folder the walk is in already: pass it by.
    pub(crate) fn enter(&mut self, dir: &Path) -> bool {
        let linked = is_link(dir);
        // Only a link is looked up on the disk: a book on a network drive has
        // hundreds of folders and is walked every few seconds.
        let real = match self.0.last() {
            Some(last) if !linked => match dir.strip_prefix(&last.path) {
                Ok(rest) => last.real.join(rest),
                Err(_) => dir.to_path_buf(),
            },
            _ => fs::canonicalize(dir).unwrap_or_else(|_| dir.to_path_buf()),
        };
        let links = self.0.iter().filter(|s| s.linked).count();
        if self.0.iter().any(|s| s.real == real) || (linked && links == MOST_LINKS) {
            return false;
        }
        self.0.push(Step {
            path: dir.to_path_buf(),
            real,
            linked,
        });
        true
    }

    /// Back out of the folder entered last.
    pub(crate) fn leave(&mut self) {
        self.0.pop();
    }

    /// Whether a link led here: what's here is not in the book's own folder.
    pub(crate) fn behind_a_link(&self) -> bool {
        self.0.iter().any(|s| s.linked)
    }
}

pub(crate) fn is_link(path: &Path) -> bool {
    path.symlink_metadata()
        .is_ok_and(|m| m.file_type().is_symlink())
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use crate::project::Project;
    use std::os::unix::fs::symlink;

    fn names(p: &Project) -> Vec<String> {
        p.nodes
            .iter()
            .filter_map(|n| n.path.strip_prefix(&p.root).ok())
            .map(|n| n.to_string_lossy().to_string())
            .collect()
    }

    #[test]
    fn a_link_back_into_the_book_ends_there() {
        let base = std::env::temp_dir().join(format!("grimoire-links-back-{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        let root = base.join("book");
        let chapter = root.join("manuscript/01-Chapter-One");
        let shared = base.join("shared");
        fs::create_dir_all(&chapter).unwrap();
        fs::create_dir_all(shared.join("deeper")).unwrap();
        fs::write(root.join("novel.toml"), "title = \"Ash\"\n").unwrap();
        fs::write(chapter.join("01-Gravel.md"), "The rain came sideways.\n").unwrap();
        fs::write(shared.join("01-Far.md"), "Two words\n").unwrap();
        fs::write(shared.join("deeper/01-Farther.md"), "Three more words\n").unwrap();
        // A folder that two books share, and links that lead back in.
        symlink(&shared, root.join("manuscript/02-Shared")).unwrap();
        symlink(&shared, shared.join("deeper/again")).unwrap();
        symlink("../..", chapter.join("up")).unwrap();
        symlink("../manuscript", root.join("manuscript/03-One")).unwrap();
        symlink("../../book", root.join("manuscript/04-Two")).unwrap();
        // The same folder twice, side by side, is no way back.
        symlink("02-Shared", root.join("manuscript/05-Shared-Again")).unwrap();

        let p = Project::load(&root).unwrap();
        let seen = names(&p);
        let far = |n: &&String| n.ends_with("Far.md") || n.ends_with("Farther.md");
        assert_eq!(seen.iter().filter(|n| n.ends_with("Gravel.md")).count(), 1);
        assert_eq!(seen.iter().filter(far).count(), 4, "{seen:?}");
        for back in ["again", "up", "03-One", "04-Two"] {
            assert!(!seen.iter().any(|n| n.ends_with(back)), "{back}: {seen:?}");
        }
        assert_eq!(p.total_words(), 4 + 2 * (2 + 3));
        assert!(!p.tree_is_stale(), "nothing changed on the disk");
        fs::write(shared.join("deeper/02-New.md"), "One\n").unwrap();
        assert!(p.tree_is_stale(), "a new scene behind the link is seen");
        fs::remove_dir_all(&base).unwrap();
    }
}
