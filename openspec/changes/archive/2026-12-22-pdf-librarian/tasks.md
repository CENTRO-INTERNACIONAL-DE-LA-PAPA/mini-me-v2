# Tasks

## 1. Rust Core: Database Schema & PDF Library Store

- [x] 1.1 Add migration v19 -> v20 in `src-tauri/src/projects/db.rs` creating `library_documents`, `library_documents_fts`, and sync triggers, plus a migration test verifying v19 databases upgrade cleanly and support FTS5 inserts/deletes (`cd src-tauri && cargo test projects::db`).
- [x] 1.2 Create `src-tauri/src/projects/pdf_library.rs` implementing `add` (upsert by `asset_id` with Project Asset validation), `search` (sanitized FTS5 BM25 query), `list`, `indexed_asset_ids`, and `delete_for_asset`; wire deletion into `src-tauri/src/projects/assets.rs`, expose `indexed` on `FileEntry` in `src-tauri/src/projects/assets/files.rs`, add `list_library_documents` IPC command, and add inline unit tests guarding persistence, Project confinement, malformed FTS5 input, and Asset deletion cleanup (`cd src-tauri && cargo test projects::pdf_library`).

## 2. Core-Sidecar Link Protocol & Library Definitions

- [x] 2.1 Add `library.add`, `library.search`, and `library.list` handlers in `src-tauri/src/sidecar/runs/requests.rs`, bump `SIDECAR_PROTOCOL` (`src-tauri/src/sidecar/link.rs`) and `PROTOCOL` (`sidecar/src/mini_me_sidecar/link.py`) to 27, add `CallContext` methods (`library_add`, `library_search`, `library_list`) in `sidecar/src/mini_me_sidecar/context.py`, and add protocol examples to `src-tauri/fixtures/sidecar-frames.json`; verify both Rust and sidecar protocol tests pass (`cd src-tauri && cargo test sidecar` and `cd sidecar && uv run pytest`).
- [x] 2.2 Add the `pdf-librarian` feature flag in `src-tauri/src/app/features.rs`, update *Index Sources* (keeping ID `5f0c8a2e-6d1b-4b7e-9a43-2c8e1f0d7a17`), add *Search Library*, and add **PDF Librarian** with its three-branch Workflow (`index`, `search`, `both`) in `src-tauri/library/builtin.json`; verify `cd src-tauri && cargo test library` passes with zero library problems.

## 3. Sidecar: PDF Indexing & Hybrid Semantic Search Adapters

- [x] 3.1 Implement open-access PDF lookup/download (`arXiv` and Semantic Scholar `openAccessPdf` with `%PDF-` validation and 32 MiB cap) and Ai2 `remote-ocr` chunked extraction client (`ctx.secret("ai2")`, `ai2_auth`/`asta_unavailable` error mapping, cancellation checks) under `sidecar/src/mini_me_sidecar/adapters/pdf_library/`, with pytest tests guarding malformed HTTP/non-PDF responses (`cd sidecar && uv run pytest tests/test_pdf_library.py`).
- [x] 3.2 Implement `IndexSources` (`pdf-index`) and `SearchLibrary` (`pdf-search`) adapters (visible PDF Asset saving, hidden extracted Markdown saving, model summarization/tagging, hybrid FTS5 + LLM semantic ranking with fallback when structured output fails, `run.logic` action entries, and `show_results` for `library-documents`), register them in `sidecar/src/mini_me_sidecar/adapters/__init__.py`, and add pytest tests guarding malformed model output fallback (`cd sidecar && uv run pytest tests/test_pdf_library.py`).

## 4. UI: Interactive `library-documents` Component & Files Library Sheet

- [x] 4.1 Present a visual sketch of `library-documents` v1 and `LibrarySheet` for user review, then create `src/components/interactive/library-documents.tsx` (version 1 renderer using `ResultCard`, `ReferenceChip`, `MetaParts`, `useOpenFile`, `webUrl`, expandable summary, tags, and `"Show all documents"` toggle) and register `"library-documents"` in `src/components/interactive/catalogue.ts`; verify `npm test` and `npm run lint` pass.
- [x] 4.2 Add `listLibraryDocuments` to `src/api.ts`, add the `"PDF library"` button + `LibrarySheet` Tool sheet in `src/components/files/FilesView.tsx` (when `pdf-librarian` is on, zero LLM calls), and show the PDF-library removal warning in `src/components/files/FileMenu.tsx` when `file.indexed` is true; verify `npm test` and `npm run lint` pass.

## 5. Option A1 Upgrade: Full-Text Grounded Answers & Single-Step Direct Reply

- [x] 5.1 Add *Manage Library* Trait (`5f0c8a2e-6d1b-4b7e-9a43-2c8e1f0d7a32`, adapter `pdf-library`, `feature_flag: "pdf-librarian"`) and switch **PDF Librarian** in `src-tauri/library/builtin.json` to a single-Step Workflow running *Manage Library* (keeping *Index Sources* and *Search Library* as reusable built-in Traits); verify `cd src-tauri && cargo test library` and `npm.cmd run lint:rust`.
- [x] 5.2 Upgrade `sidecar/src/mini_me_sidecar/adapters/pdf_library/` so `SearchLibrary` reads extracted full-text Markdown (`extracted_asset_id`) of the top matched PDFs, extracts query-relevant heading/section chunks, and streams a detailed, grounded answer (with exact numbers and LaTeX formulas in the user's language); upgrade `IndexSources` to include each indexed document's title, page count, summary, and tags in its reply; add `ManageLibrary` (`pdf-library`) routing index/search/both internally and register it in `adapters/__init__.py`; add pytest coverage for section extraction & fallback (`cd sidecar && uv run pytest tests/test_pdf_library.py` and `npm.cmd run lint:py`).

## 6. End-to-End Verification

- [x] 6.1 Run the full test and lint suites (`cd src-tauri && cargo test`, `cd sidecar && uv run pytest`, `npm test`, `npm run lint`) and verify **PDF Librarian** end-to-end in Mini-Me Canary with the `pdf-librarian` feature flag enabled (index a PDF, see the `library-documents` card directly below the reply, ask a detailed question like `"Gene-wise dispersion estimates"` with formulas, and browse Files → PDF library).

## Workflow follow-up

- Add a plain-language entry to `CHANGELOG.md` if users should see the change (or note it is behind `pdf-librarian`).
- Archive the OpenSpec change (`/openspec-archive-change`) once implementation and verification are approved.
- Open a pull request from `feat/pdf-librarian` into `dev` after user confirmation.
