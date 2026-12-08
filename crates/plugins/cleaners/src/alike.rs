//! Which of many 64-bit hashes lie within a distance of each other (how
//! many bits differ), with no comparison of each with each: a multi-index
//! (Norouzi, Punjani and Fleet, "Fast search in Hamming space with
//! multi-index hashing", 2012), each block with a radius of its own (the
//! general pigeonhole of Qin et al., "GPH: Similarity search in Hamming
//! space", 2018). The 64 bits are cut into blocks, block `i` given a radius
//! `t_i` (or none: not looked in), the `t_i + 1` summing to `d + 1`: two
//! hashes at most `d` bits apart then differ in at most `t_i` bits of some
//! block `i`, or they would differ in `d + 1` at least. Each block's values
//! are a table (a counting sort: a bucket for each value of the block,
//! holding the hashes themselves, read in order), and the hashes near one
//! are those met in the buckets of every value within `t_i` bits of its
//! own block's, each block in turn, compared whole: each near one told
//! once (a stamp).
//!
//! The blocks and their radii are chosen for the number of hashes and the
//! distance (`Layout`), blocks of 16 bits at most (a table of 65,536
//! buckets at most), to meet the fewest buckets and hashes for hashes
//! spread over their values: a block of `b` bits and radius `t` costs a
//! look `N(b, t)` buckets (`N`, the values within `t` bits of one) and
//! `N(b, t) · n / 2^b` hashes, `2^b` near `n` for large `n`: linear in `n`
//! for a given distance (100,000 random hashes within 10 bits: four blocks
//! of 16 bits, radii 2, 2, 2 and 1, 428 buckets and some 660 hashes a
//! look). Which hashes are near another at all is asked first
//! (`Index::mark_near`), the looks going in the order of the buckets so
//! that the tables are read as streams. Many hashes alike (a burst of
//! photos) cost no more: a look ends at the first hash near; a group is
//! made around its best picture, every hash it takes leaves the tables
//! (`gone`, each bucket compacted as it is met); and the hashes no other
//! is near are never ranked (their pixels never read).

use skwir_core::cancel::CancelToken;

use crate::walk;

/// One block of the 64 bits: how wide, and within how many of its bits a
/// look reaches (`None`: not looked in, no table made).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Block {
    pub width: u32,
    pub radius: Option<u32>,
}

/// How the 64 bits are cut, for so many hashes and a distance.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Layout {
    pub blocks: Vec<Block>,
}

impl Layout {
    /// The layout that meets the fewest buckets and hashes a look for `n`
    /// hashes within `distance`, as estimated for hashes spread evenly: of 4 to 16
    /// blocks (as wide as can be, 16 bits at most), the `distance + 1`
    /// steps of radius given one at a time where they cost least (each
    /// block's cost grows faster with its radius, so this is the least
    /// for those blocks).
    pub(crate) fn for_hashes(n: usize, distance: u32) -> Layout {
        (4..=16)
            .map(|count| Layout::spread(count, n, distance))
            .min_by(|a, b| a.cost(n).total_cmp(&b.cost(n)))
            .expect("some layout")
    }

    /// `count` blocks, their radii given for `n` hashes within `distance`.
    pub(crate) fn spread(count: u32, n: usize, distance: u32) -> Layout {
        let wider = 64 % count;
        let mut blocks: Vec<Block> = (0..count)
            .map(|block| Block {
                width: 64 / count + u32::from(block < wider),
                radius: None,
            })
            .collect();
        for _ in 0..=distance {
            let more = |block: &Block| {
                let wider = Block {
                    radius: Some(block.radius.map_or(0, |radius| radius + 1)),
                    ..*block
                };
                wider.cost(n) - block.cost(n)
            };
            let cheapest = blocks
                .iter_mut()
                .filter(|block| block.radius.is_none_or(|radius| radius < block.width))
                .min_by(|a, b| more(a).total_cmp(&more(b)));
            if let Some(block) = cheapest {
                block.radius = Some(block.radius.map_or(0, |radius| radius + 1));
            }
        }
        Layout { blocks }
    }

    /// The cache lines a look meets, estimated.
    fn cost(&self, n: usize) -> f64 {
        self.blocks.iter().map(|block| block.cost(n)).sum()
    }
}

