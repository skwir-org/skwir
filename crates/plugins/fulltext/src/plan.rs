//! What a `content:` pattern asks of the trigrams a file holds (ADR-090),
//! planned from the regular expression's HIR as the searcher parses it
//! (grep-regex's `ConfiguredHIR`): every text the expression matches holds
//! what the plan names, so the index names every file that can match and
//! the searcher decides on each. A plan may name more files than match,
//! never fewer: where it cannot tell (a class too wide, a piece too short
//! for a trigram, a pattern that does not parse), it asks nothing of that
//! piece, and a plan that asks nothing names every file, which the caller
//! then scans.
//!
//! A trigram is three bytes of the text, ASCII letters folded, never
//! holding a form feed: the parts of a document's text (`fields::PART`)
//! are parted by one, and no trigram joins two parts. A string of the
//! pattern is asked for by its trigrams between form feeds alike, so a
//! match across parts is still named.

use std::collections::BTreeSet;

use regex_syntax::hir::{Class, Hir, HirKind};

/// Strings a piece of a pattern is kept as before it is only trigrams.
const SET_MAX: usize = 64;
/// Characters a class may hold and still be kept as its strings.
const CLASS_MAX: u32 = 16;
/// The byte that parts a text's parts: no trigram holds it.
pub(crate) const PART: u8 = 0x0C;
const _: () = assert!(skwir_core::fields::PART as u32 == PART as u32);

pub(crate) fn fold(b: u8) -> u8 {
    b.to_ascii_lowercase()
}

/// The trigram of three bytes, ASCII letters folded.
pub(crate) fn trigram(s: &[u8]) -> u32 {
    u32::from(fold(s[0])) << 16 | u32::from(fold(s[1])) << 8 | u32::from(fold(s[2]))
}

/// Bits of a map of every trigram, one each: what [`trigrams_into`]
/// counts a text's with.
pub(crate) const SEEN_WORDS: usize = (1 << 24) / 64;

/// Append the distinct trigrams of `text` to `out`, sorted: ASCII letters
/// folded, none holding a form feed. `seen` is a map of every trigram
/// ([`SEEN_WORDS`] words), all clear, and left so.
pub(crate) fn trigrams_into(text: &[u8], seen: &mut [u64], out: &mut Vec<u32>) {
    let start = out.len();
    let (mut t, mut run) = (0u32, 0u8);
    for &b in text {
        if b == PART {
            run = 0;
            continue;
        }
        t = ((t << 8) | u32::from(fold(b))) & 0xFF_FFFF;
        if run < 2 {
            run += 1;
            continue;
        }
        let (w, bit) = ((t >> 6) as usize, 1u64 << (t & 63));
        if seen[w] & bit == 0 {
            seen[w] |= bit;
            out.push(t);
        }
    }
    for &t in &out[start..] {
        seen[(t >> 6) as usize] = 0;
    }
    out[start..].sort_unstable();
}

/// [`trigrams_into`] of a text handed piece by piece: once every piece is
/// fed, the distinct trigrams of the pieces joined, those spanning two
/// pieces among them. Holds a map of every trigram ([`SEEN_WORDS`] words)
/// and what it found, whatever the text's length.
pub(crate) struct Trigrams {
    t: u32,
    run: u8,
    seen: Box<[u64]>,
    out: Vec<u32>,
}

impl Trigrams {
    /// Nothing held until it is fed.
    pub(crate) fn new() -> Trigrams {
        Trigrams {
            t: 0,
            run: 0,
            seen: Box::default(),
            out: Vec::new(),
        }
    }

    /// The next piece of the text, as [`trigrams_into`] reads a text.
    pub(crate) fn feed(&mut self, text: &[u8]) {
        if self.seen.is_empty() {
            self.seen = vec![0; SEEN_WORDS].into_boxed_slice();
        }
        let (mut t, mut run) = (self.t, self.run);
        for &b in text {
            if b == PART {
                run = 0;
                continue;
            }
            t = ((t << 8) | u32::from(fold(b))) & 0xFF_FFFF;
            if run < 2 {
                run += 1;
                continue;
            }
            let (w, bit) = ((t >> 6) as usize, 1u64 << (t & 63));
            if self.seen[w] & bit == 0 {
                self.seen[w] |= bit;
                self.out.push(t);
            }
        }
        (self.t, self.run) = (t, run);
    }

    /// The distinct trigrams fed, sorted.
    pub(crate) fn finish(self) -> Vec<u32> {
        let mut out = self.out;
        out.sort_unstable();
        out
    }
}

/// A query on the trigrams a file holds.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Tq {
    All,
    Tri(u32),
    And(Vec<Tq>),
    Or(Vec<Tq>),
}

fn and(a: Tq, b: Tq) -> Tq {
    match (a, b) {
        (Tq::All, x) | (x, Tq::All) => x,
        (Tq::And(mut v), Tq::And(w)) => {
            v.extend(w);
            Tq::And(v)
        }
        (Tq::And(mut v), x) | (x, Tq::And(mut v)) => {
            v.push(x);
            Tq::And(v)
        }
        (a, b) => Tq::And(vec![a, b]),
    }
}

