# ADR-002: UI budgets revisited after Phase 2

Status: accepted, 2026-09-18. Decision 1 amended by ADR-033 (2026-10-04):
the idle budget counts Skwir's own share, without the GPU driver's code.

## Context

Phase 2's GPUI shell missed two ADR-000 budgets: first frame 143 ms (budget
100 ms) and idle RSS 143 MB (budget 100 MB).

**Memory**, from `/proc/<pid>/smaps_rollup`, idle on a 5-entry directory:

| Measure       | Baseline | Vulkan drivers of present vendors only |
|---------------|---------:|---------------------------------------:|
| RSS           |   143 MB |                                 104 MB |
| PSS           |   100 MB |                                  75 MB |
| Private dirty |    25 MB |                                  21 MB |

Our heap (`RssAnon`) is about 25 MB; the rest is file-backed code. The Vulkan
loader loads every installed ICD when GPUI enumerates devices: here NVIDIA and
Intel (in use) plus radeon, nouveau, llvmpipe (with a 30 MB LLVM), and ARM SoC
and Windows drivers. Restricting it to the vendors in
`/sys/class/drm/card*/device/vendor` saves 39 MB of RSS. What remains is the
NVIDIA user-space driver (about 38 MB, shared with the compositor) and our
touched code pages.

**First frame.** About 100 ms pass inside GPUI before our callback; `strace`
shows 384 font files opened meanwhile. On Linux, gpui 0.2.2 builds
cosmic-text's `FontSystem` synchronously, parsing every system font
(`todo(linux) make font loading non-blocking`). Our window open and first
render take about 40 ms.

## Decision

1. **Memory is PSS, not RSS.** Pages shared with the compositor and other GPU
   clients are not Skwir's cost. Budget: 100 MB PSS, idle, default plugins.
