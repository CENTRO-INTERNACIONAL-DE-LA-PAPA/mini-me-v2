# Proposal

## Why

Mini-Me asks to be cited in reports made with it (#256), but a document made in Mini-Me does not
carry that citation, and reports need figures: images from the Project's Files and charts from the
data work in Conversations. Today an image shows only if the user types its name into the source,
and a chart in a reply cannot be kept as an image at all (#260). File names now identify one file
in a Project (#261), so a document can rely on them.

## What Changes

- Every new document, from Start blank or written by a Mini-Me, gets a bibliography file of the
  Project, `references.bib` (`references-1.bib` and so on when taken), holding the Mini-Me entry.
  Its header names the file and lists the entry, so the rendered preview and PDF end with
  References listing Mini-Me.
- At render, a document whose header names a bibliography file gets that file back if it is
  missing, and the Mini-Me entry added if the file lacks it.
- The document view gets an Insert image button: it picks an image from Files and inserts
  `![Caption](name)` at the cursor, with the caption selected.
- Mini-Mes writing or suggesting changes to a document are told they can show an image of the
  Project by its file name.
- A chart in a reply gets a "…" menu with "Save to Files", which saves the chart, with its
  legend, as an SVG image of the Project in the generated file name format.
- A table's "Save to Files" names the CSV in the generated file name format
  (`yield_by_variety.csv`).
- The core writes the documents Mini-Mes make: the sidecar sends the title and body in a new
  `document.write` request, and its own copy of the document naming and header rules goes away.
  The link protocol moves to version 24.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `documents`: references for new documents and at render; Insert image in the document view.
- `tools`: write-a-document goes through `document.write`; write-a-document and suggest know about
  images; the requests a tool can make.
- `trait-execution`: the `document.write` request and link protocol version 24.
- `interactive-components`: saving a chart as an image; saved tables use generated names.
- `assets`: saved tables, chart images and references files use generated names.

## Impact

- Rust core: `src-tauri/src/documents.rs` (header, references file, writing a Mini-Me's
  document), `src-tauri/src/documents/quarto.rs` (references at render),
  `src-tauri/src/sidecar/runs/requests.rs` (`document.write`), `src-tauri/src/sidecar/link.rs`
  (version), `src-tauri/src/ipc.rs` (saving a chart image, table names).
- Sidecar: `sidecar/src/mini_me_sidecar/tools/documents.py` (calls `document.write`, naming and
  header code removed), `tools/model.py` (tool descriptions), `context.py`, `link.py` (version).
- UI: the document view (`src/components/documents/DocumentView.tsx`), the chart card
  (`src/components/interactive/chart.tsx` and its figure), the table card's save.
- No new dependency, external service, credential or cost.

## Out of scope

- Citing papers from Find Papers.
- A citation style other than Quarto's default.
- Documents that already exist: they get no references file unless their header names one.
- Inserting a chart directly from the document view; it is saved to Files first.
- Uploading images from the computer into a document; they are added to Files first.
