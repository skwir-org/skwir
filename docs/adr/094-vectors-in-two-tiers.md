# ADR-094: Vectors in two tiers, `about:` and `like:`, and the vector index

Status: accepted, 2026-10-26, the user's choice
(`docs/indexing-and-ai.md`). Being built since 2026-12-08: the static
model read in process (`skwir_platform::embed`), measured and chosen, its
pack offered; `scored`, the store (searched exactly, f32 or int8) and
`about:`, which waits for an index to rank. Not built: the indexer,
`like:`, Find Similar by meaning and by looks, the dense tier.
Amended 2026-12-08 (below, "Amendments"): the model measured and chosen,
the search exact and nothing memory-mapped, the user's choice.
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
   heap; vectors are kept as the model makes them (f32, all its
   columns). Fewer columns (the model was trained for its first 256:
   −0.00 to −0.02 above), int8 (no loss measured on this set), a 1-bit
   prefilter rescored exactly, or an approximate index, are the user's
   to choose from measurements of their cost and gain, not taken before.

