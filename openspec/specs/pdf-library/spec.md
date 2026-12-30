# pdf-library Specification

## Purpose

Defines a Project's persistent PDF library: storing indexed documents in the Rust core, extracting PDF text with Ai2 remote OCR, fetching open-access PDFs into Project Assets, and searching the library by meaning across Conversations.

## Requirements

### Requirement: Per-Project PDF library storage
The Rust core SHALL store each Project's indexed PDF records in `project.sqlite` so the library
persists across Conversations and remains isolated per Project. Each record SHALL hold a UUIDv7
`id`, `title`, `summary`, `tags`, `asset_id`, optional `extracted_asset_id`, `source_url`, `doi`,
`page_count`, `created_at`, and `updated_at`, with all referenced Assets confined to the Project
folder via `ProjectPaths::resolve`.

#### Scenario: Library survives across Conversations
- **WHEN** PDF Librarian indexes `canete_trial.pdf` in Conversation A and the user opens Conversation B in the same Project
- **THEN** searching the library in Conversation B finds `canete_trial.pdf`

#### Scenario: Libraries are isolated per Project
- **WHEN** Project A has three indexed PDFs and the user opens Project B
- **THEN** searching the library in Project B returns none of Project A's documents

### Requirement: Upserting and deduplicating library entries
Adding a document for an `asset_id` that is already indexed in the Project SHALL update that entry's `title`, `summary`, `tags`, `extracted_asset_id`, `source_url`, `doi`, `page_count`, and `updated_at` rather than creating a duplicate row. The core SHALL maintain an FTS5 index over `title`, `summary`, and `tags` in sync with the library table.

#### Scenario: Re-indexing an existing PDF Asset
- **WHEN** *Index Sources* indexes a PDF Asset that already has an entry in the Project library
- **THEN** the existing entry is updated in place and the total indexed document count does not increase

### Requirement: Removing library entries when their PDF Asset is deleted or replaced
When a PDF Asset is deleted, replaced or relinked in the Project, the Rust core SHALL remove its
corresponding entry from the Project library and its FTS5 index, and remove any orphaned hidden
`extracted_asset_id` Markdown Asset, so searches never return deleted or outdated files. Re-indexing
an existing PDF with a new `extracted_asset_id` SHALL likewise remove the superseded hidden Markdown
Asset. Before deleting an indexed PDF in Files or Overview, the Delete confirmation popover SHALL
warn the user that the file will also be removed from the PDF library.

#### Scenario: Deleting an indexed PDF from Files
- **WHEN** the user opens Delete on an indexed `old_report.pdf` in Files and confirms
- **THEN** the confirmation popover warns that it will also be removed from the PDF library, and after confirming `old_report.pdf` is no longer returned by library listings or searches and its hidden extracted Markdown Asset is removed

#### Scenario: Replacing an indexed PDF in Files
- **WHEN** the user replaces an indexed `trial.pdf` in Files with a newer file
- **THEN** its outdated library entry and hidden extracted Markdown Asset are removed so searches do not cite stale text until the new file is indexed

### Requirement: Browsing the Project PDF library without an AI model
When the `pdf-librarian` feature flag is on, Files SHALL offer a "PDF library" button that opens a Tool sheet listing the Project's indexed PDFs directly from the Rust core without calling any AI model. Each row SHALL show the document's title, summary, tags, and open its PDF Asset when clicked.

#### Scenario: Opening the PDF library sheet from Files
- **WHEN** the `pdf-librarian` flag is on and the user clicks "PDF library" in Files
- **THEN** a Tool sheet opens immediately showing all indexed PDFs for that Project with their summaries and tags, without making any model call

### Requirement: Core requests for the Project library
During a Trait call, the sidecar SHALL be able to send `core.request` for `library.add`
(`{ asset_id, title, summary, tags, extracted_asset_id?, source_url?, doi?, page_count? }` ->
`{ document, total_count }`), `library.search` (`{ query, limit? }` -> `{ documents, total_count }`),
and `library.list` (`{ limit? }` -> `{ documents, total_count }`). The core SHALL verify that
referenced Assets belong to the call's Project and SHALL never send file paths to the sidecar.

#### Scenario: Foreign Asset rejected
- **WHEN** a Trait call sends `library.add` with an `asset_id` that does not belong to its Project
- **THEN** the core answers with error code `invalid_input` and stores nothing

