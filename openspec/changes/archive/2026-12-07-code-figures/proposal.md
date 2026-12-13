# Proposal

## Why

A code Trait cannot draw a chart: the code runner has no plotting library, so results stay as
printed text or tables. *Plot*'s interactive charts cover a set of templates and the marks the
chart description allows, but researchers also need figures those cannot express, such as ROC
curves with bands, residual diagnostics, multi-panel layouts or publication-ready figures for
documents. Closes #273.

## What Changes

- The Python that code runs use ships `matplotlib`, drawing headless, with its configuration and
  font cache inside the run's own folder.
- A new Interactive Component kind, `image` version 1, shows a PNG, JPEG, GIF, WebP or SVG file
  of the Project inline in a reply, with its name.
- A new Tool with a form for models, show-an-image (`show_image`), shows an image file of the
  Conversation by its ID as an `image` component. It is offered to every prompt-based Trait, as
  show-a-table is, and to code Traits next to run Python and show-a-table.
- The code adapter's instructions tell the model to draw charts with matplotlib, save them as
  image files and show the ones worth seeing with show-an-image.
- The UI can read SVG Assets as images too, not only PNG, JPEG, GIF and WebP.
- The Files screen gets an "Images" tab next to All files, Data, Documents and Mini-Me outputs,
  listing the Project's image files: figures saved by code, charts saved with "Save to Files"
  and uploads.

Out of scope:
- Code Traits writing chart descriptions for the `chart` kind (a show-a-chart for models).
- Any change to *Plot* or its templates.
- Interactive Python plotting (plotly, tkinter, qt).

New dependency: `matplotlib` in the sidecar's Python, which adds to the app's download size and
its third-party notices. No new external service, credential or cost.

## Capabilities

### New Capabilities

None.

### Modified Capabilities
- `code-runs`: the fixed packages include matplotlib, drawing headless inside the run's folder.
- `code-traits`: the code adapter offers show-an-image as well.
- `tools`: a show-an-image Tool for the `image` kind.
- `tool-use`: prompt-based Traits are offered show-an-image.
- `routing`: Jev's tool options include show-an-image.
- `interactive-components`: the `image` kind.
- `assets`: SVG images can be read for drawing; the Files screen filters images.

## Impact

- Sidecar: `pyproject.toml` and `uv.lock` (matplotlib), a show-an-image Tool in
  `sidecar/src/mini_me_sidecar/tools/`, `MODEL_TOOL_NAMES`, and the code adapter
  (`adapters/code.py`).
- Rust core: the code run's environment (`src-tauri/src/code_runs/on_device.rs`) and the image
  media types it reads (`src-tauri/src/projects/assets.rs`).
- UI: a new `image` renderer in `src/components/interactive/`, the catalogue, and the Files
  screen's tabs (`src/components/files/FilesView.tsx`).
- Third-party notices (`npm run third-party`).
