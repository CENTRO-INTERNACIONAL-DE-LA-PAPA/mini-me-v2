## ADDED Requirements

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

## MODIFIED Requirements

### Requirement: Starting a blank document
Start blank SHALL create a document named `untitled_document.qmd`, or the suffix name when that
is taken, titled "Untitled document", with the user's name as author when they have one, and its
references file as "A document's references" describes, and open it in the document view. It
SHALL be available only while Quarto is found.

#### Scenario: Blank document
- **WHEN** the user's name is "Ana Pérez" and they click Start blank
- **THEN** a document titled "Untitled document" by Ana Pérez opens, and Files lists it as
  `untitled_document.qmd`

#### Scenario: A second blank document
- **WHEN** the Project holds `untitled_document.qmd` and the user clicks Start blank
- **THEN** the new document is `untitled_document-1.qmd`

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
