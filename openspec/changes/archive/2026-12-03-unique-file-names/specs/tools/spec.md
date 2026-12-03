# Spec Delta

## MODIFIED Requirements

### Requirement: Saving a file
The save-a-file tool SHALL take a file name, a media type, the file's bytes, at most
32 MiB, and whether the file is hidden (by default not). The file SHALL be saved through
`asset.write`, so a file that is not hidden is attached to the reply, and the tool SHALL
return the saved Asset's ID and name. The name SHALL be stored in the generated file name format,
with the suffix when a visible file already has it, and the returned name SHALL be the stored one.
A larger file SHALL fail without anything being written. The form of the tool offered to a model
SHALL NOT offer hidden files.

#### Scenario: Validation report
- **WHEN** Validator saves `field-trial-validation.html` as `text/html`
- **THEN** it is attached to the reply as the generated Asset `field_trial_validation.html`

#### Scenario: Hidden results
- **WHEN** Theorize saves `theory-store.json` as hidden
- **THEN** it is stored in the Project as `theory_store.json` and not attached to the reply

#### Scenario: Saved again
- **WHEN** the Project holds `field_trial_validation.html` and Validator saves
  `field-trial-validation.html` again
- **THEN** the new file is `field_trial_validation-1.html`, and the tool returns that name

### Requirement: Writing a document
The write-a-document tool (`write_document`, with a form for models) SHALL take a `title` and
a Quarto Markdown `body`, save them as a new `.qmd` Asset named after the title in the generated
file name format, with the suffix when that name is taken, with a YAML header holding the title,
attach it to the reply and add a `document` component for it. The body SHALL be at most 2 MiB; a
tool result SHALL give the new Asset's ID.

#### Scenario: Scribe writes a report
- **WHEN** Scribe calls write-a-document with the title "Huancayo 2025 report" and a body
- **THEN** `huancayo_2025_report.qmd` is attached to Scribe's reply and a document card for it
  shows below the reply

#### Scenario: A title that is not a file name
- **WHEN** the title is "Trials: 2026/27"
- **THEN** the document is saved as `trials_2026_27.qmd` and keeps the title in its header