impl Block {
    /// The buckets and hashes a look meets in this block, estimated, each
    /// as costly as the other: the looks go in the order of the buckets
    /// (`Index::mark_near`), so that what they read is mostly read in
    /// order, a bucket's place and its hashes alike.
    fn cost(self, n: usize) -> f64 {
        let Some(radius) = self.radius else {
            return 0.0;
        };
        #[allow(clippy::cast_precision_loss)] // An estimate.
        let (buckets, n) = (within(self.width, radius) as f64, n as f64);
        buckets * (1.0 + n / f64::from(self.width).exp2())
    }
}

/// How many values of `width` bits are within `radius` bits of one: the
/// sum of the binomials.
fn within(width: u32, radius: u32) -> u64 {
    let mut choose = 1_u64;
    let mut sum = 1_u64;
    for k in 1..=radius.min(width) {
        choose = choose * u64::from(width - k + 1) / u64::from(k);
        sum += choose;
    }
    sum
}

/// Every value of `width` bits with at most `radius` bits set: what a
/// block's value is changed by to reach the values near it.
fn flips(width: u32, radius: u32) -> Vec<u32> {
    fn more(from: u32, width: u32, left: u32, mask: u32, out: &mut Vec<u32>) {
        out.push(mask);
        if left == 0 {
            return;
        }
        for bit in from..width {
            more(bit + 1, width, left - 1, mask | 1 << bit, out);
        }
    }
    let mut out = Vec::new();
    more(0, width, radius.min(width), 0, &mut out);
    out
}

/// One block's table: the hashes by the block's value.
struct Table {
    shift: u32,
    mask: u64,
    /// Where each value's bucket starts in `items`, and how many of it are
    /// left (those taken out dropped as the bucket is looked through).
    slots: Vec<[u32; 2]>,
    /// The hashes of the buckets, one after the other, and their numbers:
    /// a bucket is read in order, its hashes compared where they lie.
    hashes: Vec<u64>,
    items: Vec<u32>,
    /// The values near a value: what it is changed by.
    flips: Vec<u32>,
}

/// The hashes, their tables, and which have gone.
pub(crate) struct Index<'a> {
    hashes: &'a [u64],
    tables: Vec<Table>,
    distance: u32,
    /// Hashes taken out: met no more, and dropped from a bucket as it is
    /// looked through.
    gone: Vec<bool>,
    /// Whether any was: until then, a bucket's hashes are compared alone.
    any_gone: bool,
    /// For each hash, the last look that met it: met once a look.
    stamp: Vec<u32>,
    looks: u32,
}

impl<'a> Index<'a> {
    /// The tables of `hashes` (each different from the others), to look for
    /// those within `distance` of one.
    pub(crate) fn new(hashes: &'a [u64], distance: u32) -> Self {
        Index::laid_out(
            hashes,
            distance,
            &Layout::for_hashes(hashes.len(), distance),
        )
    }

    /// The tables of `hashes` as `layout` cuts them, its radii summing to
    /// `distance`.
    pub(crate) fn laid_out(hashes: &'a [u64], distance: u32, layout: &Layout) -> Self {
        let mut shift = 0;
        let mut tables = Vec::new();
        for block in &layout.blocks {
            if let Some(radius) = block.radius {
                let mask = (1_u64 << block.width) - 1;
                tables.push(Table::new(hashes, shift, mask, flips(block.width, radius)));
            }
            shift += block.width;
        }
        Index {
            hashes,
            tables,
            distance,
            gone: vec![false; hashes.len()],
            any_gone: false,
            stamp: vec![u32::MAX; hashes.len()],
            looks: 0,
        }
    }

    /// Hash `at` taken out: no look meets it any more.
    pub(crate) fn take_out(&mut self, at: usize) {
        self.gone[at] = true;
        self.any_gone = true;
    }

    /// Whether hash `at` was taken out.
    pub(crate) fn is_out(&self, at: usize) -> bool {
        self.gone[at]
    }