fn or(a: Tq, b: Tq) -> Tq {
    match (a, b) {
        (Tq::All, _) | (_, Tq::All) => Tq::All,
        (Tq::Or(mut v), Tq::Or(w)) => {
            v.extend(w);
            Tq::Or(v)
        }
        (Tq::Or(mut v), x) | (x, Tq::Or(mut v)) => {
            v.push(x);
            Tq::Or(v)
        }
        (a, b) => Tq::Or(vec![a, b]),
    }
}

/// `tq` with each `And`'s and `Or`'s trigrams asked once.
fn tidy(tq: Tq) -> Tq {
    let dedup = |v: Vec<Tq>| {
        let mut v: Vec<Tq> = v.into_iter().map(tidy).collect();
        v.sort_by_key(|q| match q {
            Tq::Tri(t) => (0, *t),
            _ => (1, 0),
        });
        v.dedup();
        v
    };
    match tq {
        Tq::And(v) => {
            let mut v = dedup(v);
            if v.len() == 1 {
                v.remove(0)
            } else {
                Tq::And(v)
            }
        }
        Tq::Or(v) => {
            let mut v = dedup(v);
            if v.len() == 1 { v.remove(0) } else { Tq::Or(v) }
        }
        q => q,
    }
}

/// Folded strings one of which is a piece of every match.
type Strings = BTreeSet<Vec<u8>>;

/// What every match of a piece of a pattern satisfies: `tq`, and when
/// `whole` is known, its folded text is one of these strings.
struct Info {
    whole: Option<Strings>,
    tq: Tq,
}

impl Info {
    fn string(s: Vec<u8>) -> Info {
        Info {
            whole: Some(Strings::from([s])),
            tq: Tq::All,
        }
    }

    fn anything() -> Info {
        Info {
            whole: None,
            tq: Tq::All,
        }
    }

    /// What a match must hold, as trigrams alone.
    fn required(self) -> Tq {
        and(self.tq, holds_one(self.whole.as_ref()))
    }
}

/// The files that hold one of `strings`: any, when one has no trigram
/// (too short, or form feeds part it so) or none is known.
fn holds_one(strings: Option<&Strings>) -> Tq {
    let Some(strings) = strings.filter(|s| !s.is_empty()) else {
        return Tq::All;
    };
    let mut q: Option<Tq> = None;
    for s in strings {
        let tris: BTreeSet<u32> = s
            .windows(3)
            .filter(|w| !w.contains(&PART))
            .map(trigram)
            .collect();
        if tris.is_empty() {
            return Tq::All;
        }
        let all = tris.into_iter().map(Tq::Tri).fold(Tq::All, and);
        q = Some(match q {
            None => all,
            Some(q) => or(q, all),
        });
    }
    q.unwrap_or(Tq::All)
}

fn product(a: &Strings, b: &Strings) -> Strings {
    a.iter()
        .flat_map(|x| b.iter().map(move |y| [x.as_slice(), y].concat()))
        .collect()
}

/// The strings a class stands for, folded: `None` past [`CLASS_MAX`].
fn class_strings(c: &Class) -> Option<Strings> {
    match c {
        Class::Unicode(c) => {
            let n: u32 = c
                .ranges()
                .iter()
                .map(|r| u32::from(r.end()) - u32::from(r.start()) + 1)
                .sum();
            (n <= CLASS_MAX).then(|| {
                c.ranges()
                    .iter()
                    .flat_map(|r| r.start()..=r.end())
                    .map(|ch| {
                        let mut b = [0; 4];
                        ch.encode_utf8(&mut b).bytes().map(fold).collect()
                    })
                    .collect()
            })
        }
        Class::Bytes(c) => {
            let n: u32 = c
                .ranges()
                .iter()
                .map(|r| u32::from(r.end()) - u32::from(r.start()) + 1)
                .sum();
            (n <= CLASS_MAX).then(|| {
                c.ranges()
                    .iter()
                    .flat_map(|r| r.start()..=r.end())
                    .map(|b| vec![fold(b)])
                    .collect()
            })
        }
    }
}

