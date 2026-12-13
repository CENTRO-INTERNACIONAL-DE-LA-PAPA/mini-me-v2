# Design

## Context

- Code runs use the sidecar's own pinned Python (`sidecar/pyproject.toml`, Python 3.14), started
  by the Rust core in the run's folder with an empty environment except `SYSTEMROOT` and `HOME`,
  `TMP`, `TEMP`, `TMPDIR` pointing at that folder (`src-tauri/src/code_runs/on_device.rs`). A
  guard inside Python refuses the network, other programs, writes outside the folder and reads
  in the home and Mini-Me Data folders.
- Every run starts in a new folder, so anything a library caches in `HOME` is rebuilt each run.
- Files a run writes to `output/` become Assets of the reply; their media type is guessed from
  the name, so `.png` is `image/png` and `.svg` is `image/svg+xml`.
- The UI already reads image bytes through `read_image_asset` (PNG, JPEG, GIF, WebP) for
  composer thumbnails, and `fileKind` already sorts `image/*` Assets as images; the Files screen
  just has no tab for them.
- Model Tools live in `sidecar/src/mini_me_sidecar/tools/`; `MODEL_TOOL_NAMES` is what
  prompt-based Traits are offered and what Jev's `tools` question lists. The code adapter
  offers `run_python` and `show_table` (`adapters/code.py`).

## Goals / Non-Goals

**Goals:**
- A code Step can draw any figure matplotlib can, and show it in the reply.
- Any Mini-Me can show an image file of its Conversation.

**Non-Goals:**
- No new protocol event or request: `image` is a new kind over `component.add`.
- No change to how the core stores or attaches files.

## Decisions

- **Sidecar: `matplotlib` as a sidecar dependency.** Code runs use the sidecar's Python, so
  adding it to `pyproject.toml` ships it to every run. It publishes binary wheels for Windows,
  macOS and Linux and needs no system library; task 1.1 confirms the lock resolves CPython 3.14
  wheels for all three. Its licence is PSF-based. Alternative: a separate Python for code runs; rejected as a second
  runtime to ship and update.
- **Core: the run's environment sets `MPLBACKEND=Agg` and `MPLCONFIGDIR` to the run's folder.**
  `Agg` draws without a display, so no window opens and nothing loads a GUI toolkit. Setting
  `MPLCONFIGDIR` keeps matplotlib's configuration and font cache in the run's folder on every
  system: on Windows, Python finds no home without `USERPROFILE`, and matplotlib would otherwise
  fall back to a temporary folder. The core owns the environment, so this lives in
  `on_device.rs` next to `HOME`.
- **Font cache cost is measured, then addressed only if needed.** A new folder means matplotlib
  builds its font list on the first import of each run, scanning system font folders. The first
  task measures that time and checks that the guard's refused reads (such as a font folder under
  home) do not fail the import. Under about two seconds, nothing more is done. Above it, the
  sidecar ships a font list built from matplotlib's bundled fonts, copied into the run's folder.
- **Sidecar: `show_image` in `tools/images.py`, added to `MODEL_TOOLS` and `MODEL_TOOL_NAMES`.**
  It looks the Asset up with `find_asset`, as `show_table` does, checks its media type against
  the same five image types the core reads, and adds the component. The code adapter adds it to
  its offered Tools. Being in `MODEL_TOOL_NAMES` makes Jev's `tools` question list it with no
  routing code change.
- **Core: SVG joins the image types `read_image_asset` serves.** The renderer draws the bytes
  through an `<img>` element from a blob URL; an `<img>` never runs an SVG's scripts, so an SVG
  is as safe to draw as a PNG in all three webviews.
- **UI: `image.tsx` in the catalogue.** It reads its source Asset with `api.readImageAsset`,
  draws it from a blob URL at `max-w-full` inside a `ComponentCard` titled with the file's name,
  and opens the file on click with `useOpenFile`, as table and code-output chips do. A failed
  read shows the card with an error line. `show_image` takes no title: the file's name is the
  title, so the code rule asks for names that say what a figure shows.
- **UI: the image card's header matches the table's.** The pin features it on the Overview, and
  the menu offers Open, Show in folder (as a file's menu in Files) and Copy image. The clipboard
  takes pictures only as PNG, so Copy image draws a JPEG, GIF, WebP or SVG onto a canvas and
  copies the PNG.
- **UI: one "Show code" card, after the reply's other components.** Code and output read as
  a log; the tables, figures and text are what the user came for. `StepComponents` draws the
  other components in order, then one card holding every run, so runs split by a table join one
  card. A run asking for approval stays in its place, where its buttons are seen. Saved-file chips
  stay below the card.
- **Coder decides its own hand-offs.** Its prompt already lists the Mini-Mes to hand off to and
  Jev's recommendation, so the code adapter offers `hand_off` as prompt Traits do, and the core's
  automatic hand-off skips Mini-Mes with a prompt or code Trait. Coder no longer hands a plot to
  Plotter after drawing it.
- **Words tell Coder's and Plotter's output apart: Plotter draws charts, Coder draws figures.**
  Coder: "…from statistics to custom figures", and its code rule says "figure"; Plotter: "Draws
  interactive charts of a data table, from a set of chart types". The Overview labels an `image`
  "Figure". Names stay: the difference is interactive charts from a set against any figure from
  code.
- **Coder reads earlier runs and any file of the Conversation.** The code adapter offers
  read_file and read_component, so it can open the code run behind a figure and reuse it, and the
  code rule says to. A run's inputs are the Conversation's files that read_file can read
  (`results` in the core), not only the message's, so a follow-up or a hand-off can reuse a file
  an earlier reply saved. Jev's likely tools are filtered to those the adapter offers.
- **Core: images can be featured.** `FEATURABLE` in `projects/overview.rs` gains `image`, and the
  Overview's kind list gains an Image label and icon.
- **UI: an "Images" tab.** `FilesView`'s `TABS` gains `{ id: "image", name: "Images" }`,
  filtering by the existing `fileKind`.
- **Code rule:** one sentence added to `CODE_RULE`: draw charts with matplotlib, save them as PNG
  in `output/`, and show the ones worth seeing with show_image.
- **Plot guidelines in the code rule.** `PLOT_RULE`, appended to `CODE_RULE`, tells the model
  how to draw: clear titles and labelled axes with units, scales true to the data, one style per
  reply, a good data-ink ratio, context (data, groups, number of observations), colour-blind-safe
  colours and not colour alone, readable text, 150 dpi or more. It sits in the adapter rather
  than in Coder's instructions so every code Trait's charts follow it.
- **Process ownership:** the core owns the run's environment and reading files; the sidecar
  decides which Tools models get and builds the component; the UI draws it. Nothing new is
  stored beyond the Assets and components already stored.

## Risks / Trade-offs

- [Download size grows] → matplotlib and its dependencies (Pillow, fonttools, contourpy,
  kiwisolver and others) add tens of MB installed; task 3.4 measures the real difference in the
  bundled sidecar and reports it in the PR.
- [First import is slow in a fresh folder] → Measured in the first task; a shipped font list
  removes the rebuild if it matters.
- [Models show images that add nothing] → The tool's form says to show only images that help
  the answer.
- [Figures from code look unlike *Plot*'s charts] → Accepted: matplotlib is for what *Plot*
  cannot draw; *Plot* stays the interactive option.
