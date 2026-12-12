# ADR-093: Models come from providers, the system's own first; the helper is sandboxed; a model pack is the one download

Status: accepted, 2026-10-26, the user's choice
(`docs/indexing-and-ai.md`). Packs built 2026-12-08 (found, verified,
removed, fetched: `skwir_platform::packs`), the AI page that lists them
2026-12-09; the providers, the helper and the gate not built. Amended
2026-12-12: the user's packs off Linux are in the system's folder
(decision 4).
Applies ADR-044 (model providers are code from outside: same rules) and
amends ADR-020's rule that only `map-tiles` makes requests, for one act
of the user's: fetching a model pack. Brought up to date 2026-12-01, the
user's choice: the plugin is `ai` (`models` is the 3D models plugin's id
since 2026-10-13), in a group of its own, AI (amends ADR-153); the core
module keeps its name, `skwir_core::models`. Amended 2026-12-08, the
user's choice: packs are the platform's, the core only glue, and each
plugin offers the packs it needs; then, the same day, Skwir's own copy
of a pack made smaller, its original a second server and the same bytes;
then, 2026-12-09, the AI page listing every pack, with Remove (below,
"Amendments").

## Context

- Phase 7's plan asked for a `ModelProvider` trait (chat with tools,
  embeddings, image understanding, transcription), a lazy local
  runtime, Ollama when detected, and remote APIs only by explicit opt-in
  with a persistent "leaves your machine" indicator, at zero idle cost.
- Harness the environment (principle 4): macOS brings Vision (OCR,
  image feature prints, classification), NaturalLanguage (sentence
  embeddings), Speech, and on macOS 26 the Foundation Models framework
  (an on-device model with tool calling); Windows brings
  `Windows.Media.Ocr` everywhere and, on Copilot+ PCs, the Windows AI
  APIs (Phi Silica, image description, text recognition). Linux brings
  nothing of the kind. On the reference machine Ollama, whisper-cli,
  exiftool, pdftotext and pandoc are installed.
