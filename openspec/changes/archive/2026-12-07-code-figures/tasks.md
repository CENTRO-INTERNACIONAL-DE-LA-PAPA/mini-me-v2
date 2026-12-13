# Tasks

## 1. matplotlib in code runs

- [x] 1.1 Add `matplotlib` to `sidecar/pyproject.toml` and update `uv.lock` (`cd sidecar && uv add
  matplotlib`). Verify: `uv run python -c "import matplotlib"` works, and `uv.lock` lists
  matplotlib wheels for Windows, macOS and Linux on CPython 3.14.
- [x] 1.2 In `src-tauri/src/code_runs/on_device.rs`, set `MPLBACKEND=Agg` and `MPLCONFIGDIR` to the
  run's folder. Verify: `cd src-tauri && cargo test` passes, including the existing
  environment test with the two new names.
- [x] 1.3 Measure a run that imports matplotlib and saves `output/test.png`: how long the first
  import takes in a fresh folder, and that no guard refusal fails it. Verify: the time and result
  are reported; if the import takes over about two seconds, pause and agree the shipped font list
  before going on.

## 2. The show-an-image Tool

- [x] 2.1 Add `show_image` in `sidecar/src/mini_me_sidecar/tools/images.py` and to `MODEL_TOOLS`
  and `MODEL_TOOL_NAMES`: takes `asset_id` and an optional `title`, refuses non-image Assets, adds
  an `image` version 1 component `{ title, name }` with the Asset as source. Verify: `cd sidecar
  && uv run pytest` passes.
- [x] 2.2 Offer `show_image` in the code adapter and add the matplotlib sentence to `CODE_RULE`.
  Verify: `cd sidecar && uv run pytest` passes.

## 3. Showing images in the UI

- [x] 3.1 Add `image/svg+xml` to the image types in `src-tauri/src/projects/assets.rs` and update
  the `readImageAsset` comment in `src/api.ts`. Verify: `cd src-tauri && cargo test` passes.
- [x] 3.2 Add `src/components/interactive/image.tsx` and its catalogue line: a card titled with
  the title or name, the image at card width, a click opens the file, an error line when it
  cannot be read. Verify: `npx tsc --noEmit` and `npm test` pass.
- [x] 3.3 Add the "Images" tab to `src/components/files/FilesView.tsx`. Verify: `npx tsc --noEmit`
  passes.
- [x] 3.4 Update the third-party notices (`npm run third-party`) and note the sidecar bundle's
  size difference. Verify: the notices list matplotlib and its dependencies.

- [x] 3.5 Title the image card with its file's name and remove `title` from `show_image`; give the
  card the pin and a menu with Open, Show in folder and Copy image (PNG); let images be featured
  (`FEATURABLE`, the Overview's kinds). Verify: `cd sidecar && uv run pytest`, `cd src-tauri &&
  cargo test`, `npx tsc --noEmit` and `npm test` pass.

- [x] 3.6 Draw one "Show code" card with all of a reply's runs after its other components, in
  `StepComponents`; a run asking for approval keeps its place. Verify: `npx tsc --noEmit` and
  `npm test` pass.

- [x] 3.7 Offer `hand_off` in the code adapter and skip the core's automatic hand-off for code
  Traits; update Coder's and Plotter's descriptions in `builtin.json`. Verify: `cd sidecar && uv
  run pytest` and `cd src-tauri && cargo test` pass.

- [x] 3.8 Offer read_file and read_component in the code adapter and tell it to reuse earlier
  runs' code; let a run take any file of the Conversation as input; name only offered tools as
  likely useful. Verify: `cd sidecar && uv run pytest` and `cd src-tauri && cargo test` pass.

## 4. Check in the app

- [x] 4.1 In Mini-Me Canary, ask Coder "#field-trial.csv plot yield by site as a box plot": the
  reply shows the figure as an image card, and its code under "Show code". Ask Assistant to
  "show #field.jpg": it shows the image card. The Files screen's Images tab lists both images
  and no CSV.

## Workflow follow-up

- Add a line to `CHANGELOG.md`, archive the change and open its PR into `dev`, closing #273.
