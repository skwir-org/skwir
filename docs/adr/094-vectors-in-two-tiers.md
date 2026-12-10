# ADR-094: Vectors in two tiers, `about:` and `like:`, and the vector index

Status: accepted, 2026-10-26, the user's choice
(`docs/indexing-and-ai.md`). Built on Linux 2026-12-08 and 2026-12-09:
the static model read in process (`skwir_platform::embed`), measured and
chosen, its pack offered; `scored`, the store (searched exactly, int8),
the indexes of names and of texts' passages, `about:`, `like:` and Find
Similar by meaning; the budgets. Not built: Find Similar by looks and
pictures (step F), the dense tier (step E), a passage shown beside a
file found by it.
Amended 2026-12-08 (below, "Amendments"): the model measured and chosen,
the search exact and nothing memory-mapped, vectors of 256 int8 columns,
the user's choices;
2026-12-09: `like:`, texts' passages, several rows a file; and
2026-12-09: a search by meaning asks no deeper than 51,200 and keeps
the ranks of what it shows.
Amends ADR-026 (hints gain a proof and a score) and takes Phase 7's
`semantic` and `models-small` items. Brought up to date 2026-12-01: the
hints' proof was built with ADR-150 (`HintProvider::coverage`), so
`scored` is what this adds; `semantic` is in Finding and overview, off
by default, its dense tier through the `ai` plugin's providers
(ADR-093 as amended).

## Context

- Phase 7 planned a scoped, on-demand, incremental subtree index in the
  cache, natural language in the address bar, and small models doing
  the volume on CPU or iGPU while a language model orchestrates.
- The reference home holds 5.8 M entries; even the XDG folders of a
  photographer or a researcher hold hundreds of thousands of files. A
  transformer embedding costs tens of milliseconds per chunk on CPU; a
  static embedding (model2vec's layout: a token table and a matrix,
  mean-pooled) costs microseconds and 8 to 130 MB on disk, at a known
  loss in quality that a dense rerank of the few candidates recovers.
- The thumbnail service already decodes every picture shown at a bounded
  size; an image–text model's image tower embeds that, and its text
  tower embeds a query or a list of labels, so text-to-image search and
  zero-shot labels need no captioning.
- `hints::HintProvider` names candidates; a search checks each like any
  file. Meaning has no walk to fall back on: an answer by meaning is
  only as good as the index, and must say so.
- The user's files are French and English at least.

## Decision

1. **Two tiers.** The static model embeds every name, path and text
   chunk in scope, in Skwir's process, the matrix memory-mapped, the
   tokenizer the `tokenizers` crate's. The dense model, through `Models`
   (`Task::TextEmbedding`), embeds the query and reranks the top
   candidates; its vectors are kept for what was reranked or looked at,
   so the dense tier is learned where it is used. Both tiers must be
   multilingual; `skwir-bench embed` decides the models and whether the
   static tier alone serves names.
2. **Chunks.** A name with its folders' names is a chunk; text is cut at
   about 256 tokens on sentence or paragraph boundaries with an overlap,
   keeping its byte range in the text field (`keys::TEXT`, ADR-091)
   for the snippet shown.
3. **Pictures** are embedded from the thumbnail by the image–text model's
   image tower in the helper (ADR-093); `semantic.labels` is a field of
   zero-shot labels with confidences, provenance `Model`.
4. **The index,** per root and model (`semantic/<root>/<model-id>/`):
   segments of a file table, a chunk table and int8 vectors with a scale
   each, tombstones, the model's id, version and dimension in the
   header, so another model's vectors never pass for these; added and
   merged, never rewritten whole, rebuilt when damaged. Search is a
   brute-force dot product over memory-mapped int8 with SIMD and a
   top-k heap; an approximate index (usearch) is decided when a root
   passes a million vectors, by measurement, not before.
5. **Terms and chips.** The query plugin owns `about:"text"` (meaning:
   text and names; pictures through the text tower) and `like:"path"`
   (a file's own vectors: meaning for text, looks for a picture), and
   Find Similar gains "by meaning" and "by looks". They are answered
   through `hints::scored` with a proof (`HintProvider::coverage`);
   the search orders by `keys::SCORE`, which is never written to a
   store. Its footer says "by meaning, as of 14:02, 1,204 files not yet
   read"; under a root not covered it lists what the index has, says
   what it leaves out and links to `index.build`. A search by meaning
   never walks.
6. **Room and lifetime:** `semantic.mb`; segments memory-mapped when a
   search needs them, let go of after minutes unused; the static matrix
   likewise.

## Consequences

- ADR-026's hints gain `scored` (their `coverage` was built with
  ADR-150); `keys::SCORE` joins the core's keys; ADR-026's status line
  names this record.
