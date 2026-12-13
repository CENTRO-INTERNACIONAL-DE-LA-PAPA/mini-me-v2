# Spec Delta

## MODIFIED Requirements

### Requirement: Starting a blank document
Start blank SHALL create a document named `untitled_document.qmd`, or the suffix name when that
is taken, titled "Untitled document", with the user's name as author when they have one, and open
it in the document view. It SHALL be available only while Quarto is found.

#### Scenario: Blank document
- **WHEN** the user's name is "Ana Pérez" and they click Start blank
- **THEN** a document titled "Untitled document" by Ana Pérez opens, and Files lists it as
  `untitled_document.qmd`

#### Scenario: A second blank document
- **WHEN** the Project holds `untitled_document.qmd` and the user clicks Start blank
- **THEN** the new document is `untitled_document-1.qmd`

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