    /// Every hash not taken out, other than `at`, within the distance of
    /// hash `at`, each told once with how many bits apart.
    pub(crate) fn near(&mut self, at: usize, mut found: impl FnMut(usize, u32)) {
        self.looks += 1;
        let look = self.looks;
        let hash = self.hashes[at];
        let Index {
            tables,
            distance,
            gone,
            any_gone,
            stamp,
            ..
        } = self;
        let distance = *distance;
        for table in tables.iter_mut() {
            #[allow(clippy::cast_possible_truncation)] // A block of 16 bits at most.
            let own = ((hash >> table.shift) & table.mask) as u32;
            for &flip in &table.flips {
                let slot = &mut table.slots[(own ^ flip) as usize];
                let (start, len) = (slot[0] as usize, slot[1] as usize);
                let hashes = &mut table.hashes[start..start + len];
                let items = &mut table.items[start..start + len];
                if !*any_gone {
                    // Most met are far: compared where they lie, and only
                    // the near looked up.
                    for (place, other_hash) in hashes.iter().enumerate() {
                        let apart = (hash ^ other_hash).count_ones();
                        if apart > distance {
                            continue;
                        }
                        let other = items[place] as usize;
                        if other != at && stamp[other] != look {
                            stamp[other] = look;
                            found(other, apart);
                        }
                    }
                    continue;
                }
                let mut kept = 0;
                for read in 0..len {
                    let other = items[read] as usize;
                    if gone[other] {
                        continue;
                    }
                    hashes[kept] = hashes[read];
                    items[kept] = items[read];
                    kept += 1;
                    let apart = (hash ^ hashes[read]).count_ones();
                    if apart <= distance && other != at && stamp[other] != look {
                        stamp[other] = look;
                        found(other, apart);
                    }
                }
                #[allow(clippy::cast_possible_truncation)] // A bucket's length.
                {
                    slot[1] = kept as u32;
                }
            }
        }
    }

    /// Marks in `near` every hash within the distance of another, those
    /// marked already looked from no more (what is near one of them looks
    /// from itself). The looks go table by table in the order of its
    /// buckets: the hashes of a bucket look in the same buckets one after
    /// the other, and each bucket's neighbours move through memory in
    /// order, so the tables are read as streams rather than at random. A
    /// look ends at the first hash near: the other, if not marked yet, looks
    /// for itself. Nothing may have been taken out.
    ///
    /// # Errors
    /// When `cancel` stops it.
    pub(crate) fn mark_near(&self, near: &mut [bool], cancel: &CancelToken) -> anyhow::Result<()> {
        debug_assert!(!self.any_gone);
        for table in &self.tables {
            for (value, slot) in table.slots.iter().enumerate() {
                if value % ASKED_EVERY == 0 {
                    anyhow::ensure!(!cancel.is_cancelled(), walk::cancelled());
                }
                let (start, len) = (slot[0] as usize, slot[1] as usize);
                for place in start..start + len {
                    let at = table.items[place] as usize;
                    if near[at] {
                        continue;
                    }
                    let hash = table.hashes[place];
                    'look: for &flip in &table.flips {
                        #[allow(clippy::cast_possible_truncation)] // 16 bits at most.
                        let [start, len] = table.slots[value ^ flip as usize];
                        let (start, len) = (start as usize, len as usize);
                        for (other, other_hash) in
                            table.hashes[start..start + len].iter().enumerate()
                        {
                            if (hash ^ other_hash).count_ones() <= self.distance
                                && start + other != place
                            {
                                near[at] = true;
                                near[table.items[start + other] as usize] = true;
                                break 'look;
                            }
                        }
                    }
                }
            }
        }
        Ok(())
    }
}

impl Table {
    fn new(hashes: &[u64], shift: u32, mask: u64, flips: Vec<u32>) -> Self {
        let values = usize::try_from(mask).unwrap_or(usize::MAX) + 1;
        let value = |hash: u64| usize::try_from((hash >> shift) & mask).unwrap_or(0);
        let mut slots = vec![[0_u32; 2]; values];
        for &hash in hashes {
            slots[value(hash)][1] += 1;
        }
        let mut at = 0_u32;
        for slot in &mut slots {
            slot[0] = at;
            at += slot[1];
        }
        let mut next: Vec<u32> = slots.iter().map(|slot| slot[0]).collect();
        let mut items = vec![0_u32; hashes.len()];
        let mut sorted = vec![0_u64; hashes.len()];
        for (index, &hash) in hashes.iter().enumerate() {
            let slot = &mut next[value(hash)];
            #[allow(clippy::cast_possible_truncation)] // Fewer than 2^32 hashes.
            {
                items[*slot as usize] = index as u32;
            }
            sorted[*slot as usize] = hash;
            *slot += 1;
        }
        Table {
            shift,
            mask,
            slots,
            hashes: sorted,
            items,
            flips,
        }
    }
}

