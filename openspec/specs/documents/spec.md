# documents Specification

## Purpose
Defines documents: Quarto Markdown files in a Project that Mini-Mes write and the user opens,
edits and exports as PDF in the document view, and the Report panel that starts them from a
Conversation.

## Requirements

### Requirement: Documents are Quarto files in the Project
A document SHALL be an Asset of the Project whose name ends in `.qmd`, holding Quarto Markdown:
a YAML header with its `title` and, when known, its `author`, then its body. Keys of the header
the app does not use SHALL be kept unchanged when the document is saved.

#### Scenario: A document on disk
- **WHEN** the user creates a document titled "Huancayo 2025 report"
- **THEN** the Project's assets folder holds a `.qmd` file whose YAML header has
  `title: Huancayo 2025 report`, and Files lists it

#### Scenario: Opened elsewhere
- **WHEN** the `.qmd` file is opened in RStudio
- **THEN** it reads as an ordinary Quarto document

### Requirement: The Report panel
A Conversation SHALL offer a Report panel, titled "Report" with the subtitle "Choose how to start",
with three ways to begin: Draft from this conversation, Start blank, and Open from Files. Without
Quarto, Draft from this conversation and Start blank SHALL be disabled, and the panel SHALL say that
Quarto is needed.

#### Scenario: Opening the panel
- **WHEN** the user picks Report in a Conversation's tool switch
- **THEN** the panel shows Draft from this conversation, Start blank and Open from Files

#### Scenario: Without Quarto
- **WHEN** the user opens the panel with no Quarto found
- **THEN** Draft from this conversation and Start blank are disabled, and Open from Files still lists
  the Project's documents

### Requirement: Drafting from a Conversation
Draft from this conversation SHALL show the Mini-Mes that replied in the Conversation, a "Draft
report" button with its template menu. Clicking the button, or a template in the menu, SHALL
create a document titled after the Conversation, with the user's name as author and the picked template's layout in its header,
open it, and fill its body with a report Scribe drafts from the Conversation's messages as the
text arrives; the template's body SHALL not be used. Nothing SHALL be added to the Conversation.

#### Scenario: Drafting
- **WHEN** Curator and Plotter have replied in "Trial design" and the user clicks Draft report
- **THEN** a document titled "Trial design" opens, the panel had shown Curator's and Plotter's
  avatars, and the report appears in the source as Scribe writes it, with no new message in the
  Conversation

#### Scenario: Drafting in a layout
- **WHEN** the user picks IEEE paper in Draft report's menu
- **THEN** the document's header names the IEEE layout, Scribe's report is its only body, and the
  preview shows it in two columns

#### Scenario: Nothing to draft from
- **WHEN** the Conversation has no reply from a Mini-Me, or a reply is running
- **THEN** Draft report cannot be clicked

#### Scenario: Without Quarto
- **WHEN** no Quarto is found
- **THEN** Draft report cannot be clicked

### Requirement: While Scribe drafts
While the draft is written, the source SHALL show "Scribe is drafting…" with Scribe's avatar
and a Stop button, and SHALL NOT be editable. When the draft ends, is stopped, or the document
is closed, the text written so far SHALL be saved to the document, the source SHALL become
editable and the preview SHALL be rendered. A draft that fails SHALL say why and keep what was written.

#### Scenario: Stopping a draft
- **WHEN** the user clicks Stop after two sections have appeared
- **THEN** drafting stops, the two sections are saved in the `.qmd` file, and the source can
  be edited

#### Scenario: No AI model
- **WHEN** no AI model is set in Settings and the user clicks Draft report
- **THEN** the document opens with only its header, and the view says to choose an AI model in
  Settings

### Requirement: Draft requests to the sidecar
The core SHALL ask for a draft with `draft.start { draft_id, model: { provider, model },
title, material }`, `material` being the Conversation's messages within the history budget. The
sidecar SHALL get the key with `secret.get` using `draft_id` as the `call_id`, stream
`draft.delta { draft_id, text }`, and end with exactly one of `draft.done { draft_id }` and
`draft.error { draft_id, error: { code, message } }`. `draft.cancel { draft_id }` SHALL stop it.

#### Scenario: Draft written
- **WHEN** the core sends `draft.start` with a model whose key is saved
- **THEN** the sidecar answers with `draft.delta` frames and then `draft.done`

#### Scenario: Cancelled
- **WHEN** the core sends `draft.cancel` while deltas are arriving
- **THEN** the sidecar stops calling the model and answers `draft.done`

### Requirement: Starting a blank document
Start blank SHALL create a document named `untitled_document.qmd`, or the suffix name when that
is taken, titled "Untitled document", with the user's name as author when they have one, and its
references file as "A document's references" describes, and open it in the document view. Picking
a template in the menu beside it SHALL instead create the document titled and named after the
template, with its layout in the header and its body. It SHALL be available only while Quarto is
found.

#### Scenario: Blank document
- **WHEN** the user's name is "Ana Pérez" and they click Start blank
- **THEN** a document titled "Untitled document" by Ana Pérez opens, and Files lists it as
  `untitled_document.qmd`

