//! The book to look around in before writing one of your own: a whole novel,
//! carried in the program and laid out as files like any other book.

use anyhow::{Context, Result};
use std::fs;
use std::path::{Path, PathBuf};

/// Its title, and so the name of its folder.
pub const TITLE: &str = "Alice in Wonderland";

/// What tells it from a book of somebody's own that has the same name.
const MARK: &str = ".grimoire/example";

macro_rules! carried {
    ($($file:literal,)*) => {
        &[$(($file, include_str!(concat!("../example/", $file)))),*]
    };
}

/// Every file of it, as it lies in `example/`.
const FILES: &[(&str, &str)] = carried![
    ".gitignore",
    "Novel-Format.md",
    "back-matter/01-Paperback/01-About-the-Author.md",
    "back-matter/02-Ebook/01-About-the-Author.md",
    "characters/01-Alice.md",
    "characters/02-White-Rabbit.md",
    "characters/03-Mouse.md",
    "characters/04-Dinah.md",
    "characters/05-Bill.md",
    "characters/06-Caterpillar.md",
    "characters/07-Duchess.md",
    "characters/08-Cheshire-Cat.md",
    "characters/09-Hatter.md",
    "characters/10-March-Hare.md",
    "characters/11-Dormouse.md",
    "characters/12-Queen-of-Hearts.md",
    "characters/13-King-of-Hearts.md",
    "characters/14-Knave-of-Hearts.md",
    "characters/15-Gryphon.md",
    "characters/16-Mock-Turtle.md",
    "dictionary.txt",
    "front-matter/01-Manuscript-Format/01-Title-Page.md",
    "front-matter/02-Paperback/01-Title-Page.md",
    "front-matter/02-Paperback/02-Copyright.md",
    "front-matter/03-Ebook/01-Title-Page.md",
    "front-matter/03-Ebook/02-Copyright.md",
    "manuscript/01-Act-One/01-Down-the-Rabbit-Hole/.title",
    "manuscript/01-Act-One/01-Down-the-Rabbit-Hole/01-A-Rabbit-with-a-Watch.md",
    "manuscript/01-Act-One/01-Down-the-Rabbit-Hole/02-The-Fall.md",
    "manuscript/01-Act-One/01-Down-the-Rabbit-Hole/03-The-Hall-of-Doors.md",
    "manuscript/01-Act-One/01-Down-the-Rabbit-Hole/04-Eat-Me.md",
    "manuscript/01-Act-One/02-The-Pool-of-Tears/01-Nine-Feet-High.md",
    "manuscript/01-Act-One/02-The-Pool-of-Tears/02-The-Fan-and-the-Gloves.md",
    "manuscript/01-Act-One/02-The-Pool-of-Tears/03-The-Mouse.md",
    "manuscript/01-Act-One/03-A-Caucus-Race-and-a-Long-Tale/.title",
    "manuscript/01-Act-One/03-A-Caucus-Race-and-a-Long-Tale/01-Wet-Through.md",
    "manuscript/01-Act-One/03-A-Caucus-Race-and-a-Long-Tale/02-The-Race.md",
    "manuscript/01-Act-One/03-A-Caucus-Race-and-a-Long-Tale/03-The-Mouse's-Tale.md",
    "manuscript/01-Act-One/04-The-Rabbit-Sends-in-a-Little-Bill/01-Mary-Ann.md",
    "manuscript/01-Act-One/04-The-Rabbit-Sends-in-a-Little-Bill/02-Stuck.md",
    "manuscript/01-Act-One/04-The-Rabbit-Sends-in-a-Little-Bill/03-Bill.md",
    "manuscript/01-Act-One/04-The-Rabbit-Sends-in-a-Little-Bill/04-The-Enormous-Puppy.md",
    "manuscript/02-Act-Two/01-Advice-from-a-Caterpillar/01-Who-Are-You.md",
    "manuscript/02-Act-Two/01-Advice-from-a-Caterpillar/02-One-Side-and-the-Other.md",
    "manuscript/02-Act-Two/01-Advice-from-a-Caterpillar/03-The-Pigeon.md",
    "manuscript/02-Act-Two/02-Pig-and-Pepper/01-The-Fish-and-the-Frog.md",
    "manuscript/02-Act-Two/02-Pig-and-Pepper/02-The-Duchess's-Kitchen.md",
    "manuscript/02-Act-Two/02-Pig-and-Pepper/03-The-Grin.md",
    "manuscript/02-Act-Two/03-A-Mad-Tea-Party/.title",
    "manuscript/02-Act-Two/03-A-Mad-Tea-Party/01-No-Room.md",
    "manuscript/02-Act-Two/03-A-Mad-Tea-Party/02-Time-and-the-Hatter.md",
    "manuscript/02-Act-Two/03-A-Mad-Tea-Party/03-The-Treacle-Well.md",
    "manuscript/02-Act-Two/03-A-Mad-Tea-Party/04-The-Door-in-the-Tree.md",
    "manuscript/02-Act-Two/04-The-Queen's-Croquet-Ground/.title",
    "manuscript/02-Act-Two/04-The-Queen's-Croquet-Ground/01-Painting-the-Roses-Red.md",
    "manuscript/02-Act-Two/04-The-Queen's-Croquet-Ground/02-The-Procession.md",
    "manuscript/02-Act-Two/04-The-Queen's-Croquet-Ground/03-Flamingoes-for-Mallets.md",
    "manuscript/02-Act-Two/04-The-Queen's-Croquet-Ground/04-A-Cat-Without-a-Body.md",
    "manuscript/03-Act-Three/01-The-Mock-Turtle's-Story/.title",
    "manuscript/03-Act-Three/01-The-Mock-Turtle's-Story/01-The-Moral-of-That.md",
    "manuscript/03-Act-Three/01-The-Mock-Turtle's-Story/02-Up-Lazy-Thing.md",
    "manuscript/03-Act-Three/01-The-Mock-Turtle's-Story/03-Reeling-and-Writhing.md",
    "manuscript/03-Act-Three/02-The-Lobster-Quadrille/01-The-Dance.md",
    "manuscript/03-Act-Three/02-The-Lobster-Quadrille/02-The-Whiting.md",
    "manuscript/03-Act-Three/02-The-Lobster-Quadrille/03-Turtle-Soup.md",
    "manuscript/03-Act-Three/03-Who-Stole-the-Tarts/.title",
    "manuscript/03-Act-Three/03-Who-Stole-the-Tarts/01-The-Court.md",
    "manuscript/03-Act-Three/03-Who-Stole-the-Tarts/02-The-First-Witness.md",
    "manuscript/03-Act-Three/03-Who-Stole-the-Tarts/03-The-Duchess's-Cook.md",
    "manuscript/03-Act-Three/04-Alice's-Evidence/.title",
    "manuscript/03-Act-Three/04-Alice's-Evidence/01-The-Jury-Box.md",
    "manuscript/03-Act-Three/04-Alice's-Evidence/02-The-Verses.md",
    "manuscript/03-Act-Three/04-Alice's-Evidence/03-A-Pack-of-Cards.md",
    "manuscript/03-Act-Three/04-Alice's-Evidence/04-Her-Sister's-Dream.md",
    "notes/01-Things-to-settle.md",
    "notes/02-An-idea-for-the-next-one.md",
    "novel.toml",
    "places/01-The-Long-Hall.md",
    "places/02-The-Garden.md",
    "places/03-The-Kitchen.md",
    "places/04-The-Tea-Table.md",
    "places/05-The-Croquet-Ground.md",
    "places/06-The-Court.md",
    "research/01-How-tall-is-she-now.md",
    "research/02-Where-the-poems-come-from.md",
    "template-sheets/01-Character-Sketch.md",
    "template-sheets/02-Setting-Sketch.md",
];