- Skwir's helpers (PDFium, Poppler, MuPDF, GStreamer, libarchive, the 3D
  model helper) show the shape: a program outside `default-members`,
  JSON lines, `--probe` and `--build`, carried in the packages, isolated
  (ADR-031, ADR-039, ADR-045), ending when idle (ADR-060's grammars).
- The reference machine has an Intel iGPU and an NVIDIA eGPU; the rule
  is no tuning for the machine measured.
- ADR-044: private folders never reach code from outside; an agent's
  call is checked and its answer redacted. ADR-082 and ADR-086: a
  secret is typed by the user alone and kept in the keyring.

## Decision

1. **`skwir_core::models`:** tasks (`TextEmbedding`, `ImageEmbedding`,
   `Chat`, `Ocr`, `Speech`, `Describe`), a `ModelProvider` registered by
   the `ai` plugin per backend with what it offers now, a `Reach`
   (`Local` or `LeavesMachine { service }`) said in every answer, and
   one gate every call goes through (`Models::call`): it refuses a
   private path, records what left the machine, and, run as an agent,
   asks the user before a call that leaves ("An agent asks to send … to
   …", `App::ask`).
2. **Providers, in the settings' order per task:** the system's own
   (`system`: Apple's and Windows' frameworks, compiled only until the
   machines exist), installed programs and services (`ollama` when its
   local API answers, never started by Skwir; `tesseract` and
   `whisper-cli` on `PATH`, run in the sandbox), Skwir's helper
   (`helper`), a remote service (`remote`). Automatic means local only.
   Each task's setting (`ai.text`, `ai.chat`, `ai.vision`, `ai.ocr`,
   `ai.speech`, `ai.describe`) can also be Off.
3. **The helper, `skwir-infer-worker`:** ONNX Runtime, llama.cpp and
   whisper.cpp in one program (split by runtime behind the same protocol
   if its size or start says so); JSON lines with ids, pixels and PCM in
   scratch files as pages travel today, streamed `delta` and `segment`
   notifications, `$/cancel`; sandboxed as a plugin from outside (the
   models folders read-only, its scratch folder, no network, dies with
   Skwir); exits a minute after its last call; CPU by default, a GPU only
   through a mechanism that holds on any vendor (llama.cpp's Vulkan
   backend, ONNX Runtime's default provider), never by a driver's name;
   `--probe`, `--build`; carried by the AI group's package, `skwir-ai`
   (ADR-153's rule 8, ADR-041's amendment of 2026-11-28), and listed in
   the packages' file lists; notices made.
4. **Model packs:** a folder `skwir/models/<id>/` under the user's or
   the system's data folders (off Linux the user's alone, in the
   system's folder for what Skwir keeps installed, `folders::installed`,
   amended 2026-12-12), with `model.toml` (id, title, task,
   format, dimension, languages, licence, source, sha256 and size per
   file, layout version) and the files; the repository's catalogue
   (`tools/models/catalogue.toml`) is what packages are built from and
   what `ai.fetch` reads. Packages may carry packs. A pack changes what
   the helper can answer, never what Skwir does.
5. **The one download.** `ai.fetch {pack}`, and the AI page's Fetch,
   download a catalogued pack from its URL when the user asks, show
   progress, verify the hash, and are the one use of the network beside
   map tiles and update notices (ADR-142); nothing a file names is ever
   fetched. `AGENTS.md`'s network rule names it once built.
6. **What leaves the machine:** a remote provider is chosen per task in
   Settings (`ai.remote.url`, `.name`, `.model`; the key in the
   keyring, typed by the user alone); while any task's provider leaves,
   the toolbar shows a persistent indicator named for the service, with
   the AI page and the log (`ai.log`: when, to whom, how many bytes,
   which files by name, never the content) behind it. An agent's
   call that would leave is asked first; a private path is refused
   before anything is sent.
7. **Prompts and answers.** File names and contents are untrusted in
   every prompt, wrapped as data; instructions come from the plugin's
   source. An answer is data: a suggestion, a plan's step, a query's
   pills; it never runs a command (ADR-095).
8. **A group of its own, AI** (`ai`, amending ADR-153's table: "Ask
   models to suggest tags and descriptions, sort files into folders and
   read searches in your own words"): the `ai`, `suggest`, `organize`
   and `agent` plugins, each off by default, so the group's switch on
   brings none until ticked (ADR-153's rule 2) and turning it off ends
   every use of a model at once. What finds files stays in Finding and
   overview (`index`, `fulltext`, `semantic`, whose static tier needs no
   provider) and the cleaners in Power tools: switching AI off never
   turns search off.

## Consequences

- The `plugins_toggle` snapshot gains model providers; disabling the
  `ai` plugin withdraws every provider and ends the helper, and its
  group's row in `every_plugin_built_in_names_its_group` is added.
- Ollama and the system's frameworks cost Skwir nothing; the helper
  costs a process while it runs and nothing after.
- The remote's key follows ADR-082's secrets: in the keyring, never a
  setting's value, never an argument.
- macOS and Windows providers are compiled only (`docs/PORTING.md`,
  `docs/HELP-WANTED.md`) until someone runs them.
- The candidate models (`docs/indexing-and-ai.md`, "Model packs") are
  measured by `skwir-bench embed` and `images` before any is the
  catalogue's default; licences are checked by `just deny` and the
  notices.

## Amendments

### 2026-12-08: packs in the platform, each plugin offering its own

The user's choice, when the first pack was needed (the `semantic`
plugin's static model): what finds, checks and fetches a model is one
module both the search by meaning and the `ai` plugin use, and it is
the platform's, not the core's, whose network layer there is none.

1. **`skwir_platform::packs`** (its feature `packs`) finds a pack in the
   user's data folder, the system's, then what a package carries beside
   the program (`share/skwir/models`), the first whole one (its files
   there at their sizes); one whose manifest names another layout, an
   id not its folder's or a path out of the pack is left out. `verify`
   checks its files' hashes; `remove` removes a pack from the user's
   folder alone, never one the system or a package put elsewhere;
   `Pack::fingerprint` tells one model's vectors from another's.
2. **The core is glue:** `skwir_core::models` keeps decision 1 (tasks,
   providers, the gate every call goes through); it neither finds, reads
   nor fetches a pack.
3. **Each plugin offers its packs:** a manifest compiled into the plugin
   that needs it, its files' addresses pinned to a revision with their
   sizes and hashes (the `semantic` plugin's,
   `crates/plugins/semantic/packs/`). The repository's catalogue
   (decision 4's `tools/models/catalogue.toml`) and `ai.fetch` are
   replaced by each plugin's own Fetch (`semantic.fetch`…), which the AI
   page lists with every pack found.
4. **The one download** (decision 5) stands, made by the plugin that
   offers the pack when the user asks, through `packs::fetch` and the
   platform's HTTP client (`Http::download`: streamed to the disk,
   redirects followed but never from `https` to `http`, a server silent
   for 30 s given up, a cancel seen within a quarter of a second); each
   file checked against its size and hash as it comes; the pack put in
   place once whole, nothing left of a fetch that failed. `AGENTS.md`'s
   network rule names it once a plugin fetches.

### 2026-12-08: Skwir's copy of a pack, made smaller; its original the second server

The user's choices, once the static model was chosen (ADR-094 as
amended): its vectors are 256 int8 columns, the pack offered is Skwir's
own copy made smaller, and the original stays one click away, with the
same bytes either way.

1. **A pack made smaller** (`packs::Made`, its manifest's `[made]`):
   made from its original (`[made.from]`, the authors' manifest, its
   files pinned to a revision with their sizes and hashes) by
   `packs::shrink`: the original's tokenizer copied unchanged; the first
   `columns` of its matrix kept, each row as int8 with one f32 scale (the
   largest magnitude over 127, each value divided by it, rounded half to
   even, kept within ±127, in IEEE single precision; a row whose scale is
   0 kept as zeros); a safetensors file of an `I8` tensor and an `F32`
   one, laid out as the safetensors library writes them (checked: its
   0.8.0 writes the same bytes). Every step is exact: the same original
   makes the same bytes wherever it is made, and the pack's own hashes
   check a copy made here as they check Skwir's. The embedder reads such
   a matrix by offset as before, a row at a time, each value its integer
   times its row's scale (the scales, 4 bytes a token, held).
2. **The licence** (Apache-2.0's section 4): a pack made smaller holds
   the licence's text (`LICENSE`, carried by the platform) and a notice
   (`NOTICE`) saying what it is made from, what was changed and how, and
   the original's files by their hashes. A pack is made only from an
   original under a licence whose text Skwir carries (Apache-2.0 alone
   today); its manifest's check refuses any other.
3. **Two servers, one way after.** Skwir's copy is a release of its own
   in `skwir-org/skwir-models` (one a pack, tagged by its id:
   `https://github.com/skwir-org/skwir-models/releases/download/<id>/<file>`);
   the original is its authors' repository. `packs::fetch` reads as the
   plugin's setting says (`semantic.source`): Skwir's copy (`skwir`, the
   default), falling back to the original where it cannot be had (no
   answer, an error, a server that stalls, a file not of its pinned size
   or hash); or the original alone (`original`). An original read is made
   smaller in the fetch's staging folder, then thrown away. Whichever was
   read, the pack is checked against its own pinned hashes, then put in
   place. A cancel, or a file that could not be written here, never falls
   back. What the fetch tells as it goes (`packs::Fetched`) names its step
   (Skwir's copy, the original, making), the server read (its host) and,
   once it fell back, why: the window says which server it reads.
   Every address is `https`, a redirect never leaves it (decision 4 of
   the amendment above), and nothing else is asked of either server.
4. **The check, `just models-check`** (`skwir-bench models`): fetches
   each offered pack's original into `~/.cache/skwir-tests/models` once,
   makes the pack with the platform's code, checks it against the hashes
   its manifest pins, and leaves what its release holds in
   `skwir-models/<tag>/`, to upload. Run when a pack's manifest, the
   shrink or the notice changes: a change that alters the bytes is a new
   pack (a new id, a new release), never a release replaced. With
   `--fetch skwir` (or `original`) it fetches the offered pack instead, as
   the plugin does (`fetch::from_servers`), from the real servers into
   `fetched/` there, and fails where Skwir's copy fell back.

### 2026-12-09: the AI page

The user's choice, for the review since 0.9.2: the first amendment's
point 3 promised that the AI page lists every pack found; until then no
page did, and a pack once fetched could not be removed from the window.

1. **A page of its own,** AI (`page::AI`, after Index), its first
   section Models (`section::AI_MODELS`): what a model does, what it
   takes and whose folder it is in (the user's, the system's, what
   Skwir's package carries: `packs::Place`, `Pack::line`). Every pack
   found is listed, read on a worker (when the dialog opens, when the
   page is shown, each time it is listed, when another list of the page
   moves: a read asked while one runs is made after it), never on the
   window's thread; the Index page keeps its own line of the model the
   index of meaning needs. A pack made for a task this Skwir does not
   know says so, never the manifest's id for the task.
2. **Each plugin lists the pack it uses,** on a line of its own
   (`semantic.packs`: its Fetch where the pack is not there, how it
   stands), which says the pack's id. The window lists the other packs
   (`packs.list`, "Models not in use") by those ids alone: it names no
   plugin (`docs/invariants/shell.md`), and a pack whose plugin is off
   is still listed. That list is declared while it has a line, and told
   changed as another line comes to say a pack or stops. Its commands
   are `packs.*`, reserved to Skwir (`manifest::RESERVED`): `models` is
   the 3D models plugin's id.
3. **Remove is a command** (`semantic.remove`, `packs.remove`; an
   agent's call is asked first), offered only on a pack in the user's
   own folder; one the system or a package put elsewhere says whose it
   is and has none, and the command refuses it. In the window it asks
   first as Restore all does: a first click says under the line what
   removing it frees and that it must be fetched again, a second removes
   it. Never one being fetched, by this Skwir or another: the removal
   takes the fetch's hold until the pack is gone
   (`packs::begin_removal`), and a pack is put aside (into
   `.removing-<id>`, made as the removal begins, so that a fetch
   meanwhile says the pack is being removed) before it is removed, so a
   file held open (on Windows) leaves it whole. Another Skwir using the
   pack is not asked, and looks for no pack while it has one: it finds
   the pack gone once it reads the model again after letting go of it
   unused, says the model could not be read and offers Fetch.
4. **The plugin using a pack removes it,** letting go of it first: its
   model and what is read of it, its indexes, what the harvest hands
   them. It then looks for it again (one the system put there is used in
   its place); no look meanwhile adopts the pack, no fetch begins, and
   its line says it is being removed. Its line offers Fetch again
   after, and it does not ask again that start whether to fetch it. The
   window hands the removal of a pack a plugin's line says to that
   line's Remove; one two lines say (two plugins turned on using it)
   `packs.remove` refuses to remove. That rule is reached by no line of
   the window yet: the list of models not in use never shows a pack a
   line says, and a plugin's line removes its pack by its own command.
   Once a second plugin uses packs, a plugin's Remove must ask the other
   lines first. The vectors made with the pack stay, kept by its
   fingerprint: fetched again, they are used again and counted in the
   index's room; the first run of another model removes them. Remove's
   description says so; no command forgets them otherwise.
5. **No plan, no undo:** a pack is Skwir's data, not the user's files,
   as its fetch writes no plan; removed, it is fetched again.