2. **Vulkan drivers load only for present vendors.** Before any GPU work,
   `skwir` sets `VK_LOADER_DRIVERS_DISABLE` for ICDs whose hardware is absent
   (PCI vendor in sysfs). It never overrides a value the user set, and never
   disables a present vendor's driver or virtio in a VM, but for a vendor
   whose every card sleeps with no screen on it (amended 2026-12-14, issue
   #43: a hybrid laptop's RTX 2060, runtime-suspended, was woken by its
   driver's enumeration, 1.9 s before the first frame, for gpui to draw on
   the Intel GPU the compositor uses). Asleep, a card draws no screen, so
   it is not the compositor's; its kernel's power state and its outputs'
   last-detected status are read, neither of which wakes it. Its driver
   stays where every card sleeps, where a GPU is asked for (`DRI_PRIME`,
   `MESA_VK_DEVICE_SELECT`, `__NV_PRIME_RENDER_OFFLOAD`,
   `__VK_LAYER_NV_optimus`, gpui's `ZED_DEVICE_ID`), and when drawing in
   software, where the card awake could not draw. Where the display does
   not say which GPU the compositor uses, gpui tries a discrete one first:
   there, one asleep is left for the GPU awake. Drivers go by vendor:
   two cards of one vendor (an AMD laptop's two GPUs) keep it. The filter is
   Skwir's alone (amended 2026-12-04): a program it starts, the terminal
   panel's shell included, gets the environment Skwir was started with
   (`process::set_own_variables`). Inherited, it left a game started from
   Skwir no software driver to fall back to, and no driver for a card
   Skwir did not see. A file or a link opened goes to the desktop's
   opener (`xdg-open`, a Mac's `open`) started as every program is, not
   through the `open` crate, which starts it with Skwir's whole
   environment (amended 2026-12-05). The filter is set once, at the start
   of `main`, before any thread exists. The `skwird` engine a search
   starts is told to leave it out too (`skwird-client`'s
   `Find::leave_out`, skwird 8bcefbd). One start keeps it: what gpui's
   own opener starts, which Skwir does not call. Where no GPU can draw
   the first window (amended 2026-12-05, issue #34: Intel's HD Graphics
   2000 has no Vulkan driver, and its OpenGL lacks the compute limits
   gpui asks for, so lavapipe, filtered out, was the one renderer that
   could), Skwir starts again in place on Linux, once, asking to draw in
   software (`rendering::SOFTWARE`, which a user may set too there): the
   filter then keeps lavapipe, and `LIBGL_ALWAYS_SOFTWARE` gives OpenGL
   llvmpipe, both Skwir's own variables, as is the request Skwir made
   (a user's own stays in what Skwir starts). Once that window drew, the
   cache remembers the machine as it is, on that display (its cards, its
   Vulkan drivers, the display it was shown on, its kernel and NVIDIA's
   module), never from another machine's display (over SSH, an X display
   named with a host), and later starts draw in software at once: only
   the very first start ever starts twice, which loses what it was asked
   by the bus (a dialog, a Show in Folder) that once. Set to `0`, the
   variable keeps software out, and the info log says when Skwir draws
   in software, why, and which file remembers it. A window that still cannot
   open is said as before.
3. **The first frame is split.** Total on the reference machine: 150 ms until
   the toolkit loads fonts lazily (tracked upstream), then 100 ms again. Our
   share, from the GPUI callback to the first painted frame: under 50 ms.

## Consequences

- Supersedes those two rows of ADR-000's table.
- No `skwir-bench` check: both are measured by hand at each phase gate until
  the UI has a startup harness (Phase 8).

## Amendments

### 2026-09-19: the idle memory gate

Reference machine (NVIDIA plus Intel, Wayland), release build, four-file
synthetic directory, idle for seven seconds:

| Build                                            | PSS    | PSS anon |
|--------------------------------------------------|--------|----------|
| dc3e4be (before the 2026-09-19 work)             | 118 MB | 43 MB    |
| f222bcf (after: readers, media, previews, usage) | 120 MB | 43 MB    |

The gate stays 100 MB PSS. That day's work added about 1.5 MB; the excess
predates it. Anonymous memory grew from about 25 MB to 43 MB, and the vendor
filter keeps the nouveau and Intel ICDs on a hybrid machine.

Owning the gate means profiling the 18 MB of anonymous growth (`heaptrack`;
since ADR-011 on a `--no-default-features` build, so heaptrack sees glibc's
malloc) and, per contributor, shrinking it or budgeting it in a new ADR with
the reason. Until then `docs/PLAN.md` reports the gate open, and no status
note restates the number without a back-to-back comparison with the previous
commit under identical conditions.

Closed by ADR-033 (2026-10-04), which budgets the build as it stands.

**Measurement caveat.** PSS splits a shared page among the processes mapping
it. About 60 MB of the idle footprint is the NVIDIA driver and its LLVM,
shared with the compositor and every GPU client. The same binary read:

| Desktop state             | PSS    | Heap share | Binary share |
|---------------------------|--------|------------|--------------|
| Several GPU clients alive | 120 MB | 25.6 MB    | 25.4 MB      |
| Quiet desktop             | 162 MB | 25.6 MB    | 25.4 MB      |

Compare builds back to back under the same desktop state, and report the heap
and binary mappings beside the total.

### 2026-10-04: the first frame

Reference machine, Hyprland on the NVIDIA eGPU, release build, warm caches:
116–169 ms over nine starts (median 146 ms), three above 150 ms. Breakdown,
from the shell's log and timers placed in gpui:

| Stage                                                    | Time     |
|----------------------------------------------------------|----------|
| Our `main` until gpui starts                             | 3 ms     |
| Fonts (fontdb reads 338 files, warm page cache)          | 7 ms     |
| GPU context (`BladeContext::new`), nearly all NVIDIA driver | 58–95 ms |
| Ours: window surface and swapchain                       | 13 ms    |
| Ours: shader                                             | 3–4 ms   |
| Ours: pipelines                                          | 7–14 ms  |

Fonts no longer cost 100 ms. Our surface and pipelines were built twice: the
renderer started transparent, then the window set itself opaque. With only
Intel's driver visible the whole first frame read 36 ms.

Two vendored gpui patches:

- 0013: the Wayland renderer starts with the window's transparency, so
  surface and pipelines are built once (about 10 ms).
- 0014: the GPU context is created on a thread while the fonts and the
  display connection are set up (about the fonts' 7 ms).

Ten warm starts of each build, alternated back to back on a quiet machine:

| First frame | Before   | After    |
|-------------|---------:|---------:|
| Median      | 134.6 ms | 114.5 ms |
| Maximum     | 144.9 ms | 131.0 ms |

Our share read 28–56 ms over thirteen starts: the 50 ms holds on most starts,
not all. The budgets are unchanged.

The GPU is the environment's choice: Blade takes the first device the Vulkan
loader lists, in the order Mesa's device-select layer gives (`DRI_PRIME`,
`MESA_VK_DEVICE_SELECT`). Picking the integrated GPU would start faster on
this machine and is not done (AGENTS.md, "No tuning for the machine it was
measured on").

### 2026-12-13: the system's fonts read as they are needed

Issue #43: a window waited seconds after a boot where thousands of fonts are
installed. gpui's Linux text system read every font of the system before the
first window (fontdb's scan: each file opened and its tables parsed), which
the 7 ms above measured warm. Cold, each file is read from the disk first:
here, 375 files and 123.8 MiB before the first frame.

Vendored gpui's patch 0104 reads them as fontconfig's index names them, as
they are needed: a family's files once it is asked for, a file drawing a
character once a line holds one no font read draws. Where fontconfig's
library does not open, every font is read as before. One release build,
fontconfig hidden from it (every font read) against fontconfig, five starts
of each, cold (the font files dropped from the page cache) and warm
alternated, Xvfb and lavapipe, NVMe, in two rounds:

| First frame, median | Every font read | Read as needed |
|---------------------|----------------:|---------------:|
| Cold                | 304, 352 ms     | 127, 160 ms    |
| Warm                | 117, 144 ms     | 115, 159 ms    |
| Font files opened   | 375             | 5              |
| Read, cold          | 123.8 MiB       | 13.7 MiB       |

What cold fonts cost, 187 and 208 ms here (cold less warm), is down to 12 ms
or less. Warm, one round was 2 ms faster and the other 15 ms slower, within
what five starts tell apart: not measured alone, fontconfig's configuration
is now loaded before the first window, the 375 files the scan read here no
longer.
Fontconfig's own caches (202 files, 3.5 MiB) were not dropped, as a boot
would. The budgets are unchanged.

Measured alone the next day, loading fontconfig's configuration (`FcInit`:
its files parsed, the caches of its folders of fonts read; 2,509 fonts
listed) took 12 to 40 ms of the window's thread in five warm starts of a
release build on a loaded machine, 13 ms where it was quieter, before the
first window. Since 2026-12-14 it is loaded on a thread of its own as the
text system is made, and the fonts ranked there for the window's language
(patch 0104): in eleven starts the window's thread first asked for it 20
to 244 ms after the start and waited for it 7.5 ms at most, under 0.1 ms
in nine. Opening fontconfig's library is the thread's too: with the seven
it needs, 4 to 7 ms warm, 26 to 41 ms with their files out of memory. The
first frame was not compared: the machine's load moved it more than this.

A script the window's languages are not written in (a folder's Thai names)
had the fonts ranked for its language on the window's thread the first
time a line held it, 3 to 20 ms a language, once in a run; ranked on a
worker with the line laid out again, the name would have been drawn twice
(ADR-163). Since 2026-12-14 (the user's choice; ADR-120, decision 9), what
the window's lines holding them would do is done where a listing's names
are keyed, before the folder is shown: the characters no font read draws
have their languages ranked and the files drawing them read there, one
after another as lines lay them out, so that the file read for one spares
those it draws too (`skwir_core::glyphs`, gpui's
`TextSystem::prepare_characters`); a preview's text on the worker reading
it. On a folder of 18 names in eight scripts, its first visit after a
start in a folder of Latin names, eight starts of each alternated
(release, Xvfb and lavapipe, no build running; before is the same build
with nothing installed to prepare; every draw timed, whatever started it;
medians in brackets): the window's thread spent 28 to 41 ms on the visit
(34), 41 to 54 before (45). Its longest draw took 8 to 15 ms (12), 25 to
31 before (29; 59 once): the folder's own, which before laid out 199 lines
in 20 to 24 ms (42 once), ranking three languages and reading three files
there (11 to 15 ms) and shaping the lines holding them twice, and now lays
out 194 in 3 to 7 ms; the fonts read were the same, 83 faces. The window
changes 21 to 32 ms after the folder is asked for, 3 to 8 before, the
worker ranking the window's three languages first (Japanese, Hebrew, Thai;
12 to 17 ms in all); the folder is on screen 40 to 51 ms after (43), 31 to
42 before (40; 72 once). gpui's own measure of a frame
(`ZED_MEASUREMENTS`) gave 8 to 10 ms before in three starts of eight: the
folder was drawn there as Return's release was dispatched
(`Window::dispatch_key_event` draws a window that changed), which it does
not time; 29 to 33 ms in the five others, 13 to 19 after. Looking at every
character at once against the fonts read before ranked six languages,
Korean and Chinese for characters the font read for Japanese draws, Hindi
for those the one read for Thai draws, and the window changed 36 to 41 ms
after the folder was asked for (four starts). What the window lays out
unprepared (a name typed) is ranked there, as before.

Since 2026-12-15 (ADR-120, decision 9 amended), the languages are ranked
in rounds, as many at once as there are cores but one, and the characters
are looked for in the faces read with the text system let go of; a few
names bringing no character new are passed on where they are sent, others
made ready on a worker. Measured the same way on a folder of 21 names in
20 scripts, against the build of the day before (six starts of each
alternated, then four of each with the cores bounded by `taskset`;
medians in brackets): on twenty cores, fifteen languages ranked at once,
each sort 7 to 10 ms (3 to 5 alone), the fonts ready in 11 to 14 ms (12)
where six languages one after another took 24 to 28 (26); the window
changed 16 to 22 ms after the folder was asked for (20), 35 to 40 before
(37), and its longest draw took 7 to 10 ms (8), 20 to 24 before (22):
before, a draw waited for the text system, held while the characters were
looked for in its faces. On four cores, nine languages, three at once:
ready in 23 to 25 ms (24) against 22 to 29 (23), the window changing 27
to 31 ms after (29) against 34 to 40 (36). On two, six one at a time as
before: ready in 37 ms against 25, the window drawing meanwhile, and
changing 40 to 41 ms after against 41 to 42. The folder of eight scripts
again against nothing prepared (six starts of each): the window's thread
spent 27 to 35 ms (29) against 41 to 52 (44), its longest draw 8 to 12
(9) against 25 to 35 (29); six languages ranked at once in 9 to 10 ms,
the window changing 15 to 23 ms after (20), 6 to 8 before, and the
folder on screen 24 to 44 ms after (36), 35 to 48 before (40).

What Skwir draws itself reads the system's fonts the same way since
(`skwir_platform::system_fonts`, the same day): a drawing's text in a
preview, a book's page, a print job's faces. Each reads the families it
names and, for a character none of those draws, the file of the first font
drawing it as fontconfig ranks them for the character's language (ranked
once a language, as Pango ranks them, as the window does since 2026-12-14),
into one database a process that only grows; a generic family (`serif`,
`monospace`) is the one the user's configuration chooses, the one fontconfig
matches it to, where fontdb took the first family its configuration files
prefer, installed or not. Both read through fontconfig's configuration of
the process, loaded once. Before, the first of them read every font on its
worker, the scan above, which also gave a print job's
helper the folders to find its fallbacks in: fontconfig's list of files
gives them now. Where fontconfig's library does not open, and on macOS and Windows
(fontdb's scan of their font folders), every font is read the first time one
is asked, as before.
