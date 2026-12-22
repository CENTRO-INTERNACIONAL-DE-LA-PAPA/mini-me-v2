# Design

## Context

- Start blank calls `create_document(project_id, title)`; the core's `documents::create` writes
  the header (title, the profile's name, the references file, `citeproc` and `nocite` for the
  Mini-Me entry) and an optional body.
- The core renders every document with `quarto render --to typst` in a fresh render folder. It
  refuses a header `template:` key and never copies `_`-names such as `_extensions` from the
  Project (`check_source`, `is_reserved` in `documents/quarto.rs`). That code was written before
  templates existed; this change extends it rather than working around it.
- Quarto's Typst templates (`quarto-ext/typst-templates`, CC0) include `ieee`, an extension with
  a vendored Typst package (`charged-ieee`), so it renders offline. It asks for the TeX Gyre
  Termes font, which Typst does not ship.

## Decisions

- **Templates are titled by their name** (settled by the user), like Start blank.
- **Pick the simplest implementation over fitting the old code** (settled by the user).
- **Templates are data, not code** (settled by the user: adding one must be easy and nothing
  IEEE-specific). Each template is a folder in `src-tauri/templates/<id>/`:
  - `template.json`: `name`, `description` and `format`, the Quarto format its layout provides
    (such as `ieee-typst`);
  - `body.qmd`: the body after the app's header, used when starting from the template;
  - `_extensions/`: the layout's Quarto extension, fonts included;
  - `third_party` in `template.json`: what the folder bundles from others, with licence and
    licence files, which the third-party notices list under "Document templates".
  Adding a template is adding a folder; no code changes.
- **The core owns templates**: `documents/templates.rs` lists the folders and reads one. The
  folder is `src-tauri/templates` in a dev build and the bundled `templates/` resource in a
  release, found as the code runner's script is.
- **Every template has a layout** (settled by the user): text-only templates were dropped.
- **A template menu beside Draft report and Start blank** (settled by the user): a split button,
  shadcn's `ButtonGroup` with a `DropdownMenu`, where picking a template acts at once. The
  `ButtonGroup` file is restyled to the app's round buttons. Drafting uses only the layout (settled by the user): the
  draft is written after the header, so the template's body would sit above Scribe's report.
- **`create_document` takes an optional template id and `with_body`**: the core writes the header
  with the template's `format`, and the template's body when `with_body` (Start blank) and not for
  a draft. A `list_document_templates` command gives the UI each template's id, name and
  description.
- **Rendering**: when a document's header names a template's `format`, the core copies that
  template's `_extensions/` into the render folder and renders `--to <format>`; otherwise
  `--to typst` as today. The Project's own `_extensions` stay reserved, so this opens nothing to
  Project files.
- **The first layout is IEEE**, from Quarto's CC0 Typst template, with its `cite-method: natbib`
  and Typst `bibliography` argument removed so the header's `citeproc` lists references and the
  Mini-Me entry as in any document (checked by rendering a sample), and TeX Gyre Termes in its
  `fonts/`.

## Risks / Trade-offs

- [The vendored IEEE files can drift from Quarto's] → They are pinned in the repo; updating them
  is a deliberate copy.
- [About 400 KB of fonts in the app] → Accepted for an offline layout.
- [The monospace font TeX Gyre Cursor is not bundled] → Code in an IEEE document falls back to
  Typst's monospace font, with a warning in Quarto's output only.
