# Tasks

Tests: `_extensions` is added to the existing reserved-names test in `documents/quarto.rs`,
guarding that a Project's own layout is never copied into a render (testing skill, safety). The
rest is UI and content.

## 1. Templates as folders

- [x] 1.1 Add `src-tauri/templates/<id>/` (`template.json`, `body.qmd`, `_extensions/`), `documents/templates.rs` (list, read) and the `list_document_templates` command, make `create_document` take an optional template id and `with_body`, find the folder in dev and release builds, and bundle it in `tauri.release.conf.json`; verify with `cargo test` and `npx tsc --noEmit`.

## 2. Layouts

- [x] 2.1 Make `documents::header` write a template's `format`, and the render copy that template's `_extensions/` into the render folder and render `--to <format>` when the header names it, with `_extensions` added to the reserved-names test; verify with `cargo test`.
- [x] 2.2 Add `src-tauri/templates/ieee-paper/` with Quarto's `ieee` extension (CC0), without `cite-method: natbib` and the Typst `bibliography` argument, TeX Gyre Termes in its `fonts/`, and a body (Introduction, Related work, Method, Results, Conclusion); verify a sample renders offline with `quarto render --to ieee-typst` in two columns and the Termes font, listing Mini-Me under References, then in the app: a document from IEEE paper previews in two columns and its PDF export matches.
- [x] 2.3 List what a template bundles under `third_party` in its `template.json`, and add those to the third-party notices under "Document templates"; verify the notices script reads them, then in a release build: they show in Settings → About → Third-party Software.

## 3. Choosing a template

- [x] 3.1 Add shadcn's `ButtonGroup`, and put a template menu beside Draft report (a split button) and beside Start blank in `ReportPanel.tsx`, where picking a template acts at once, drafting with the layout only and starting with the layout and body; verify with `npx tsc --noEmit`, then in the app: IEEE paper in Draft report's menu gives a two-column draft, and in Start blank's menu gives `ieee_paper.qmd` with its sections.

## Workflow follow-up

- Add a line under "New" in `CHANGELOG.md`.
- Archive the change with `/openspec-archive-change`, then ask before opening the PR into `dev`.