/// A group of pictures alike: the one kept, and the others, each with how
/// many bits its looks are from the kept one's.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Alike {
    pub kept: usize,
    pub others: Vec<(usize, u32)>,
}

/// How often a long loop asks whether it was stopped.
const ASKED_EVERY: usize = 4096;

/// The groups of `hashes` (one for each file, alike or not) within
/// `distance` of each other. The files that look like another at all are
/// handed to `rank`, which says them best first (the one kept first: it
/// may read them); then, best first, each file not taken yet keeps every
/// file not taken yet whose looks are within `distance` of its own: each
/// taken is near the one kept, never only near another taken (no chain).
/// Linear in the files for a given distance, spread evenly (the module's
/// note), but for `rank`.
///
/// # Errors
/// When `cancel` stops it.
pub(crate) fn group(
    hashes: &[u64],
    distance: u32,
    rank: impl FnOnce(Vec<usize>) -> anyhow::Result<Vec<usize>>,
    cancel: &CancelToken,
) -> anyhow::Result<Vec<Alike>> {
    // Files of one hash are one entry of the index.
    let mut distinct: Vec<u64> = hashes.to_vec();
    distinct.sort_unstable();
    distinct.dedup();
    let entry_of = |hash: u64| distinct.binary_search(&hash).unwrap_or(0);
    let mut files_of: Vec<Vec<usize>> = vec![Vec::new(); distinct.len()];
    for (file, &hash) in hashes.iter().enumerate() {
        files_of[entry_of(hash)].push(file);
    }
    // Which entries are near another, or hold more than one file. One
    // found near already is not looked from: what is near it looks from
    // itself, unless found already too (a burst is looked from once).
    let mut near = files_of
        .iter()
        .map(|files| files.len() > 1)
        .collect::<Vec<_>>();
    {
        Index::new(&distinct, distance).mark_near(&mut near, cancel)?;
    }
    let alike: Vec<usize> = (0..distinct.len()).filter(|&at| near[at]).collect();
    let files: Vec<usize> = alike
        .iter()
        .flat_map(|&at| files_of[at].iter().copied())
        .collect();
    if files.is_empty() {
        return Ok(Vec::new());
    }
    let ranked = rank(files)?;
    // The entries near another, in an index of their own: their own
    // numbers there.
    let hashes_alike: Vec<u64> = alike.iter().map(|&at| distinct[at]).collect();
    let mut index = Index::new(&hashes_alike, distance);
    let own = |file: usize| {
        let at = entry_of(hashes[file]);
        alike.binary_search(&at).unwrap_or(0)
    };
    let mut taken = vec![false; hashes.len()];
    let mut groups = Vec::new();
    for (step, &kept) in ranked.iter().enumerate() {
        if step % ASKED_EVERY == 0 {
            anyhow::ensure!(!cancel.is_cancelled(), walk::cancelled());
        }
        if taken[kept] {
            continue;
        }
        taken[kept] = true;
        let at = own(kept);
        let mut others: Vec<(usize, u32)> = Vec::new();
        let mut entries = vec![(at, 0)];
        if !index.is_out(at) {
            index.near(at, |other, apart| entries.push((other, apart)));
        }
        for (entry, apart) in entries {
            if index.is_out(entry) {
                continue;
            }
            index.take_out(entry);
            for &file in &files_of[alike[entry]] {
                if !taken[file] {
                    taken[file] = true;
                    others.push((file, apart));
                }
            }
        }
        if !others.is_empty() {
            others.sort_unstable();
            groups.push(Alike { kept, others });
        }
    }
    Ok(groups)
}
