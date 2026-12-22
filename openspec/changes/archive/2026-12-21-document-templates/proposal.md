# Proposal

## Why

Every document gets the same layout, so a paper for a venue with its own style, such as IEEE,
cannot be written in Mini-Me (#81). Templates give a document a ready layout, and a starting
structure when the user starts it themselves.

## What Changes

- A template is a layout (a Quarto format the app bundles with its fonts) and a starting body.
  Each one is a folder of data in the app, so adding a template needs no code.
- Draft report and Start blank each get a menu button beside them listing the templates; picking
  one acts at once. Drafting with a template gives the document its layout, and Scribe's report
  is the body. Starting with one gives the document its layout and body, titled after the
  template.
- A document whose header names a template's format previews and exports in that layout; every
  other document keeps today's layout. Layout files in a Project are still refused.
- The first template is IEEE paper, from Quarto's CC0 Typst template, with TeX Gyre Termes.

Out of scope:

- User-made or shared templates, and templates without a layout.
- Scribe following a template's sections when drafting.
- Asking for a title: the user renames the document afterwards.

No new external service, credential or cost.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `documents`: templates and layouts, and a template choice for Draft report and Start blank.

## Impact

- Templates: one folder each in `src-tauri/templates/`, bundled as a resource.
- UI: `src/components/documents/ReportPanel.tsx`, `src/components/chat/ChatView.tsx`,
  `src/components/shell/ThirdPartyView.tsx`, `src/api.ts`, `src/protocol/types.ts`.
- Rust core: `documents/templates.rs` (new), `create_document` and `list_document_templates`,
  `documents::header` (the format line), `documents/quarto.rs` (copies a template's layout into
  the render folder and renders to it), `tauri.release.conf.json`.
- Third-party notices: what each template bundles, listed in its `template.json`.
- No protocol, storage or migration change.
