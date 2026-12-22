# Design

## Context

See `proposal.md` for motivation and scope. Mini-Me v2 has three processes: React UI (`src/`), Rust core (`src-tauri/src/`), and Python sidecar (`sidecar/src/mini_me_sidecar/`). Durable Project state lives exclusively in `project.sqlite` and `assets/` under the Project folder, with Project-folder confinement enforced by `ProjectPaths::resolve`; the sidecar holds no durable state and never receives filesystem paths.

In the first Mini-Me (`mini-me-desktop`), PDF Library ran the `asta documents` CLI, which delegates to an external PyPI package (`asta-resource-repository`) storing an index at `.asta/documents`. In v2, `asta`'s `documents` module is only a passthrough to that external CLI, whereas `asta.pdf_extraction.remote` is a direct HTTPS `POST` to Ai2's `remote-ocr` gateway endpoint (`/api/remote-ocr`) authenticated with the Ai2 Bearer token (`ctx.secret("ai2")`).

Meanwhile, `rusqlite` is already built with `features = ["bundled"]` (which includes SQLite FTS5), `httpx` and `asta` are already pinned in `sidecar/pyproject.toml`, and `adapters/providers.py` supports OpenAI, Anthropic, Google, OpenRouter, and Custom endpoints (including local open-source models such as Gemma 4 and Nemotron) through LangChain with automatic fallback when a model refuses forced tool calling.

## Goals / Non-Goals

**Goals:**
- Keep all Project library persistence, indexing, and Asset confinement in the Rust core (`project.sqlite` schema v20 + FTS5).
- Provide hybrid semantic search (SQLite FTS5 + model-based semantic ranking) that works across every configured LLM provider, including open-source models on Custom/OpenRouter endpoints, with zero extra dependencies or bundle size increase.
- Reuse Mini-Me's existing Ai2 authentication (`ctx.secret("ai2")`), Asset storage (`save_file`), Interactive Component (`ResultCard`/`ComponentCard`), reply logic (`run.logic`), and feature-flag infrastructure.
- Ship *PDF Librarian*, *Index Sources*, and *Search Library* cleanly behind the `pdf-librarian` feature flag.

