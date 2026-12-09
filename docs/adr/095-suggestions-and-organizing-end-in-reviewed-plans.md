# ADR-095: Suggestions and organizing end in reviewed plans: Model provenance until confirmed, steps with reasons that can be left out, organizing by prototypes

Status: accepted, 2026-10-26, the user's choice
(`docs/indexing-and-ai.md`). Not built. Applies
ADR-000's principle 6 (AI output is a suggestion until a human confirms)
and extends the review (`docs/invariants/operations.md`). Brought up to
date 2026-12-01: `suggest`, `organize` and `agent` are in the AI group
(ADR-093 as amended), the cleaners in Power tools; the hashes are
ADR-091's as amended; Narrow by is Quick filters (ADR-107). Point 7
built on Linux the same night (the cleaners: duplicates, empty folders, stale
downloads, plans that ask to be reviewed, `Plan::asks_review`). Point 3
(`StepMark`, the review's checkboxes) built 2026-12-04 (Amendments).
Similar pictures built 2026-12-08 (`cleaners.similar_pictures` by
`index.phash`, every step unsure and starting left out,
`Plan::leaving_unsure_out`). Not built: points 1, 2, 4 to 6.

## Context

- `entry::Provenance::Model { name, confidence }` exists; nothing sets
  it. Notes are written to the desktop's stores (ADR-027), never to a
  database of ours. A plan is reviewed whole: Apply or Cancel.
- Phase 7's flows: organize this folder, rename these consistently,
  what is safe to delete, tag the selection, summarize in the preview,
  always ending in a plan.
- Organizing does not have to move anything: a tag is a place (ADR-032)
  and a saved search is kept (ADR-057).
- A folder's files already say what belongs in it; a nearest-centroid
  classifier over their vectors (ADR-094) places a new file in
  milliseconds and can say why. A language model is needed only to
  name a group or to read an instruction.
- Natural language is the easiest way to ask for a search, and the
  query language is the one contract scripts, agents and the window
  share.

## Decision

1. **A suggestion is a field with `Model` provenance** (`suggest.tags`,
   `suggest.description`, `semantic.labels`), read on demand (never for
   a listing), shown in Properties as pills with a dashed outline and
   the confidence and reason in the tooltip. Confirming one is the
   user's own edit (`tags.edit`, a comment set): written with `User`
   provenance through the stores. `tag:` never matches a suggestion;
   `suggested:` does.
2. **A suggestion for many files is a plan** of `set_notes` steps
   (`suggest.tags {entries}`, `suggest.describe {entries}`); the review
   is the confirmation.
3. **A step can carry a mark** (`Operation::mark`: a confidence and a
   reason, "like 12 files in Invoices/2025"). The review shows the
   reason and a bar, and a checkbox per marked step; "Leave out the
   unsure" unchecks those under the plan's threshold; Apply applies the
   kept steps as one plan with one undo entry. A plan without marks
   reviews as today.
4. **Organize into an existing tree by prototypes, with no model:**
   `organize.into {root, folders?, entries?}` places each loose file at
   the nearest prototype among the target folders (the mean of a
   folder's files' static vectors; its name's and path's vector when it
   holds nothing), each step marked with the cosine and the reason,
   left out by default under `organize.threshold`. **Free-form by
   groups:** `organize.propose {root, groups?}` clusters the root's
   vectors, names each group without a model (common name tokens,
   kinds, tags) or with the chat provider (two to four words from its
   names and snippets), shows the groups first as a Quick filters facet,
   and proposes `mkdir` and `move` steps. **Without moving:**
   `organize.tags {root}` offers the same groups as tag suggestions.
5. **Natural language in the address:** `query.ask {text, root?, pane?}`
   compiles words to a query: with a chat provider, the model fills the
   query grammar (constrained where the backend has it, always
   validated by the parser) from the grammar, the tag vocabulary and
   the user's words, nothing else; without one, rules for dates, kinds,
   sizes and extensions, the rest as `about:`. The result opens as
   pills, which the user edits; the words typed stay in the address.
6. **The agent plugin** is a loop over the command registry with the
   chat provider, run as an agent (`permissions::as_agent`): its plans
   are proposed, its answers redacted, its acting commands asked; it
   never applies. It comes last; the flows above cover most of what it
   would do, and an external agent over MCP already has every tool.
7. **Cleaners are deterministic plans:** duplicates by `keys::HASH`
   (hard links told apart by `FileId`), similar pictures by
   `index.phash`, empty folders, stale downloads (trashed, never
   deleted). No model: the `cleaners` plugin is in Power tools, on by
   default, reading nothing until asked.

## Consequences

- The core's `op` gains `StepMark` and a plan applied as its kept steps
  (one plan id, one history entry); the review draws marks; the
  operations invariants record that a marked step left out is not a
  failure.
- `organize.threshold` and `suggest.unasked` settings; Properties'
  "Suggested" rows; the Groups facet in Quick filters; the
  `suggested:` term.
- Tests: a plan of suggestions applied then undone restores each
  store's exact bytes; a step left out is not applied and not in the
  undo; `organize.into` on a synthetic tree places by the folder's
  files, says why, and marks the unsure; `query.ask` without a provider
  yields pills the parser reads back; an agent's `ai.chat` through a
  remote provider is asked first; nothing private reaches a prompt.
- Each flow's need of the models by task is listed in
  `docs/indexing-and-ai.md`; a flow degrades to its deterministic form
  when a task has no provider, and says so.

## Amendments

### 2026-12-04: a reviewed plan keeps what was seen (the user's choice)

A plan proposed for review is applied later, once someone looked it
over; a file changed in between (a copy edited, a download resumed, the
copy a duplicate was kept against deleted) was still trashed or moved.
The user chose that every plan proposed for review is held to what was
seen of its files, not only the cleaners':

- Each step keeps what was seen of each file it acts on and of each it
  relies on (`op::Look`: its `FileId`, size and time modified, as a stat
  gives them): the copy a duplicate's trash keeps, every empty folder
  inside the one an empty folders' step trashes. What it covers: a
  folder is its own entry, whose time moves as its own names change (a
  file saved deeper in it since is not seen: the empty folders' steps see
  each folder inside for that); a link is its own file alone, never what
  it leads to. The plan's maker records
  it where it read the files (the cleaners' walks, `op::AsSeen`); any
  other plan is seen as it is proposed (`App::propose`, `op::seen::see`:
  a stat a file, in the plan's lane, never on the window's thread).
- As its run begins, before anything of it is unfolded, settled or
  checked, each file is looked at once more (`op::seen::hold`): a step
  any of whose files is gone, another file, or changed is left out,
  nothing of it done nor journaled, and the run says so after what it did
  ("Left out: “a.txt” changed since the plan was made"). Being left out is
  no failure: the rest applies as one plan, one undo entry. The review
  shows such a step left out already (`StepStatus::LeftOut`), and Apply
  leaves it out whatever it reads then. A file that cannot be read is
  not vouched for: left out as unread. A retry continues the action
  applied (ADR-080, 9): first held so on its first run alone; since
  2026-12-05 (ADR-080, 9 amended) a retry holds the steps it never
  reached, as below. What is left out, by the user or as
  the run begins, is told whoever waits for the plan (`Verdict::Applied`'s
  `left_out`), and a maker's title by its count (`Plan::titled_by`) is
  said again for what applies.
- A user's single action, applied as it is asked, keeps nothing.

### 2026-12-05: a folder deleted for good is held to what is below it (the user's choice)

A folder is its own entry: its time moves only as its own names change,
so a file saved deeper in a folder a reviewed plan deletes for good, after
it was seen, was lost for good. The user chose a check below the folder:

- Seen, a deletion for good of a folder (a package too; never a link)
  keeps besides its own look a fingerprint of everything below it, from
  one walk (`op::below::Below`: how many entries, and an order-independent
  sum of a hash of each: its path below the folder, its file where numbers
  last, kind, size, times modified and changed). No walk enters a mount.
- As the run begins, `hold` looks at the folder's own entry alone. As the
  step applies, the folder is walked once more, and that walk is its
  deletion's own listing: another fingerprint leaves the step out, nothing
  deleted, said and told as a step left out as the run begins is
  (`op::seen::ChangedSince`); the same, exactly what it listed is removed,
  deepest first, each entry only as it was listed and each folder by a
  plain `rmdir`, so a file saved meanwhile stays, with the folders holding
  it, and the step says what was left. Fingerprints are compared with each
  other, never a time with the clock.
- The fingerprint is compared unless the step began its removal in a run
  a retry (or what goes on by itself) continues, which it then finishes,
  or a step of the plan applied before, in any of its runs, acted
  strictly below the folder (a file moved out of it first) or put
  something whole in its place: what the plan's own steps do was
  reviewed with it. A folder deletion a stopped run never reached is
  held on its retry as on the first run (amended the same day, R2O-1),
  and one whose removal began removes on its retry only what its first
  walk listed (R3O-2); a file deletion that failed removed nothing, and
  is held on its retry (R3O-3).
- The user's own deletion for good never reaches into a mount found
  through a link either: the mount table is asked of the folder's real
  path, and the folder itself is asked whether it is a mount (R3O-1).
- A deletion applied as asked (the user's Delete) removes as before.

### 2026-12-04: marks built (point 3)

`op::StepMark { confidence, reason }`, carried by a step through
`op::Marked` (`Plan::push_marked`; `Operation::mark`), the reason a whole
sentence of its maker's in `Words`. A plan says where unsure begins
(`Plan::threshold`, `op::UNSURE_BELOW` = 0.5 unless it says). The review
(`crates/ui/src/review.rs`) shows a marked plan's steps each with a check
box, its line, and under it a bar, how many in a hundred and the reason;
a step not marked has no box and is always kept. The arrows walk the
steps, Space keeps or leaves one out, "Leave out the unsure" (Alt+U)
unchecks those under the threshold, a conflict holds Apply back only while
its step is kept, and Apply applies `Plan::keeping`: the plan proposed,
its id, its kept steps, one undo entry. A step left out so is no failure,
and nothing of it is undone. Each line of the review knows the step it
comes from through unfolding and settling (`Plan::reviewed`'s `origins`).

### 2026-12-09: Alt+U keeps the unsure once none is kept (the user's choice)

A review of similar pictures starts with every step unsure, so every
step left out, and nothing kept them all again but Space on each. Alt+U
and the review's button now toggle: "Leave out the unsure" while any
unsure step with a box is kept, "Keep the unsure" once none is, which
keeps them all. What it does is read from the boxes as they stand,
never from the last press, so a few ticked by hand are left out with
the rest. A step shown left out because what it acts on changed since
(the 12-04 amendment above) is never kept by it. The command
keeps its id (`ui.review_unsure`) and is named for both, "Keep or leave
out the unsure", as Space's "Keep or leave out the step" is; the button
says what a press does now (`crates/ui/src/review.rs`,
`Checked::keeps_unsure`).
