# Design

## Context

Start blank calls `documents::create` in the Rust core, which writes a header with the title and
author. A Mini-Me's document is made in the sidecar: `tools/documents.py` builds the file name
and header itself and saves the `.qmd` through `asset.write`, so the core sees only a file. A
render (`documents/quarto.rs`) copies into its temporary folder every Project file whose name
appears in the source, so `![Trial sites](sites.png)` already shows an image, and a
`bibliography:` line naming a file would copy that file too. Charts in replies are drawn in the
UI with Observable Plot as SVG; the legend is an HTML list beside it. A table's "Save to Files"
sends its CSV to `save_table_csv`, which names it with `table_file_name`.

## Goals / Non-Goals

**Goals:**
- The core alone names documents, writes their headers and keeps their references files.
- Figures in documents are ordinary Project files, referenced by name.

**Non-Goals:**
- Parsing YAML headers in general; only a single `bibliography:` file name is read.
- Charts that update in a document when their data changes; a saved image is a snapshot.

## Decisions

**The core writes every new document.** `documents::create` takes the title, the header's author,
the body, who adds the files and their source. It first stores the references file under
`free_name("references.bib")` and then the document, whose header names the stored file:

```yaml
---
title: "Huancayo 2025 report"
author: "Ana Pérez"
bibliography: references.bib
citeproc: true
nocite: |
  @mini_me
---
```

Start blank calls it as the user (`upload`); the new sidecar request `document.write
{ title, body }` calls it as the call's Mini-Me (`generated`) and attaches the document to the
reply, as `asset.write` attaches a file. The sidecar's `file_name`, `document_text` and Windows
name list go away, and `write_document` calls `ctx.document_write`. The link protocol becomes 24
on both sides. Alternative: the core adding the bibliography when `asset.write` receives a `.qmd`,
which leaves the sidecar building headers and naming documents.

**`citeproc: true`.** Typst's own bibliography ignores `nocite`, so Mini-Me would not be listed
unless cited in the text. Pandoc's citeproc honours it and writes References in Quarto's default
style; the rest of the Typst output is unchanged.

**The Mini-Me entry.** BibTeX, key `mini_me`, from `CITATION.cff` plus the year the file is
written:

```bibtex
@software{mini_me,
  title = {Mini-Me},
  author = {{International Potato Center (CIP)}},
  year = {2026},
  url = {https://github.com/CENTRO-INTERNACIONAL-DE-LA-PAPA/mini-me-v2}
}
```

**References at render.** Before the preview or Export PDF renders, `documents::keep_references`
reads the header's `bibliography:` value. When it is one plain file name (`check_name` passes, no folders), the core stores the
entry under that name if no present file has it (a missing record is refilled, keeping its ID),
or appends the entry to the file if it has no `mini_me` key. The user who renders is the author
of a recreated file. The usual copy step then puts it in the render folder. A list of files or a
path is left alone.

**Insert image is UI-only.** The document view's toolbar gets an Insert image button opening a
popover that lists the Project's PNG, JPEG, GIF and SVG Assets (`list_assets`, filtered by media
type), newest first. Picking one dispatches a CodeMirror change inserting
`![Caption](name)` at the cursor and selects the caption. Nothing new in the core: renders
already copy named files.

**Chart images are drawn again in the UI.** The chart's "…" menu (the same menu pattern as the
table's) draws the chart off-screen with its current spec at 640px, the preview's page width,
with colours read from the light theme's tokens, and puts a legend of colour swatches and labels
in SVG above the plot, so the file is one SVG. The UI sends the SVG text to a new core command
`save_chart_svg { project_id, title, svg }`, which stores it with `import_bytes` under the
generated name of `<title>.svg` (`chart.svg` without a title). Alternative: a PNG through a
canvas, which is blurry in a PDF and needs a pixel size.

**Saved tables use the generated format.** `table_file_name` passes its result through
`generated_name`, so `Yield by variety` becomes `yield_by_variety.csv`.

**Mini-Mes learn about images from the tool forms.** The `write_document` and `suggest`
descriptions in `tools/model.py` say an image file of the Project is shown with
`![Caption](file name)`. A Mini-Me knows the names of the files attached to or referenced in
its Conversation (`conversation-context`), so the user points it at an image with `#`.

## Risks / Trade-offs

- [The user removes `nocite` or `citeproc` from the header] → Mini-Me is no longer listed; it is
  their document.
- [A Project holds many references files, one per document] → each document names its own, as
  the user asked; they can point several documents at one.
- [SVG text is drawn with Typst's font, not the app's] → the chart keeps its shapes and colours;
  only the font of labels differs.
- [A chart image does not follow later changes to its data] → it is a snapshot, like the chart in
  the reply.