**Non-Goals:**
- Local PDF text-extraction fallback when no Ai2 account is signed in (tracked as a separate follow-up).
- The PDF Librarian log UI (#198) and the Explainer Mini-Me (separate change after this one).
- Local embedding models or vector databases in the sidecar bundle.

## Process Ownership

| Responsibility | Owner | Location |
|---|---|---|
| Schema migration (v19 -> v20), `library_documents` table, FTS5 table + triggers | Rust core | `src-tauri/src/projects/db.rs` |
| Library CRUD, FTS5 query sanitization, Project Asset validation, delete cleanup, `indexed` flag on `FileEntry`, `list_library_documents` IPC | Rust core | `src-tauri/src/projects/pdf_library.rs`, `src-tauri/src/projects/assets.rs`, `src-tauri/src/projects/assets/files.rs`, `src-tauri/src/ipc/assets.rs` |
| Core request dispatch (`library.add`, `library.search`, `library.list`), protocol v27 | Rust core | `src-tauri/src/sidecar/runs/requests.rs`, `src-tauri/src/sidecar/link.rs` |
| Feature flag `pdf-librarian` and built-in Traits/Mini-Me definitions | Rust core | `src-tauri/src/app/features.rs`, `src-tauri/library/builtin.json` |
| Sidecar `CallContext` library methods and protocol v27 | Python sidecar | `sidecar/src/mini_me_sidecar/context.py`, `sidecar/src/mini_me_sidecar/link.py` |
| Open-access PDF fetching (arXiv / Semantic Scholar), Ai2 `remote-ocr` client, PDF summarization/tagging (`pdf-index`), hybrid semantic search (`pdf-search`) | Python sidecar | `sidecar/src/mini_me_sidecar/adapters/pdf_library/` |
| Interactive `library-documents` v1 card rendering, Files `"PDF library"` Tool sheet, Delete confirmation warning for indexed PDFs | React UI | `src/components/interactive/library-documents.tsx`, `src/components/interactive/catalogue.ts`, `src/components/files/FilesView.tsx`, `src/components/files/LibrarySheet.tsx`, `src/components/files/FileMenu.tsx` |

## Dependencies

No new Rust crates, Python packages, or npm packages are added.
- Rust core uses the bundled SQLite FTS5 already included in `rusqlite = { version = "0.40.2", features = ["bundled"] }` (verified on Windows, macOS, and Linux).
- Python sidecar uses `httpx`, `asta` (`asta.utils.config.get_api_config`, `asta.utils.headers.identity_headers`), and `adapters/providers.py` (already bundled on all three platforms).
- React UI uses existing `ResultCard`, `ReferenceChip`, `Button`, `Badge`/`MetaParts`, and `useOpenFile`.

## Decisions

### 1. Core-owned `project.sqlite` library + FTS5 + model-assisted semantic ranking (A1)
- **Decision (user-confirmed):** Store library records in `project.sqlite` with an FTS5 virtual table, and combine FTS5 candidate retrieval with LLM semantic ranking/selection using the user's configured chat model (`ctx.model`).
- **Schema (migration v20):**
  ```sql
  CREATE TABLE library_documents (
      id                 TEXT PRIMARY KEY,
      asset_id           TEXT NOT NULL UNIQUE REFERENCES assets(id),
      extracted_asset_id TEXT REFERENCES assets(id),
      title              TEXT NOT NULL,
      summary            TEXT NOT NULL,
      tags               TEXT NOT NULL,
      source_url         TEXT,
      doi                TEXT,
      page_count         INTEGER,
      created_at         INTEGER NOT NULL,
      updated_at         INTEGER NOT NULL
  );
  CREATE VIRTUAL TABLE library_documents_fts USING fts5(
      title,
      summary,
      tags,
      content='library_documents',
      content_rowid='rowid',
      tokenize='unicode61 remove_diacritics 2'
  );
  ```
  Triggers (`AFTER INSERT`, `AFTER DELETE`, `AFTER UPDATE`) keep `library_documents_fts` automatically synchronized with `library_documents`. `tags` is stored as a JSON array of strings in `library_documents` and indexed in FTS5 as text.
- **FTS5 query sanitization:** The Rust core tokenizes user queries into alphanumeric/Unicode words (splitting on punctuation and operators so characters like `-`, `:`, `(`, `)`, `*`, `"`, `OR`, `NOT` never trigger SQLite FTS5 syntax errors) and joins tokens with `OR` using prefix matching (`"token"*`) so BM25 returns broad lexical candidates even for partial words.
- **Hybrid semantic search + full-text detail flow (`pdf-search`):**
  1. Ask the core for up to 30 FTS5 candidates via `library.search` AND up to 40 recent library entries via `library.list`, deduplicating by `id` (capped at 50 entries sent to the model so small-context local models such as Gemma 4 or Nemotron stay well within budget).
  2. Ask the user's configured model (`ask_structured` via `adapters/providers.py`) to select matching documents by ID, ordered by relevance, with a one-sentence relevance reason per match. Any invalid IDs are filtered out, and if structured output fails or returns `None` on a local/open-source model, fall back to FTS5 matches (never fabricating documents).
  3. For the top matched documents (up to 3) that carry an `extracted_asset_id`, read the saved full-text Markdown via `ctx.read_asset(extracted_asset_id)`, split into heading-aware sections, score sections against the user's query (boosting heading matches so section queries like `"Gene-wise dispersion estimates"` land directly on the target section), and pass the highest-scoring excerpts (within a ~24,000-character budget) to the user's model (`reported_stream`) to stream a detailed, grounded answer in the user's language (preserving exact figures, citations, and LaTeX math formulas).
  4. When the user asks to list the library (or passes an empty search intent), `library.list` returns all indexed documents directly without requiring a semantic ranking or synthesis call.
  5. Save the full result payload as a hidden `library-documents.json` Asset and emit a `library-documents` v1 component via `show_results`.

### 2. Ai2 Remote OCR only (`pdf-index`), no local fallback in this change
- **Decision (user-confirmed):** Extract text from PDFs by calling Ai2's `remote-ocr` endpoint (`get_api_config("remote-ocr")["base_url"]`) with `Authorization: Bearer <ai2 token>` (`ctx.secret("ai2")`) and `identity_headers()`, matching `adapters/asta.py`'s error handling (`ai2_auth` on 401/403, `asta_unavailable` on network/5xx/timeout, retries on transient 5xx/429).
- **Paging & limits:** Send pages in bounded chunks (e.g., 50 pages per call, stopping when Ai2 returns fewer pages than requested or an empty page list, checking `ctx.cancelled` between chunks). Store the concatenated extracted Markdown as a hidden `<stem>_extracted.md` Asset via `save_file(..., hidden=True)` so downstream Traits (such as *Summarize* or *Assist*) can read it via `read_file` if referenced.
- **Summarization & tagging:** Pass the extracted Markdown (capped to a safe character budget, e.g., first 24,000 + last 4,000 characters for very long reports, to keep local models responsive) to `ask_structured` to produce `{ title, summary, tags }`, where `summary` is a substantive 3–6 sentence content-derived summary (topic, methods, location/crops/domain, key findings) and `tags` are concise lowercase keywords. If structured output returns `None`, fall back to a plain-text summary + filename title so indexing still succeeds cleanly.

### 3. Open-access PDF download saved as visible Project Assets
- **Decision (user-confirmed):** When *Index Sources* receives paper references (DOIs, arXiv IDs, URLs, or titles from the user message or an earlier `paper-sources` component) without attached PDF Assets, it resolves open-access PDFs via:
  1. Direct arXiv PDF (`https://arxiv.org/pdf/<id>.pdf`) for arXiv IDs/URLs;
  2. Semantic Scholar Graph API (`https://api.semanticscholar.org/graph/v1/paper/...`) for DOIs or titles to inspect `openAccessPdf.url` (and `externalIds.ArXiv`).
- Each downloaded response is verified to be a PDF (`%PDF-` magic bytes or `application/pdf` content-type, within the 32 MiB `save_file` cap) and saved as a **visible** Project Asset via `save_file(..., hidden=False)` so it appears in Files and is attached to the reply. Papers without an open-access PDF are reported clearly (asking the user to upload the PDF) and never fabricated.
- **PDF discovery order in *Index Sources*:**
  1. Attached or `#`-referenced PDF Assets in the current message (`media_type == "application/pdf"` or `.pdf` suffix);
  2. Routing's picked file (`ctx.file`) if it is a PDF;
  3. Conversation PDFs or `paper-sources` components referenced in the message (via `ctx.results()` / `ctx.read_component()`), or explicit DOI/arXiv/title references extracted from the message.

### 4. Reusable Traits (`Index Sources` + `Search Library`) & single-Step `Manage Library` in PDF Librarian
- **Decision (user-confirmed — Option A1):**
  - *Index Sources* keeps its placeholder UUID `5f0c8a2e-6d1b-4b7e-9a43-2c8e1f0d7a17`, uses `adapter: "pdf-index"`, sets `feature_flag: "pdf-librarian"`, declares providers `(*AI_PROVIDERS, "ai2")`, and reports each indexed document's title, page count, summary, and tags in the reply alongside the `library-documents` component.
  - *Search Library* (`5f0c8a2e-6d1b-4b7e-9a43-2c8e1f0d7a31`), `adapter: "pdf-search"`, icon `search`, `feature_flag: "pdf-librarian"`, declares `AI_PROVIDERS` and reads full extracted Markdown (`extracted_asset_id`) for top matched papers.
  - *Manage Library* (`5f0c8a2e-6d1b-4b7e-9a43-2c8e1f0d7a32`), `adapter: "pdf-library"`, icon `library`, `feature_flag: "pdf-librarian"`, declares `(*AI_PROVIDERS, "ai2")` and routes each request internally to index, search/list, or index-then-search using the shared `pdf-index` / `pdf-search` helpers.
  - **PDF Librarian** (`5f0c8a2e-6d1b-4b7e-9a43-2c8e1f0d7b22`), group `literature`, `feature_flag: "pdf-librarian"`, runs a **single-Step Workflow** pointing to *Manage Library*, so replies stream directly without a multi-step `"Which task?"` wrapper or robotic step summary, and `library-documents` cards appear immediately below the reply text.
  - Distinct Mini-Me colour family (unused warm teal/slate hue conforming to `DESIGN.md` OKLCH contrast guidelines) and distinct avatar (`base: "tumbay"`, `eyes: "normal"`, `mouth: "smile"`, `accessory: "rectangle-glasses"`).

### 5. Browsing the library without an LLM & Delete warning in Files
- **Decision (user-confirmed):**
  - Add `indexed: bool` to `FileEntry` in `src-tauri/src/projects/assets/files.rs` (checked in one query against `library_documents`).
  - When `file.indexed` is true, `FileMenu.tsx`'s Delete confirmation popover adds a warning (`"It will also be removed from the PDF library."`, combined cleanly with the versions warning if both apply).
  - Add a `list_library_documents(project_id)` Tauri IPC command returning all indexed PDFs for the Project (newest first) directly from `project.sqlite` with zero LLM calls.
  - When `pdf-librarian` is on, `FilesView.tsx` shows a `"PDF library"` secondary button in its header opening a right-hand Tool sheet (`LibrarySheet.tsx`, closing `VersionsSheet` if open so only one Tool sheet shows at once per `DESIGN.md`) listing each indexed PDF's title, tags, summary, and clickable open action.
  - Re-indexing an already-indexed `asset_id` upserts in place (Decision confirmed: Option A), keeping one fresh row per PDF Asset.

### 6. `library-documents` Interactive Component (version 1)
- **Decision (user-confirmed):** Add a dedicated `library-documents` v1 renderer in `src/components/interactive/library-documents.tsx` built on `ResultCard` and `ReferenceChip` (following `DESIGN.md`). Before implementing Task 4.1, present a visual sketch/mockup to confirm layout details:
  - Header meta summary (e.g., `"3 indexed (12 in library)"` or `"4 matches (12 in library)"`) using `MetaParts`.
  - Up to 5 `ResultCard` items (with a secondary `"Show all documents (N)"` toggle for more):
    - Title (clickable external link via `webUrl(doc.source_url ?? doiUrl(doc.doi))` when available);
    - Byline (`MetaParts`: page count if known, DOI if known, tags);
    - Relevance `reason` (for searches) and expandable full `summary`;
    - Clickable `ReferenceChip` (`doc.asset_name`) calling `useOpenFile(projectId)` to open the PDF Asset in the system viewer.
  - Because `library-documents` is shown via `show_results`, its full JSON is also stored as a hidden `library-documents.json` Asset (`source_asset_id`), so other Mini-Mes (like Scribe or Investigator) can read it via `read_component` + `read_file`.

### 7. Protocol Version & Testing Strategy
- Bump `SIDECAR_PROTOCOL` (`src-tauri/src/sidecar/link.rs`) and `PROTOCOL` (`sidecar/src/mini_me_sidecar/link.py`) from 26 to 27, and add `library.add`, `library.search`, and `library.list` examples to `src-tauri/fixtures/sidecar-frames.json`.
- Follow `.claude/skills/testing/SKILL.md` strictly (proposing only tests that guard the 5 listed risks):
  1. **Migration & persistence (Rust, `projects/db.rs` & `projects/pdf_library.rs`):** upgrading a v19 database to v20, upserting/deduplicating by `asset_id`, FTS5 search with malformed punctuation, Project isolation (`invalid_input` on foreign `asset_id`), and cleanup when an Asset is deleted.
  2. **Protocol contract (`fixtures/sidecar-frames.json`):** existing fixture tests automatically verify both Rust and Python agree on the new `library.*` request frames and `unknown_method` refusal from non-Trait calls.
  3. **Untrusted input (Python, `sidecar/tests/test_pdf_library.py`):** validating malformed/non-PDF HTTP downloads and malformed model structured-output responses falling back to FTS5 without crashing.
  - No UI component tests (per `testing` skill).

## Risks / Trade-offs

- **Large libraries (> 50 documents) with A1 semantic search:** Sending all summaries to the LLM does not scale past ~50 documents on smaller local models.
  → *Mitigation:* Always combine FTS5 top-30 candidates with recent entries capped at 50 total entries, and truncate summaries sent to the ranker if needed; if semantic ranking fails on a small model, return the FTS5 matches directly.
- **Large PDFs hitting Ai2 `remote-ocr` timeout or size limits:** A 100+ page scanned report sent all at once could time out.
  → *Mitigation:* Page through PDFs in 50-page chunks with `ctx.progress(...)` updates and `ctx.cancelled` checks between chunks; cap total extracted pages per call (e.g., 200 pages) and note clearly if truncated.
- **Semantic Scholar rate limits (HTTP 429) during open-access PDF lookup:** Unauthenticated Semantic Scholar lookups can be rate-limited.
  → *Mitigation:* Handle arXiv IDs directly without calling Semantic Scholar, retry transient 429s once with short backoff, and report clearly when lookup is rate-limited so the user can upload the PDF directly.
- **Stale extracted Markdown after a PDF Asset is replaced:** If a user replaces an existing PDF file in Files, its old summary may be out of date until re-indexed.
  → *Mitigation:* Re-indexing the same `asset_id` upserts cleanly in place; tracking automatic re-index triggers is out of scope for now.

## Migration Plan

- `db::open` runs migration v19 -> v20 in a single transaction, creating `library_documents`, `library_documents_fts`, and sync triggers without altering any existing table.
- Projects opened by older app versions continue to reject v20 via `schema_too_new` (existing behavior).
- Because the entire feature is behind the `pdf-librarian` feature flag, existing users see no change in the `@` list, Library, or routing until the flag is enabled.

## Open Questions

- **Exact visual layout of `library-documents` v1 and `LibrarySheet`:** Present a visual sketch to the user for approval before implementing Tasks 4.1 and 4.2.
