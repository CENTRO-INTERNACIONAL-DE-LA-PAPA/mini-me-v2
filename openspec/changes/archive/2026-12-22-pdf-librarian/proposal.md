# Proposal

## Why

Scientists using Mini-Me often work with their own PDFs — institutional reports, field-trial write-ups, grey literature, and downloaded papers — that public literature databases do not index. Mini-Me v2 currently has no way to extract text from PDFs, maintain a persistent per-Project library across Conversations, or search that library by meaning, leaving the built-in *Index Sources* Trait as an unused `echo` placeholder (issue #202).

## What Changes

- Add a persistent, Project-scoped PDF library owned by the Rust core in `project.sqlite` (schema migration with FTS5 full-text index), surviving across Conversations and remaining confined to each Project folder.
- Add core-sidecar requests (`library.add`, `library.search`, `library.list`) and bump the sidecar link protocol from 26 to 27.
- Implement the *Index Sources* Trait (keeping its existing placeholder ID `5f0c8a2e-6d1b-4b7e-9a43-2c8e1f0d7a17`) on a new `pdf-index` adapter that:
  - reads attached or referenced PDF Assets from the Project,
  - optionally resolves and downloads open-access PDFs (arXiv and Semantic Scholar `openAccessPdf`) for referenced papers not yet on disk, saving them as visible Project Assets,
  - extracts text via Ai2's remote OCR API (`remote-ocr`) using the user's Ai2 token (`secret.get("ai2")`), storing extracted Markdown as hidden Project Assets,
  - summarizes and tags each document with the user's configured AI model and saves the record to the Project library.
- Add the *Search Library* Trait on a new `pdf-search` adapter that queries the Project library by meaning using hybrid SQLite FTS5 + model-based semantic ranking (working with any configured provider, including open-source models via Custom or OpenRouter), then reads the extracted full-text Markdown (`extracted_asset_id`) of the top matched papers to answer with grounded details, sections, numbers, and LaTeX formulas in the user's language.
- Add the *Manage Library* Trait on a `pdf-library` adapter and the predefined **PDF Librarian** Mini-Me in the `literature` group with a single-Step Workflow running *Manage Library* (which indexes, searches with full-text details, or runs both in one turn) so replies stream directly and render `library-documents` cards immediately below the answer.
- Gate **PDF Librarian**, *Index Sources*, *Search Library*, and *Manage Library* behind a new `pdf-librarian` feature flag.
- Add the `library-documents` (version 1) Interactive Component so indexed and matched documents render as interactive cards with summaries, tags, external links, and one-click access to the PDF in Project Files.
- Add a `"PDF library"` button and Tool sheet in Files (gated behind `pdf-librarian`) backed by a direct Rust IPC command so users can inspect their Project's indexed PDFs immediately without calling an AI model, and warn in the Files Delete confirmation popover when deleting a PDF that is in the library.

### Out of Scope

- **Explainer Mini-Me** (the second half of issue #202): will be proposed and built as a separate change after PDF Librarian.
- **PDF Librarian activity log UI** (issue #198): adapters emit standard `run.logic` action entries, while a dedicated log view remains tracked in #198.
- **Local PDF text-extraction fallback** when no Ai2 account is signed in: deferred to a follow-up issue.
- **Paywalled PDF retrieval**: open-access sources only; when no open-access copy exists, PDF Librarian asks the user to upload the PDF.

### External Services, Credentials, and Cost

- **Ai2 Remote OCR (`/api/remote-ocr`):** uses the user's existing Ai2 account token via `secret.get("ai2")` (no new credential). Sends PDF bytes and the Ai2 token to Ai2's gateway; no extra cost beyond normal Ai2 usage.
- **Open-access PDF lookup and download (Semantic Scholar API, arXiv, `openAccessPdf` URLs):** unauthenticated HTTPS GET requests for open-access PDFs; no credential and no cost.
- **Document summarization and semantic search ranking:** uses the user's configured AI model (`ctx.model`), incurring only normal LLM usage with no additional paid service.

## Capabilities

### New Capabilities
- `pdf-library`: Per-Project PDF library persistence and FTS5 indexing in the Rust core, open-access PDF download, Ai2 remote-OCR extraction, and hybrid semantic search via the `pdf-index` and `pdf-search` adapters.

### Modified Capabilities
- `mini-mes`: Replace the *Index Sources* placeholder adapter with `pdf-index` (keeping its ID), add the *Search Library* (`pdf-search`) and *Manage Library* (`pdf-library`) Traits, and add the predefined *PDF Librarian* Mini-Me in group `literature` with a single-Step *Manage Library* Workflow, all gated behind `pdf-librarian`.
- `feature-flags`: Add the `pdf-librarian` feature flag to `FEATURES`.
- `interactive-components`: Add the `library-documents` version 1 Interactive Component kind for displaying indexed and searched library documents.
- `trait-execution`: Add the `library.add`, `library.search`, and `library.list` core requests and bump the sidecar link protocol version to 27.
- `asta`: Extend Asta usage to cover Ai2's `remote-ocr` endpoint for *Index Sources*, using `secret.get("ai2")` and the existing `ai2_auth` / `asta_unavailable` error contract.

## Impact

- **Rust core (`src-tauri/`):** new migration in `projects/db.rs` (`SCHEMA_VERSION` 19 -> 20), new `projects/pdf_library.rs` module, asset deletion cleanup and `indexed` flag on `FileEntry` in `projects/assets.rs` / `projects/assets/files.rs`, new `list_library_documents` IPC command in `ipc/assets.rs` (or `ipc/`), new `library.*` handlers in `sidecar/runs/requests.rs`, protocol bump in `sidecar/link.rs`, `pdf-librarian` flag in `app/features.rs`, entries in `library/builtin.json`, and updated fixtures in `fixtures/sidecar-frames.json`.
- **Python sidecar (`sidecar/`):** protocol bump in `link.py`, `CallContext` library methods in `context.py`, new `adapters/pdf_library/` implementing `pdf-index` and `pdf-search` plus open-access fetching and Ai2 remote-OCR client, registered in `adapters/__init__.py`. No new Python dependencies needed (`httpx` and `asta` are already installed).
- **UI (`src/`):** new `components/interactive/library-documents.tsx` renderer registered in `components/interactive/catalogue.ts`, `LibrarySheet` + `"PDF library"` button in `components/files/FilesView.tsx` (behind `pdf-librarian`), and delete-popover warning in `components/files/FileMenu.tsx`.
