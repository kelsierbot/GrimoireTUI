//! Are two files two versions of one scene? Sync apps call the version that
//! lost "Letter 2" or "Letter (1)", and so do people who wrote a second
//! letter. Only the words can tell them apart.

use crate::front;
use std::collections::HashSet;

/// How many letters in a row, blanks left out, make a place in a text that
/// hardly any other text has: three or four words. In three long novels by one
/// author, no two chapters had one place in a hundred in common, and a chapter
/// with every fifth word changed still had forty.
const RUN: usize = 16;
/// About how many places of the shorter text are looked up in the longer one.
const LOOKS: usize = 2000;

/// Two versions of one scene, going by the words: a third of the shorter one
/// is in the other, or a tenth when both say the same title. Nothing written
/// is no evidence, so an empty file is never a version of anything.
pub fn same_scene(a: &str, b: &str) -> bool {
    let ((front_a, a), (front_b, b)) = (front::split(a), front::split(b));
    let title = |f: Option<&str>| front::get(f?, "title").filter(|t| !t.trim().is_empty());
    let same_title = title(front_a).is_some_and(|t| title(front_b) == Some(t));
    shared(a, b) >= if same_title { 10 } else { 33 }
}

/// How much of the shorter text is in the longer one too, in percent. Headings
/// are left out: a template gives every scene the same ones.
fn shared(a: &str, b: &str) -> usize {
    let letters = |t: &str| {
        let lines = t.lines().filter(|l| !l.starts_with('#'));
        let all = lines.flat_map(str::chars).filter(|c| !c.is_whitespace());
        all.collect::<Vec<char>>()
    };
    let (a, b) = (letters(a), letters(b));
    let (short, long) = if a.len() <= b.len() { (a, b) } else { (b, a) };
    if short.len() < RUN {
        // Too short to say much: the same, or the other one just begun.
        return if !short.is_empty() && long.starts_with(&short) {
            100
        } else {
            0
        };
    }
    let every = (short.len() / LOOKS).max(1) as u64;
    let there: HashSet<u64> = places(&long, every).collect();
    let (mut all, mut both) = (0, 0);
    for place in places(&short, every) {
        all += 1;
        both += usize::from(there.contains(&place));
    }
    (both * 100).checked_div(all).unwrap_or(0)
}

/// The runs of letters in `text`, each as a number, and of a long text only
/// one in `every`: which ones depends on the letters alone, so two texts pick
/// the same.
fn places(text: &[char], every: u64) -> impl Iterator<Item = u64> + '_ {
    const BASE: u64 = 0x0100_0000_01b3;
    let leaves = BASE.wrapping_pow(RUN as u32);
    let mut sum = 0u64;
    let runs = text.iter().enumerate().filter_map(move |(i, &c)| {
        sum = sum.wrapping_mul(BASE).wrapping_add(u64::from(c) + 1);
        if i >= RUN {
            sum = sum.wrapping_sub((u64::from(text[i - RUN]) + 1).wrapping_mul(leaves));
        }
        (i + 1 >= RUN).then_some(sum)
    });
    runs.filter(move |sum| {
        let mixed = (sum ^ (sum >> 32)).wrapping_mul(0x9E37_79B9_7F4A_7C15) >> 32;
        mixed.is_multiple_of(every)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dice::{Dice, many};

    #[test]
    fn a_later_version_is_alike_and_a_second_letter_isnt() {
        let harbor = "The ferry left at dawn with nobody on it but the cook, and the gulls went along as far as the bar.";
        for (a, b, same) in [
            (harbor, harbor, true),
            // Written on, and cut back.
            (
                harbor,
                &format!("{harbor} Nobody came back that day, or the next.")[..],
                true,
            ),
            (
                harbor,
                "The ferry left at dawn with nobody on it but the cook.",
                true,
            ),
            // Begun, and gone on with somewhere else.
            ("The ferry left.", harbor, false),
            ("The ferry left", harbor, true),
            // Two letters: one hand, one greeting.
            (
                "Dear Mara,\n\nThe harbor froze last night.\n\nYours, Tom",
                "Dear Mara,\n\nI sold the piano and kept the stool.\n\nYours, Tom",
                false,
            ),
            // Two scenes begun from one template.
            (
                "## Where\n\n## Who wants what\n\n## What goes wrong\n\nThe cellar.",
                "## Where\n\n## Who wants what\n\n## What goes wrong\n\nThe attic.",
                false,
            ),
            // Nothing written says nothing.
            ("", harbor, false),
            ("\n\n", "\n", false),
            (
                "---\ntitle: One\n---\n\n",
                "---\ntitle: One\n---\n\n",
                false,
            ),
            // The same title helps a scene that was rewritten.
            (
                "---\ntitle: One\n---\n\nThe ferry left at dawn with nobody on it. Then he sat down and wrote to his sister about the price of coal and rope.",
                "---\ntitle: \"One\"\n---\n\nThe ferry left at dawn with nobody on it. Gulls. She counted the lamps along the quay until there were none left to count, and went in.",
                true,
            ),
            (
                "---\ntitle: One\n---\n\nThe ferry left at dawn with nobody on it. Then he sat down and wrote to his sister about the price of coal and rope.",
                "---\ntitle: Two\n---\n\nThe ferry left at dawn with nobody on it. Gulls. She counted the lamps along the quay until there were none left to count, and went in.",
                false,
            ),
            // No blanks between the words.
            (
                "船は夜明けに出た。乗っていたのは料理人ひとりだけだった。鴎は砂州までついて来て、そこで水の上に座って待っていた。",
                "船は夜明けに出た。乗っていたのは料理人ひとりだけだった。鴎は砂州までついて来て、そこで水の上に座って待っていた。誰も戻らなかった。",
                true,
            ),
        ] {
            assert_eq!(same_scene(a, b), same, "{a:?}\n{b:?}");
            assert_eq!(same_scene(b, a), same, "{b:?}\n{a:?}");
        }
    }

    /// Scenes of any length: a version with every tenth word changed is always
    /// known, and another scene in the same words never is.
    #[test]
    fn random_scenes_are_told_from_their_versions() {
        fn words(d: &mut Dice, n: usize) -> Vec<String> {
            let word = |d: &mut Dice| -> String {
                let n = 1 + d.below(9);
                (0..n).map(|_| (b'a' + d.below(26) as u8) as char).collect()
            };
            // An author's words: the same few hundred, again and again.
            let own: Vec<String> = (0..300).map(|_| word(d)).collect();
            (0..n).map(|_| d.pick(&own).clone()).collect()
        }
        many(300, |seed, d| {
            let long = *d.pick(&[40, 200, 1500, 9000]);
            let all = words(d, long * 2);
            let (one, other) = all.split_at(long);
            let mut later = one.to_vec();
            for _ in 0..long / 10 {
                let at = d.below(later.len());
                match d.below(3) {
                    0 => later[at] = "instead".into(),
                    1 => later.insert(at, "besides".into()),
                    _ => drop(later.remove(at)),
                }
            }
            let (one, other, later) = (one.join(" "), other.join(" "), later.join("\n"));
            let say = format!("{seed}: {long} words");
            let percent = shared(&one, &later);
            assert!(percent >= 33, "{say}, {percent} % of a version");
            let percent = shared(&one, &other);
            assert!(percent <= 5, "{say}, {percent} % of another scene");
        });
    }
}