- The `tokenizers` crate enters the `semantic` plugin; its licence goes
  through `just deny` and the notices.
- Zero-shot labels are the first picture suggestions (ADR-095) and need
  no language model.
- Budgets `static_embed_us` and `vector_search_us`; the bench's bilingual
  synthetic set keeps no real name.
- Natural language in the address (`query.ask`) builds on `about:` and
  is ADR-095's.

## Amendments

### 2026-12-08: the static model measured; exact search, nothing mapped

`skwir-bench embed` measured the candidates on 100,000 synthetic names
(89 concepts, each named in French and English with variations of case,
separators, accents, dates, copies and numbers, among noise; 178
queries, each in the language of its files, "paraphrase", or only in the
other, "translation"), scoring hit@10, P@10 and MRR@10 (2026-12-08,
`docs/STATUS-LOG.md`):

| Model | Paraphrase | Translation | All | Loaded |
| --- | --- | --- | --- | --- |
| words alone (overlap, by rarity) | 0.58 / 0.49 / 0.53 | 0.12 / 0.10 / 0.12 | 0.43 / 0.36 / 0.39 | |
| potion-base-8M (English) | 0.69 / 0.52 / 0.59 | 0.22 / 0.17 / 0.20 | 0.53 / 0.40 / 0.46 | 0.1 s, +6.8 MiB |
| potion-retrieval-32M (English) | 0.73 / 0.55 / 0.62 | 0.22 / 0.17 / 0.18 | 0.56 / 0.42 / 0.47 | 0.1 s |
| potion-multilingual-128M | 0.84 / 0.59 / 0.70 | 0.73 / 0.49 / 0.56 | 0.80 / 0.55 / 0.65 | 1.2 to 7.1 s, +513 MiB |
| M2V_multilingual_output | 0.83 / 0.48 / 0.69 | 0.68 / 0.38 / 0.48 | 0.78 / 0.45 / 0.62 | 0.6 to 3.7 s, +81 MiB |
| static-similarity-mrl-multilingual-v1, 1024 | 0.81 / 0.57 / 0.68 | 0.70 / 0.53 / 0.57 | 0.77 / 0.56 / 0.64 | 0.1 s |
| the same, its first 256 columns | 0.81 / 0.55 / 0.66 | 0.68 / 0.52 / 0.56 | 0.77 / 0.54 / 0.63 | 0.1 to 0.3 s, +12.7 MiB |
| multilingual-e5-small (dense, the reference) | 0.84 / 0.61 / 0.73 | 0.67 / 0.43 / 0.54 | 0.78 / 0.55 / 0.67 | |

Each cell is hit@10 / P@10 / MRR@10. Load times ran under machine loads up to
15, two runs each; the memory, in a process of its own for each model.

1. **The static model is sentence-transformers'
   static-similarity-mrl-multilingual-v1** (Apache-2.0): within a few
   hundredths of the best static candidate and of the dense reference
   on names, the best at P@10 across languages, and its WordPiece
   tokenizer costs megabytes where potion-multilingual's Unigram one of
   500,000 pieces costs 513 MiB and seconds to load, which an in-process
   tier cannot carry. Its pack is the `semantic` plugin's offer
   (ADR-093 as amended). On names the static tier alone comes this close
   to the dense model: a dense rerank is for text chunks, not names.
2. **Nothing memory-mapped** (decision 1's matrix, decision 4's
   segments, decision 6): the matrix's rows are read by offset, one read
   a token, and the tokenizer is held while the model is in use; a search
   reads a root's vectors from the disk by blocks into one buffer.
3. **The search is exact** (decision 4), the user's choice: every vector
   of the root is compared with the query's, the best kept in a bounded
   heap. Vectors are kept as the user chose the same day (ADR-093 as
   amended 2026-12-08): the model's first 256 columns, for which it was
   trained (−0.00 to −0.02 above), each vector as int8 with one `f32`
   scale (`store::Kind::Int8`: no loss measured on this set; 3.6 to 3.9
   times smaller than `f32`, recall@50 0.986 to 0.995 of `f32`'s on
   random vectors, `docs/STATUS-LOG.md`, 2026-12-08). A 1-bit prefilter
   rescored exactly, or an approximate index, are the user's to choose
   from measurements of their cost and gain, not taken before.

### 2026-12-09: `like:`, texts' passages, several rows a file