#### Scenario: A second blank document
- **WHEN** the Project holds `untitled_document.qmd` and the user clicks Start blank
- **THEN** the new document is `untitled_document-1.qmd`

#### Scenario: From a template
- **WHEN** the user picks IEEE paper in the menu beside Start blank
- **THEN** a document titled "IEEE paper" opens with the template's sections in two columns, and
  Files lists it as `ieee_paper.qmd`

### Requirement: Opening a document from Files
Open from Files SHALL list the Project's documents, most recently edited first, each with its name and
when it was last edited, its tile in the colours of the Mini-Me whose reply it is attached to, or
neutral otherwise. Clicking one SHALL open it in the document view, which SHALL show the Quarto notice
when no Quarto is found.

#### Scenario: Choosing a document
- **WHEN** the Project holds a document Assistant wrote in a reply and one the user started
- **THEN** both are listed, Assistant's tile in Assistant's colours and the other neutral, and
  clicking either opens it

### Requirement: The document view
A document SHALL open across the whole main sheet under an editor header: a back link to the view it
was opened from, its title from the YAML header, a status line "Edited <time>", a
Comments button, Export PDF, and below them the source and the preview side by side. The Comments
button SHALL show or hide the Comments sheet beside the main sheet. The back link SHALL return to the
view the document was opened from. Without Quarto, the source and the preview SHALL be replaced by the
Quarto notice, and Export PDF SHALL be disabled.

#### Scenario: Opening from a Conversation
- **WHEN** the user opens a document from the Report panel of "Trial design" and clicks the "Trial
  design" back link
- **THEN** "Trial design" is shown again

#### Scenario: Showing the comments
- **WHEN** the user clicks Comments
- **THEN** the Comments sheet appears beside the main sheet, and clicking Comments again hides it

#### Scenario: Without Quarto
- **WHEN** no Quarto is found and the user opens a document
- **THEN** the view shows the Quarto notice in place of the source and preview, and Export PDF is
  disabled

### Requirement: Editing the source
The document SHALL be edited as its Quarto source, the whole file including its YAML header,
with Markdown highlighting, line wrapping and undo; whatever is typed SHALL be saved exactly as
typed. Buttons SHALL put bold or italic marks around the selection and start the selected lines
with a heading, quote or list marker, and take them off again. An Insert image button SHALL list
the Project's PNG, JPEG, GIF and SVG files, newest first, and insert `![<caption>](<name>)` at the
cursor for the one picked, the caption being its name without the extension, with `_` and `-` as
spaces and the first letter capital, and selected so typing replaces it.

#### Scenario: Bold text
- **WHEN** the user selects "212" and clicks Bold
- **THEN** the source reads `**212**`

#### Scenario: Quarto the app does not know
- **WHEN** the user types a `::: {.callout-note}` block
- **THEN** it is saved exactly as typed

#### Scenario: Renaming
- **WHEN** the user changes `title:` in the YAML header to "Huancayo 2025: replicates"
- **THEN** the header shows the new title; the file's name does not change

#### Scenario: Inserting a chart image
- **WHEN** the user clicks Insert image and picks `yield_by_site.svg`
- **THEN** the source reads `![Yield by site](yield_by_site.svg)` with "Yield by site" selected,
  and after Render the preview shows the chart with that caption

### Requirement: The preview
The preview SHALL show the document's pages as Export PDF would make them, rendered by Quarto as
described in `quarto-rendering`. It SHALL be rendered when the document opens, when a draft ends, and
when the user clicks Render, from the source as it is then. While the source differs from what was
rendered, the preview SHALL say so. A failed render SHALL say why and keep the last pages.

#### Scenario: Rendering after an edit
- **WHEN** the user adds a table to the source
- **THEN** the preview says the source changed, and after Render it shows the table

#### Scenario: Rendering while Quarto works
- **WHEN** the user clicks Render
- **THEN** the preview shows that it is rendering until the pages are ready

### Requirement: Edits are saved automatically
Edits to the source SHALL be saved to the document's file shortly after typing pauses, and when
the document view is closed, without a save button. The status line SHALL show when it was last edited, and
a save that fails SHALL be reported in the view.

#### Scenario: Closing right after typing
- **WHEN** the user types a sentence and closes the document at once
- **THEN** the sentence is in the `.qmd` file

### Requirement: Saving stays in the Project
The Rust core SHALL save a document only to an existing `.qmd` Asset of the open Project,
writing its file inside the Project folder through a temporary file, so a failed save leaves
the previous version whole.

#### Scenario: Not a document
- **WHEN** a save is asked for an Asset named `field-trial.csv`
- **THEN** it is refused and the file is unchanged

### Requirement: Exporting a PDF
Export PDF SHALL save the document's current source, rendered by Quarto as described in
`quarto-rendering`, as a PDF Asset named after the document's file (`<name>.pdf`), listed in Files,
and offer to open it. When the Project already holds a PDF of that name, the export SHALL replace
its content, keeping its ID. A failed export SHALL say why and save nothing.

#### Scenario: Export
- **WHEN** the user exports `huancayo_2025_report.qmd`
- **THEN** Files lists `huancayo_2025_report.pdf` and the view offers to open it