/// The example that's already in the books folder, if there is one.
pub fn in_books(home: &Path) -> Option<PathBuf> {
    grimoire_core::shelf::books_in(home)
        .into_iter()
        .find(|root| root.join(MARK).is_file())
}

/// Write the whole book out at `root`, where there's nothing yet. It's put
/// together under another name first, so a disk that fills up halfway leaves
/// no half a book.
pub fn lay_out(root: &Path) -> Result<()> {
    let home = root.parent().context("no folder to put it in")?;
    fs::create_dir_all(home)?;
    let making = home.join(format!(".example-{}", std::process::id()));
    fs::create_dir(&making)?;
    let made = write(&making).and_then(|()| {
        fs::rename(&making, root).with_context(|| format!("naming it {}", root.display()))
    });
    if made.is_err() {
        // Only what was written here a moment ago.
        let _ = fs::remove_dir_all(&making);
    }
    made
}

fn write(root: &Path) -> Result<()> {
    for (file, text) in FILES.iter().chain([&(MARK, "")]) {
        let path = root.join(file.split('/').collect::<PathBuf>());
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir)?;
        }
        fs::write(&path, text).with_context(|| format!("writing {file}"))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use grimoire_core::project::{self, Area, Kind, Project};
    use std::collections::BTreeSet;

    fn below(dir: &Path, all: &mut BTreeSet<String>, root: &Path) {
        for entry in fs::read_dir(dir).unwrap().flatten() {
            let path = entry.path();
            if path.is_dir() {
                below(&path, all, root);
            } else {
                let file = path.strip_prefix(root).unwrap();
                all.insert(
                    file.iter()
                        .map(|p| p.to_string_lossy())
                        .collect::<Vec<_>>()
                        .join("/"),
                );
            }
        }
    }

    /// A page added to `example/` and forgotten in the list wouldn't be in
    /// anybody's copy of it.
    #[test]
    fn every_page_of_the_example_is_carried() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("example");
        let mut there = BTreeSet::new();
        below(&root, &mut there, &root);
        let carried: BTreeSet<String> = FILES.iter().map(|(file, _)| file.to_string()).collect();
        assert_eq!(there, carried);
        for (file, text) in FILES {
            assert!(
                !text.contains('\r'),
                "{file} has another system's line ends"
            );
        }
    }

    #[test]
    fn the_example_is_a_whole_book_that_needs_nothing_more() {
        let home = std::env::temp_dir().join(format!("grimoire-example-{}", std::process::id()));
        let _ = fs::remove_dir_all(&home);
        assert_eq!(in_books(&home), None);
        let root = home.join("Books").join(TITLE);
        lay_out(&root).unwrap();

        // Opening it has nothing to add, and nothing else is left lying about.
        assert!(project::upgrade(&root).unwrap().is_empty());
        assert_eq!(fs::read_dir(home.join("Books")).unwrap().count(), 1);
        assert_eq!(in_books(&home.join("Books")), Some(root.clone()));

        let book = Project::load(&root).unwrap();
        assert_eq!(book.meta.title, TITLE);
        assert_eq!(book.meta.author, "Lewis Carroll");
        let story = |depth: usize, kind: Kind| {
            book.nodes
                .iter()
                .filter(|n| n.area == Area::Manuscript && n.depth == depth && n.kind == kind)
                .count()
        };
        assert_eq!(
            [
                story(1, Kind::Container),
                story(2, Kind::Container),
                story(3, Kind::Scene)
            ],
            [3, 12, 41]
        );
        let words = book.total_words();
        assert!((26_000..27_500).contains(&words), "{words} words");

        // A folder that's taken is left just as it was.
        let own = home.join("Books").join("Mine");
        fs::create_dir(&own).unwrap();
        fs::write(own.join("words.txt"), "mine").unwrap();
        assert!(lay_out(&own).is_err());
        assert_eq!(fs::read_to_string(own.join("words.txt")).unwrap(), "mine");
        assert_eq!(fs::read_dir(home.join("Books")).unwrap().count(), 2);
        let _ = fs::remove_dir_all(&home);
    }
}