#### Scenario: FTS5 query with special characters
- **WHEN** a Trait call sends `library.search` with punctuation such as `"late-blight (Peru): 2024?"`
- **THEN** the core safely tokenizes the query without SQLite syntax errors and returns matching entries

### Requirement: Downloading open-access PDFs
When the user asks *Index Sources* to index papers by DOI, arXiv ID, URL, or title (including papers from an earlier *Find Papers* component) that are not already Project Assets, the `pdf-index` adapter SHALL resolve and download open-access PDFs via arXiv or Semantic Scholar `openAccessPdf`, save each downloaded PDF as a visible Project Asset through `save_file`, and index it. When a paper has no open-access PDF, it SHALL ask the user to upload the PDF and SHALL NOT invent its content.

#### Scenario: Open-access paper downloaded and saved
- **WHEN** the user sends `@PDF Librarian index ARXIV:2005.14165`
- **THEN** *Index Sources* downloads the PDF, saves it as a visible Project Asset in Files, extracts and indexes it, and shows it in the reply

#### Scenario: Paywalled paper without open-access PDF
- **WHEN** a referenced DOI has no open-access PDF available
- **THEN** *Index Sources* reports that no open-access copy was found, asks the user to upload the PDF, and adds nothing for that paper to the library

### Requirement: Extracting PDF text with Ai2 remote OCR
The `pdf-index` adapter SHALL extract text from each PDF Asset by calling Ai2's `remote-ocr` API with the Ai2 access token (`secret.get("ai2")`), paging through long PDFs in bounded chunks, and checking cancellation between pages and documents. It SHALL save the extracted Markdown as a hidden Project Asset through `save_file` and link it as `extracted_asset_id`. It SHALL summarize and tag the extracted text with the configured AI model before calling `library.add`.

#### Scenario: Uploaded PDF extracted and indexed
- **WHEN** the user attaches `field_trial.pdf` and asks `@PDF Librarian index this report`
- **THEN** *Index Sources* reads the PDF via `asset.read`, extracts Markdown with Ai2 remote OCR, saves the hidden Markdown Asset, summarizes and tags it, stores the entry with `library.add`, and shows a `library-documents` component

#### Scenario: Missing Ai2 sign-in
- **WHEN** the user asks *Index Sources* to index a PDF while not signed in to an Ai2 account
- **THEN** the call fails with `secret_unavailable` and tells the user to sign in to an Ai2 account in Settings

### Requirement: Hybrid semantic search across the Project library
The `pdf-search` adapter SHALL search the Project library using FTS5 candidates (`library.search`)
and recent entries (`library.list`), rank relevant documents with the AI model, read the extracted
Markdown (`extracted_asset_id`) of the top matches to stream a grounded answer in the user's
language, and show a `library-documents` component. If ranking fails, it SHALL fall back to FTS5
matches without fabricating entries.

#### Scenario: Semantic search answers from extracted full text
- **WHEN** the Project library contains an indexed DESeq2 PDF with an `extracted_asset_id` Markdown Asset and the user asks about `"Gene-wise dispersion estimates"` with formulas
- **THEN** *Search Library* finds the DESeq2 entry, reads the matching sections from its extracted Markdown, answers in the user's language with grounded formulas and details, and displays a `library-documents` component

#### Scenario: Semantic search matches by meaning
- **WHEN** the Project library contains a paper about "water deficit tolerance in Andean tubers" and the user asks `@PDF Librarian what do my papers say about drought in potato?`
- **THEN** *Search Library* finds and ranks that document, explains why it matches, and displays a `library-documents` component

#### Scenario: Listing all indexed documents
- **WHEN** the user asks `@PDF Librarian list my library`
- **THEN** *Search Library* calls `library.list` and shows the indexed documents in a `library-documents` component with the total count

#### Scenario: Empty library
- **WHEN** the Project has no indexed PDFs and the user asks `@PDF Librarian search for late blight`
- **THEN** *Search Library* says the Project library has no indexed PDFs yet and suggests attaching or naming PDFs to index

### Requirement: Recording PDF library actions in reply logic
*Index Sources* and *Search Library* SHALL emit plain-language `"action"` logic entries through `run.logic` recording only what actually ran: each PDF downloaded, extracted, or indexed, and each library search query with its match count. No Ai2 token, API key, or raw API payload SHALL appear in any logic entry.

#### Scenario: Indexing records actual actions
- **WHEN** *Index Sources* extracts and indexes two PDFs
- **THEN** the reply records `"action"` logic entries naming the two PDFs actually indexed
