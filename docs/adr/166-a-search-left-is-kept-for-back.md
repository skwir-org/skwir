# ADR-166: A search left is kept for Back

Status: accepted 2026-12-15, with the user's choices (6), a search
typed again included from the start; built 2026-12-16 (Built, below),
the cost of many hits fixed first. Amends ADR-109 (2: a
step shown again is a search as its terms say, now kept as it was
found, then found again in place) and ADR-163 (6: the search left
stays beyond the window's hold). Amended 2026-12-28 (8: a sleeping
tab keeps its search, and Usage what it measured; #62).

## Context

- **Back walks again.** A pane keeps open only what its view shows
  beside it (`PaneView::kept_locations`: the columns view's folders
  above) and the location just left, until the next sync
  (`Pane::keep_only`). A search left for one of its results is let go
  of there, and closed: its walk ends, its results go. Back opens it
  anew (`App::show_again` → `open_in`), an empty listing, the walk, the
  index hints and the rows' reads from the start.
- **What is needed is there already.** `open_in` takes a location the
  pane keeps (`Pane::take_kept`) before it opens one, and shows it
  with its listing as it stands, kept current while kept (pumped with
  the pane, its watcher or, for a search, Skwir's own plans:
  `docs/invariants/locations.md`). Only a search is never kept.
- **Measured** (2026-12-15, the release build of 05:01 that day, on
  Xvfb through `tools/test/frames.py`'s window, `skwird` off, a warm
  page cache, `bench-data/deep1m`: a million files in ten thousand
  folders; the time from `skwir cmd` answering to the pane's last row
  count, read from `skwir_ui::frames`). Back costs what the search
  cost, each time:

  | hits | search | Back to it |
  | ---: | ---: | ---: |
  | 10 000 | 0.11–0.17 s | 0.11 s |
  | 20 000 | 0.16 s | 0.12 s |
  | 40 000 | 0.26 s | 0.27 s |
  | 60 000 | 0.41 s | 0.56 s |
  | 70 000 | 0.51 s | 0.47 s |
  | 90 000 | 1.5 s | 1.7 s |
  | 100 000 | 1.8–6.1 s | 2.6–5.4 s |

  The machine was shared with a build (load near 10), so a run's two
  columns are compared, not runs with each other. What looked like a
  cliff past 70 000 was mostly that load: profiled (`perf`, 2026-12-15),
  the time grows with each hit, at three places, each fixed apart
  (Built): the search publishing its hits under its locks (`Newest`
  keeping tickets in an ordered set of paths, a result's folder found by
  comparing paths, every walker thread taking one lock to intern a
  name), and the grid measuring every name again at each batch.
- **A search sees only Skwir's changes** while open: what another
  program changes below its root is found at its next walk. A refresh
  (F5, `Shared::rewalk`) takes every result out, then walks: the list
  empties and fills again.

## Decision

1. **A pane keeps the search it left while Back or Forward can reach
   it**: the nearest step of its history on each side that is a search
   (`LocationProvider::searches`, so the shell names no plugin), open,
   with its listing, its order, its cursor and selection as left. At
   most one each side, so two a pane. `App::keep_locations` adds them to
   what the view wants kept; `open_in` takes one through `take_kept`, as
   it takes a column.
2. **Its walk goes on while kept.** A walk still running when the pane
   left goes on to its end, at the priority of work not shown; nothing
   walks again while it is away.
3. **Shown again, it is drawn at once** with what it found, in the
   step's first frame (ADR-163), the cursor where it was left, **then
   found again in place**: a walk that keeps every result (a new
   `Shared::rewalk_keeping`, beside `rewalk`), adds what it finds that
   was not there, updates what changed, and takes out, once whole, what
   it did not find again. The footer says it is searching while it
   does, as it does for a first walk; the rows already there do not
   move unless their order says so. F5 stays a refresh from nothing.
4. **What a kept search lets go**: it is closed when its step leaves
   the history (a new step past it, the history cut), when the pane
   closes or its tab sleeps (`Pane::suspend`, which closes what the
   pane keeps), when the query plugin is turned off (with no trace left,
   `crates/skwir/tests/plugins_toggle.rs` extended to a kept search),
   and after a while unseen (Open questions). Closed, Back walks as today.
5. **What is kept is memory alone**: no cache file, nothing kept past
   the run (ADR-000, 3). Its weight is measured against `just idle-pss`
   and with a search of 100 000 hits kept before this is accepted, and
   said here.

6. **The user's choices** (2026-12-15):
   - A search is kept **ten minutes unseen** at most, its timer begun
     as the pane leaves it, ended as it is shown again.
   - It is kept **whatever its size**, if the weight measured in 5
     allows; else this point is amended with a bound.
   - It is **found again on every return** (3).
   - **Searches alone** are kept: the Trash and Nearby stream too, but
     are cheap to list again.
   - **A search typed again** in the address field, or picked from
     recent searches, that the pane keeps is shown as kept and found
     again in place, as Back shows it.

7. **A bound for all panes** (amended 2026-12-16, the user's choice once
   the weight was measured, Built): the searches every pane keeps left
   hold 200 000 results in all (`workspace::SEARCHES_KEPT_HITS`, about
   300 MiB). Past it, the one left longest ago is let go of first; the
   one left last is kept whatever its size, so the search just left is
   always there for Back; an older one that still fits stays. The search
   shown counts for nothing. No bound for one search: the biggest are
   those Back helps most, a walk again of 100 000 hits taking seconds,
   of 10 000 a tenth of one.

## Built (2026-12-16)

- **Many hits first.** `fs::Newest` keeps by ticket a set of keys, never
  an ordered set of paths; the search's results are found under a folder
  through an ordered index of their paths' components
  (`provider::ByPath`), and by id and path through foldhash maps;
  `entry::interned` asks a cache of its thread's before the lock all
  share; the grid counts a name's lines once by its id
  (`views/grid.rs`, `wrapped`). `bench-check` gains
  `deep1m.name_search_many_us`, a search of `f00` in `bench-data/deep1m`
  (100 000 hits). Measured back to back, the release builds before and
  after, the machine loaded (16 to 21): `name_search_many_us` 688 and
  699 ms before, 392 and 414 ms after (`name_search_us`, 10 000 hits,
  205 to 243 ms before, 202 to 207 ms after); in the window (Xvfb,
  lavapipe, load 22 to 38), 100 000 hits shown whole in 2.8 s before,
  1.96 s after (list), 2.35 s before, 1.80 s after (grid), and the
  grid's measure 683 ms in all before, its longest 85 ms, 142 ms after,
  its longest 16 ms.
- **Kept.** `Pane::keep_only` takes beside what the view wants the
  searches `App::searches_to_keep` names (the nearest step each side
  that `LocationProvider::searches`), each a `SearchLeft` with when it
  was left, pumped with the pane while kept, so its walk goes on to its
  end; one unseen longer than `workspace::SEARCH_KEPT` (ten minutes) is
  let go of at the next sync. `open_in` takes one before any location
  kept (`Pane::take_search_left`), Back, Forward or the same search
  opened again alike, then tells it `OpenLocation::shown_again`, with
  no lock held. `Pane::suspend` and `release_where` (a plugin turned
  off) let go of them.
- **Found again in place.** The query plugin's `shown_again` is
  `Shared::search_again`: unless a run is under way, which goes on, a
  run tells each result it finds again (an id listed replaced in place)
  and, once whole, takes out what it did not tell, by a walk or a
  recheck (`Results::again`, `not_found_again`).
- **Not as decided:**
  - The footer does not say it is searching while it searches again:
    the listing stays whole, as shown (3 said it would).
  - A walk going on while kept runs at the priority it had, not at that
    of work not shown (2).
  - A search by meaning is not searched again in place: its ranking
    stands as its index gave it, and F5 asks again.
- Tested: `crates/skwir/tests/search_kept.rs` (shown whole at once, then
  found again; the nearest each side kept; let go of with the plugin; a
  search opened again is the one kept), and the query plugin's
  `a_search_shown_again_is_found_again_in_place`.
- **Its weight** (5), measured on the release build (Xvfb, lavapipe,
  `bench-data/deep1m`, list view, PSS four seconds after each step, the
  workers' memory given back): a search of 100 000 hits kept while a
  folder is shown, 479.0 MiB, let go of, 322.1 MiB: 157 MiB, what it
  held while shown (478.7 MiB); 10 000 hits, 14 MiB. About 1.5 KiB a
  hit, two at most a pane: across tabs and split panes, a gigabyte held
  for ten minutes. Bounded in all, not each (7): `Workspace::
  bound_searches_left`, after each pane's `keep_only`; tested by
  `the_searches_left_are_bound_across_panes_newest_kept`.
- **A hit made lighter** (2026-12-16), counted by the allocator, headless,
  the same 100 000 hits: 1,550 bytes a hit before, 1,226 after. An
  entry's fields were a map of their own (its keys beside its fields, a
  node with room for eleven), 752 bytes for a stat's nine; their keys are
  now one shape every entry holding the same keys shares
  (`entry::Shape`, interned and kept as the keys are), each entry its
  values alone, 464 bytes. The query plugin kept each path twice (a map
  by path beside the ordered index): the ordered index alone now, the
  paths `by_id`'s, 36 bytes less. Every listing gains the first, a
  folder's too. Left as they were: a field of 48 bytes (40 at best, its
  provenance's type changed where plugins match it: 72 bytes), and the
  listing's room to grow (mimalloc keeps a block shrunk by less than
  half, and the room never written holds no page).
