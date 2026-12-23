//! Chance for the tests: the same numbers every run, so a failure can be
//! played again from its seed. Not for anything a writer runs.

pub struct Dice(u64);

impl Dice {
    pub fn new(seed: u64) -> Self {
        // Never zero, and far apart for seeds that sit side by side.
        Self(seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1)
    }

    pub fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0.wrapping_mul(0x2545_f491_4f6c_dd1d)
    }

    /// 0 up to, but not counting, `n`.
    pub fn below(&mut self, n: usize) -> usize {
        ((self.next() >> 32) as usize) % n.max(1)
    }

    /// True about `n` times in 100.
    pub fn often(&mut self, n: usize) -> bool {
        self.below(100) < n
    }

    pub fn pick<'a, T>(&mut self, of: &'a [T]) -> &'a T {
        &of[self.below(of.len())]
    }
}

/// Do `play` for every seed below `seeds`, several at a time.
pub fn many(seeds: u64, play: impl Fn(u64, &mut Dice) + Sync) {
    const AT_ONCE: usize = 6;
    std::thread::scope(|s| {
        for first in 0..AT_ONCE as u64 {
            let play = &play;
            s.spawn(move || {
                for seed in (first..seeds).step_by(AT_ONCE) {
                    play(seed, &mut Dice::new(seed));
                }
            });
        }
    });
}

/// Letters that have tripped a writing app before: accents in one piece and
/// in two, wide letters, right-to-left ones, emoji made of several, quotes of
/// both kinds, and the marks Markdown gives a meaning.
pub const LETTERS: &[&str] = &[
    "a",
    "b",
    "e",
    "I",
    "z",
    "7",
    "0",
    " ",
    " ",
    " ",
    ".",
    ",",
    "'",
    "’",
    "“",
    "”",
    "\"",
    "*",
    "**",
    "_",
    "#",
    "-",
    "—",
    ":",
    "é",
    "e\u{301}",
    "ß",
    "İ",
    "ñ",
    "中",
    "文",
    "の",
    "한",
    "ا",
    "ש",
    "ก",
    "ำ",
    "क",
    "्",
    "👩\u{200d}🚀",
    "❤\u{fe0f}",
    "🇫🇷",
    "\u{200b}",
    "\u{a0}",
    "\t",
    "[",
    "]",
    "(",
    ")",
    "/",
    "\\",
    "%",
    "&",
    "<",
    ">",
];
