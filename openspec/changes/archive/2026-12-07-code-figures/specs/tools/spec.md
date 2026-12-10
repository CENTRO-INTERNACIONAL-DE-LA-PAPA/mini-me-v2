## MODIFIED Requirements

### Requirement: One show tool per component kind
The `table`, `chart` and `image` kinds SHALL each have a show tool: show-a-table (`table`),
show-a-chart (`chart`, used only by Plot) and show-an-image (`image`). The `paper-sources`,
`theories` and `dataset-results` kinds SHALL have no tool: only the provider adapter that owns each
one adds it. There SHALL be no tool that shows any kind. Each tool SHALL add its component through
`component.add`, with version 1, its preview, a plain-text alternative and its source file, and
return its ID.

#### Scenario: Paper list
- **WHEN** Find Papers shows its results
- **THEN** the reply shows the paper list, as before, without a show-papers tool

#### Scenario: Assistant cannot show theories
- **WHEN** Assistant answers a request about theories
- **THEN** it can show a table but not a `theories` component, since no tool adds one

### Requirement: Tools show what they are doing
While a tool runs, it SHALL report progress on the reply: "Saving <name>", "Showing a
table", "Showing an image", "Reading <name>" or "Reading a component".

#### Scenario: Saving
- **WHEN** the save-a-file tool saves `sample-yields.csv`
- **THEN** the reply shows "Saving sample-yields.csv" until the tool finishes

## ADDED Requirements

### Requirement: Showing an image
The show-an-image tool (`show_image`, with a form for models) SHALL take the ID of a PNG, JPEG, GIF,
WebP or SVG Asset of the call's Conversation, and add an `image` version 1 component with preview
`{ name, media_type }`, the Asset as its source and a plain-text
alternative naming the image. It SHALL fail, adding nothing, for an Asset that is not one of those
images. Its form SHALL tell the model to show only images that help the answer.

#### Scenario: A figure a run saved
- **WHEN** a model shows `yield_by_site.png`, which its run just saved
- **THEN** the reply gets an `image` component named `yield_by_site.png` whose source is that file

#### Scenario: Not an image
- **WHEN** a model asks to show `field-trial.csv` as an image
- **THEN** the tool fails saying only PNG, JPEG, GIF, WebP and SVG files can be shown as images