1. **`like:"path"`** ranks the files nearest a file in meaning
   (decision 5), through the hints' `LIKE` key (`skwir_core::hints`),
   whose value is the file's canonical path and whose coverage is
   `MEANING`'s: one index answers both. The file is searched by its own
   vectors: its name's, made as its row is (below the folder indexed
   holding it, or of its whole path outside every one), and, while
   texts are kept, its passages' mean (unit length again); a file found
   at its best score among the indexes, the file itself never among
   them. A path that is not UTF-8 is refused, said: a hint's value is
   text.
2. **Find Similar › By Meaning** is the `semantic` plugin's item in a
   submenu core owns (`registry::submenus::find_similar`, filled by the
   query plugin's items too), so it is shown only while an index of
   meaning is on (the user's choice, 2026-12-09); it opens
   `query.similar` by meaning, the search `like:` writes.
3. **Texts' passages** (decision 2) are kept in an index of their own
   for each root (the `semantic.contents` indexer, its text the
   harvest's one read, `keys::TEXT`), under **a switch of their own, off
   by default** (the user's choice: the static model is weakest on long
   text until the dense tier of step E reranks it), and **of each text
   its first 16 KiB, 64 KiB (the default), 256 KiB, 1 MiB or all of it
   (2 MiB, `fields::TEXT_MAX`)**, a setting (the user's choice). How
   much is read is in the index's fingerprint: a change starts it anew,
   every text read again, as its help says. A passage is about 256
   tokens, reckoned from its words without the model's tokenizer, ended
   at a sentence's or a line's end, begun with the last sentence before
   it where that is short; its byte range in the text is kept for a
   passage shown later. A search by meaning asks both indexes, a file
   at its best score among them; its proof is the weaker of the two.
   Measured on a synthetic set (`skwir-bench documents`: 2,323 text
   documents, 323 about 60 subjects, 120 questions, the real pack):
   names alone hit@10 0.775, P@10 0.305; passages alone 0.525, 0.175;
   merged at the best score 0.767, 0.323, finding 11 % of the documents
   about a subject whose names say nothing of it (names alone 0.7 %,
   passages alone 29 %): passages score lower than names, so the best
   score mostly keeps the name's. Merged by rank (reciprocal rank
   fusion) did worse (0.750, 0.265). The set names its subject in 2 to
   4 of a text's sentences, where real documents carry their subject's
   words throughout, so it likely understates what passages add; how
   the two are weighed is left to measurements on real documents, and
   to the dense tier (step E). Passages are made at about 3,900 a
   second on one thread (3.8 MiB of text, the tokenizer 80 % of it):
   at 64 KiB, about 17 ms a document.
4. **Several rows a file.** A passage's row is named by its file's path,
   a zero byte, then its range's start and end (`u32`, big-endian): a
   file's rows are one run, before what is below it, and a file's rows
   are added, forgotten and moved together (`Store::move_rows` carries
   them on a rename as they are kept; names are embedded again). A
   search answers the best files, each at its best row, exactly and in
   the same total order: each segment marks where a file's rows begin,
   and a file is scored by the slice its rows begin in. The format is
   `SKWSEM03`, its number in the indexes' folder name
   (`store::LAYOUT`): every index starts anew in a folder of its own,
   the one before removed, never taken for damaged.
5. **Budgets** `static_embed_us` and `vector_search_us` (decision's
   Consequences), measured with the real pack, which `bench-check`
   fetches once from Skwir's release beside `bench-data` (the user's
   choice, over a stand-in model): ten thousand names made vectors on
   one thread in 130 ms (budget 390 ms), the 200 best of 100,000 rows
   in 2.83 ms (budget 8.5 ms); `vector_merge_us` (84 ms, eight
   segments into one) and `vector_search_below_us` (0.55 ms) reported.
   The store of several rows a file costs a store of one row a file
   nothing measurable (alternated with `SKWSEM02`'s build).

### 2026-12-09: a search by meaning asks no deeper than 51,200; keeps the ranks of what it shows

The user's choice (2026-12-09), after the review since 0.9.2 measured
what a search by meaning holds: every path its index ranked, by the path
the walk would find it at (the query plugin's `Results::ranking`), about
163 bytes a path (a million ranked paths of 65 bytes on average took
163 MB resident and 3.2 s to hold, in a debug build), for the search's
life. It grows where few files pass the search's other terms, each
round asking the index for four times as many (200, 800, 3,200…) until
200 pass or the index ranks no more.

1. **No deeper than 51,200.** The rounds ask for 200, 800, 3,200,
   12,800 and 51,200 files (`MEANING_DEEPEST`, `MEANING_LIMIT` × 4⁴),
   then no more: a run holds at most 51,200 ranked paths. The last
   round asks for one more, never held: where the index gives it (it
   ranks more) and fewer than 200 passed, the answer says how many of
   the nearest it looked at (`RestsOn::nearest`, the smallest addition
   to what an answer rests on, ADR-150): the footer says "more may
   match", its tooltip how many were looked at and what finds more (a
   smaller folder, other words), and `entries` says `nearest` in its
   `index`. So does a run whose index went away between rounds (its
   plugin turned off, the folder no longer indexed), saying how many the
   last round it answered looked at, and that its index went
   (`Nearest::gone`): its tooltip says the index stopped answering,
   never a smaller folder or other words, which find nothing more while
   it is gone, and `entries` says `gone` (review r5, 2026-12-10). Where
   the index ranked no more than asked, or 200 passed, nothing is said:
   the answer is whole.
2. **The ranks of what it shows, once the run ends.** While the run
   goes on, the ranking is held whole, so that a plan learned meanwhile
   is followed (a ranked file it makes pass is read and shown). Once the
   run is complete, the ranking keeps the ranks of the files shown, of
   the results a plan took out while it ran (`Results::taken_out`), and
   of the files a recheck reads as it ends (moved, changed, another file
   put at their name: `Results::rereading`, each let go of as its read is
   applied, its rank with it unless a result was or is there), alone
   (`Results::walked`: each looked up under the results' lock, the rest
   let go of after it, on the worker that built it): a recheck still
   reading one as the run ends shows it with its rank, and an Undo puts
   back a result a plan took out while the run went on. A search holds
   the ranks of the files it shows, about 200, and of the results plans
   took out while it ran, for its life, whatever its run held: never of
   every file ranked below a folder a plan moved or took away (review
   r5, 2026-12-10). A result renamed or moved takes its rank along, one a
   plan takes out keeps it where it was for an Undo, and a file put at a
   shown one's name takes its score, as before. A round cut to its
   answer's last file (more passed than the answer keeps) looks up the
   results' ranks alone, under the lock: what it ranks past that file is
   no part of the answer from then on, and is let go of with the rest
   as the run ends, after the lock. What the user accepted: after the
   run, a plan that makes another ranked file pass the other terms no
   longer adds it; F5 asks the index again. Measured again 2026-12-10
   (the query plugin's `a_ranking_held_costs_per_file`, a debug build):
   51,200 ranked paths, the most a run holds now, take about 220 bytes
   resident each (11.3 MB); cut to the answer's last file in 0.5 ms
   under the lock; once the run ends, the 200 shown are kept in 0.6 ms
   under the lock and the rest let go of in 4.3 ms after it. Holding the
   fifth round's 38,400 paths beside the 12,800 before, in a run where
   so few pass that it asks five times, took 200 to 285 ms under the
   locks (a lookup and an insertion each); each round is now made a map
   in path order before the locks (11 ms), which merge it with what was
   held in as many steps as the two hold (`Results::hold_ranking`): 22
   ms under them, the paths it reads copied included (review r5,
   2026-12-10, three runs each, in successive jobs). A million (what a
   run could hold before the cap): 149 bytes each (149 MB), the 200
   shown kept in 0.8 ms, the rest let go of in 79 ms. The test
   process's allocator (glibc's) keeps what is let go of resident, so
   its size does not show it; the program's (mimalloc,
   `scheduler::release_when_idle`) gives it back once the worker is
   idle, not measured here.

   What a run holds at once, at its deepest, is more than its ranking.
   Measured 2026-12-10 (the query plugin's
   `a_run_by_meaning_at_its_deepest_peaks`, a debug build: 51,200 files
   ranked below a folder, paths of 81 bytes on average, every one read
   and none passing, a stand-in index answering a copy of each path a
   round): at most 72 MB in use above where the search opened (glibc's
   count over every thread's arena, sampled every 2 ms), about 1.4 kB a
   ranked path, and back where it was once the run's worker is idle;
   resident, at most 66 MB above. During the fifth round it holds the
   ranking (11 MB) beside what the round reads, each a copy of the
   round's paths: the index's answer, the paths to read, those admitted,
   a map of their ranks, and the paths considered. The files the index
   gave before are known by a hash of each path keyed for the run (8
   bytes), not by a copy of it (78 MB at most with copies). The
   semantic plugin's own answer (each tier's best, a map of up to
   102,400 paths) is made before the round's ranking is held, while the
   run holds the fourth round's: estimated at most 20 MB, below that
   peak, not measured.