#### Scenario: Export again
- **WHEN** the user exports `huancayo_2025_report.qmd` a second time
- **THEN** Files still lists one `huancayo_2025_report.pdf`, holding the new export

#### Scenario: A Python cell
- **WHEN** the document holds a ```` ```{python} ```` cell and is exported
- **THEN** the PDF shows the cell's code and no code runs

#### Scenario: A callout
- **WHEN** the document holds a `::: {.callout-note}` block and is exported
- **THEN** the PDF shows the callout as Quarto draws it

#### Scenario: Sidecar not ready
- **WHEN** the user exports while the sidecar is not ready
- **THEN** the export still runs, since the core renders the document itself

#### Scenario: Export fails
- **WHEN** Quarto cannot render the document
- **THEN** the export fails with Quarto's message and no PDF is added to Files

### Requirement: Document work needs Quarto
Creating, drafting, opening, editing, previewing, exporting and commenting on a document SHALL be
available only while a Quarto that meets the `quarto-rendering` requirements is found. Without one,
each of these actions SHALL be disabled, and the document view SHALL say that Quarto is needed and
link to Quarto's install page. Documents already in the Project SHALL still be listed in Files, and
text already typed SHALL still be saved to its document.

#### Scenario: No Quarto
- **WHEN** no Quarto is found and the user clicks Start blank
- **THEN** no document is created, and the view says Quarto is needed to edit documents

#### Scenario: Existing document without Quarto
- **WHEN** no Quarto is found and the user clicks "Huancayo 2025 report.qmd" in Files
- **THEN** the document view opens showing the Quarto notice, and its source cannot be edited

#### Scenario: Saving after Quarto stops being usable
- **WHEN** the user has typed a sentence and Quarto is then no longer found
- **THEN** the sentence is still saved to the document

#### Scenario: Quarto installed later
- **WHEN** the user installs Quarto and clicks Check again in the Quarto notice
- **THEN** the document is editable and the preview renders

### Requirement: A document's references
A new document SHALL come with a references file, `references.bib` or its suffix name, added by
the document's author inside the Project's `assets` folder and holding the Mini-Me entry: the
software "Mini-Me" by the International Potato Center (CIP), the year, and the repository's web
address. The header SHALL name the file and list the entry without citing it, so the preview and
PDF end with References listing Mini-Me.

#### Scenario: Start blank
- **WHEN** the user clicks Start blank in a Project with no references file
- **THEN** Files lists `untitled_document.qmd` and `references.bib`, the header names
  `references.bib`, and the preview ends with References listing Mini-Me

#### Scenario: A second document
- **WHEN** the Project holds `references.bib` and a Mini-Me writes a new document
- **THEN** the new document's references file is `references-1.bib`

### Requirement: References at render
Before rendering a document whose header names a bibliography file, the core SHALL write that
file with the Mini-Me entry when the Project has no present file of that name, and SHALL add the
entry to the file when it lacks it, keeping its other entries. A name that is not a plain file
name SHALL be left alone, so nothing is written outside the Project's `assets` folder.

#### Scenario: Deleted references
- **WHEN** the user deletes `references.bib` and renders the document that names it
- **THEN** `references.bib` is back with the Mini-Me entry, and the preview lists Mini-Me

#### Scenario: The user's own bibliography
- **WHEN** the user changes the header to name `trial_refs.bib`, which holds two entries, and
  renders
- **THEN** `trial_refs.bib` holds those two entries and the Mini-Me entry

#### Scenario: A path instead of a name
- **WHEN** the header names `../refs.bib`
- **THEN** nothing is written for it

### Requirement: Templates
A template SHALL give a document a layout, a Quarto format the app bundles with its fonts, and a
starting body. Templates SHALL be bundled with the app, one folder each, so adding one needs no
code. The first template SHALL be IEEE paper: the IEEE conference layout, with Introduction,
Related work, Method, Results and Conclusion.

#### Scenario: IEEE paper
- **WHEN** the user picks IEEE paper beside Start blank
- **THEN** the document has the IEEE layout and the template's sections

### Requirement: Template menus
Draft report and Start blank SHALL each have a menu button beside them listing the templates by
name; picking one SHALL act at once, as the button does but with that template. Without
templates, the menu buttons SHALL not show.

#### Scenario: The menus
- **WHEN** the user opens the Report panel
- **THEN** Draft report and Start blank each have a menu button beside them that lists IEEE
  paper

### Requirement: Layouts
When a document's header sets `format` to a template's format, the core SHALL write that
template's layout files into the render folder and render to it, for the preview and for the PDF
export; any other document SHALL render as before. Layout files from the Project SHALL stay
refused, so only the app's own layouts are used.

#### Scenario: Offline IEEE
- **WHEN** the computer has no network and the user exports an IEEE document
- **THEN** the PDF has two columns in the IEEE font and ends with References listing Mini-Me

#### Scenario: A layout in the Project
- **WHEN** the Project holds an `_extensions` folder and a document names a layout from it
- **THEN** that folder is not copied into the render, and the render fails with Quarto's message
