# ADR-093: Models come from providers, the system's own first; the helper is sandboxed; a model pack is the one download

Status: accepted, 2026-10-26, the user's choice
(`docs/indexing-and-ai.md`). Packs built 2026-12-08 (found, verified,
removed, fetched: `skwir_platform::packs`); the providers, the helper and
the gate not built.
Applies ADR-044 (model providers are code from outside: same rules) and
amends ADR-020's rule that only `map-tiles` makes requests, for one act
of the user's: fetching a model pack. Brought up to date 2026-12-01, the
user's choice: the plugin is `ai` (`models` is the 3D models plugin's id
since 2026-10-13), in a group of its own, AI (amends ADR-153); the core
module keeps its name, `skwir_core::models`. Amended 2026-12-08, the
user's choice: packs are the platform's, the core only glue, and each
plugin offers the packs it needs (below, "Amendments").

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
   the system's data folders, with `model.toml` (id, title, task,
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