/// What every match of `h` satisfies. Each case keeps to what is true of
/// every match, so the files the query names are all that can match.
fn info(h: &Hir) -> Info {
    match h.kind() {
        HirKind::Empty | HirKind::Look(_) => Info::string(Vec::new()),
        HirKind::Literal(lit) => Info::string(lit.0.iter().map(|&b| fold(b)).collect()),
        HirKind::Class(c) => match class_strings(c) {
            Some(whole) => Info {
                whole: Some(whole),
                tq: Tq::All,
            },
            None => Info::anything(),
        },
        HirKind::Repetition(r) => {
            let sub = info(&r.sub);
            match (r.min, r.max) {
                (1, Some(1)) => sub,
                (0, Some(1)) => match sub.whole {
                    Some(mut whole) => {
                        whole.insert(Vec::new());
                        Info {
                            whole: Some(whole),
                            tq: Tq::All,
                        }
                    }
                    None => Info::anything(),
                },
                (0, _) => Info::anything(),
                // At least one of them: what one holds, the match holds.
                _ => Info {
                    whole: None,
                    tq: sub.required(),
                },
            }
        }
        HirKind::Capture(c) => info(&c.sub),
        HirKind::Concat(subs) => {
            // Pieces known as strings run together while their product
            // stays small; a run that ends becomes what the match holds.
            let mut tq = Tq::All;
            let mut run = Strings::from([Vec::new()]);
            let mut whole = true;
            for sub in subs.iter().map(info) {
                tq = and(tq, sub.tq);
                match sub.whole {
                    Some(s) if run.len() * s.len() <= SET_MAX => run = product(&run, &s),
                    Some(s) => {
                        tq = and(tq, holds_one(Some(&run)));
                        whole = false;
                        run = s;
                    }
                    None => {
                        tq = and(tq, holds_one(Some(&run)));
                        whole = false;
                        run = Strings::from([Vec::new()]);
                    }
                }
            }
            if whole {
                Info {
                    whole: Some(run),
                    tq,
                }
            } else {
                Info {
                    whole: None,
                    tq: and(tq, holds_one(Some(&run))),
                }
            }
        }
        HirKind::Alternation(subs) => {
            let infos: Vec<Info> = subs.iter().map(info).collect();
            let strings: usize = infos
                .iter()
                .map(|i| i.whole.as_ref().map_or(usize::MAX, BTreeSet::len))
                .fold(0, usize::saturating_add);
            if infos.is_empty() {
                Info::anything()
            } else if strings <= SET_MAX {
                let mut whole = Strings::new();
                let mut tq: Option<Tq> = None;
                for i in infos {
                    whole.extend(i.whole.into_iter().flatten());
                    tq = Some(match tq {
                        None => i.tq,
                        Some(q) => or(q, i.tq),
                    });
                }
                Info {
                    whole: Some(whole),
                    tq: tq.unwrap_or(Tq::All),
                }
            } else {
                let tq = infos.into_iter().map(Info::required).reduce(or);
                Info {
                    whole: None,
                    tq: tq.unwrap_or(Tq::All),
                }
            }
        }
    }
}

/// A `content:` pattern as the searcher matches it: a regular
/// expression's source (a literal escaped by the caller,
/// `regex_syntax::escape`) and whether case counts. Planned once, when
/// made.
#[derive(Clone, Debug)]
pub struct Pattern {
    tq: Tq,
}

impl Pattern {
    /// The plan of `source`, parsed as grep-regex parses a `content:`
    /// pattern (`ConfiguredHIR::new`: bytes allowed, Unicode on, no octal,
    /// nesting bounded at 250, case folded by Unicode's rules unless
    /// `case_sensitive`). A source that does not parse plans to every
    /// file: the searcher says what is wrong with it.
    pub fn new(source: &str, case_sensitive: bool) -> Pattern {
        let hir = regex_syntax::ParserBuilder::new()
            .utf8(false)
            .unicode(true)
            .octal(false)
            .nest_limit(250)
            .case_insensitive(!case_sensitive)
            .build()
            .parse(&format!("(?:{source})"));
        let tq = hir.map_or(Tq::All, |hir| tidy(info(&hir).required()));
        Pattern { tq }
    }

    /// Whether the plan narrows the files: false when it names every one
    /// (no trigram is left of it), where the caller scans.
    pub fn narrows(&self) -> bool {
        self.tq != Tq::All
    }

    /// How many trigrams the plan looks up.
    pub fn trigrams(&self) -> usize {
        fn count(tq: &Tq) -> usize {
            match tq {
                Tq::All => 0,
                Tq::Tri(_) => 1,
                Tq::And(v) | Tq::Or(v) => v.iter().map(count).sum(),
            }
        }
        count(&self.tq)
    }

    /// How many alternatives it holds at its top: one but for a pattern
    /// whose matches hold one of several sets of trigrams.
    pub fn alternatives(&self) -> usize {
        match &self.tq {
            Tq::Or(v) => v.len(),
            _ => 1,
        }
    }

    pub(crate) fn query(&self) -> &Tq {
        &self.tq
    }
}

/// Whether a text whose distinct trigrams are `tris` (sorted) holds what
/// `tq` asks.
pub(crate) fn holds(tq: &Tq, tris: &[u32]) -> bool {
    match tq {
        Tq::All => true,
        Tq::Tri(t) => tris.binary_search(t).is_ok(),
        Tq::And(v) => v.iter().all(|q| holds(q, tris)),
        Tq::Or(v) => v.iter().any(|q| holds(q, tris)),
    }
}