- `frames-check`'s step: Back to the search kept draws it whole in one
  frame (two with slow workers), nothing between. Entering a folder
  from a search with nothing selected flashed the folder's preview
  (PLAN, What is left), in code keeping does not touch (not tried on
  the build before): a setup there until fixed.

## Consequences

- Back to a search is as quick as Back to a folder kept as a column,
  whatever the search cost, and current once its walk in place ends.
- A pane holds up to two more listings while it browses away from a
  search.
- `just frames-check` gains a step: a search, a result's folder
  entered, Back, drawn whole from the first frame, no row drawn twice
  or taken out and put back.
- The time many hits take, which made the first walk slow too, was
  profiled and fixed first (Built), measured by a `bench-check` metric
  for 100 000 hits.

## Amendment 2026-12-28: a sleeping tab keeps its search, and Usage (#62)

Switching back to a tab drew its search, or its Usage view, measured
anew: the tab had slept (ADR-018), which closed what point 4 kept and
cancelled Usage's measuring with the location's work. Asked by
HibernalGlow (#62, with PR #66, which kept results otherwise).

8. **A tab that sleeps keeps the search it shows** as a search left
   (`Pane::suspend`: told it is one as it is shown, `shows_search`, by
   `LocationProvider::searches`), with those it had left: its walk goes
   on, it counts in point 7's bound, and it goes once unseen ten
   minutes, a sleeping tab's too (`Pane::forget_unseen_searches`, at
   each pump). Shown again, it is drawn as it stood, then found again in
   place, as by Back. Point 4's "or its tab sleeps" is withdrawn.
9. **Usage keeps what it measured while its tab is hidden**: its
   measuring lives by `Pane::shown_lifetime`, which a tab's sleep does
   not end, never `location_lifetime`; a tab hidden says so
   (`usage.hide`), and shown again on the folder still measured,
   `usage.scan` keeps it as it stands. Where tabs sleep, it is let go of
   once unseen ten minutes (`SEARCH_KEPT`), as a search left; where they
   stay listed (`core.sleep_hidden_tabs` off), for good, as their
   listings.
   A network folder's measure, made once asked, is kept so too.
10. The setting's description says it: what a search or Usage found is
    kept ten minutes.
11. **A volume about to be let go of takes both with it** (amended
    2026-12-31): Eject and a vault's Lock let go of the searches left
    below it, in every pane, and end what a sleeping tab measures there
    (`App::release`): their walks would keep it busy, unseen.
12. **A search kept is of the hidden files switch as it was opened**
    (amended 2026-12-31): found again, checked after a plan or refreshed,
    it asks for hidden files as when it opened (the query plugin's
    `asked`), and one listed for the other setting is let go of and
    searched anew where it would be shown (`Pane::shown_from`).
