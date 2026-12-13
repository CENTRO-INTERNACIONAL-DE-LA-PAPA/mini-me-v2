## MODIFIED Requirements

### Requirement: Tools are actions taken through the core
A tool SHALL act only through the requests a Trait call can make to the core
(`asset.write`, `asset.read`, `component.add`, `conversation.results`, `component.read`,
`document.write`, `document.suggest`). A tool SHALL hold no state between calls, and its results
SHALL be what the core returned.

#### Scenario: Ended reply
- **WHEN** a tool runs after its reply was stopped
- **THEN** the core refuses its request with `call_not_active`, and nothing is saved or
  shown

### Requirement: Writing a document
The write-a-document tool (`write_document`, with a form for models) SHALL take a `title` and
a Quarto Markdown `body` and send them in the `document.write` request, so the core saves a new
`.qmd` Asset named after the title in the generated file name format, with the suffix when that
name is taken, with a YAML header holding the title and its references file as `documents`
describes, and attaches it to the reply. The tool SHALL then add a `document` component for it.
The body SHALL be at most 2 MiB; a tool result SHALL give the new Asset's ID. The form offered to
models SHALL say that an image file of the Project is shown with `![Caption](file name)`.

#### Scenario: Scribe writes a report
- **WHEN** Scribe calls write-a-document with the title "Huancayo 2025 report" and a body
- **THEN** `huancayo_2025_report.qmd` is attached to Scribe's reply and a document card for it
  shows below the reply

#### Scenario: A title that is not a file name
- **WHEN** the title is "Trials: 2026/27"
- **THEN** the document is saved as `trials_2026_27.qmd` and keeps the title in its header

#### Scenario: A figure
- **WHEN** Scribe writes a body holding `![Yield by site](yield_by_site.svg)` and the Project
  holds `yield_by_site.svg`
- **THEN** the document's preview shows the chart with that caption

### Requirement: Suggesting a change
The suggest tool (`suggest`, with a form for models) SHALL take a document's Asset ID, the
passage to replace (`find`) and the new text (`text`, empty to remove the passage). The core
SHALL add a waiting suggestion by the Mini-Me whose reply made the call, from a Conversation or a
comment thread, on any document of the Project, and the tool SHALL return its ID. The document's
file SHALL NOT change. The form offered to models SHALL say that an image file of the Project is
shown with `![Caption](file name)`.

#### Scenario: From the chat
- **WHEN** Scribe, answering "make the methods in Trial report shorter", calls suggest on
  "Trial report.qmd" with a sentence that occurs once
- **THEN** a waiting suggestion by Scribe is added on that sentence, and the file is unchanged

#### Scenario: From a thread
- **WHEN** Scribe, answering "too long" in a thread, calls suggest on the thread's sentence
- **THEN** a waiting suggestion by Scribe is added on that sentence, as from the chat
