## ADDED Requirements

### Requirement: Saving a chart as an image
A `chart` component of a Project SHALL have a "…" menu in its header with "Save to Files", which
saves the chart as the card shows it, at the width of a document page in light colours, with its
legend and without its title, as an SVG file added by the user and named after the title in the
generated file name format (`chart.svg` without one). The header SHALL say "Saved as <name>" or
why it failed.

#### Scenario: Saving a chart
- **WHEN** the user picks "Save to Files" on the chart "Yield by site", coloured by `variety`
- **THEN** `yield_by_site.svg` is added to the Project's Files, showing the chart and its
  `variety` legend, and the header says "Saved as yield_by_site.svg"

#### Scenario: Saved again
- **WHEN** the Project holds `yield_by_site.svg` and the user saves the same chart again
- **THEN** the new file is `yield_by_site-1.svg`

## MODIFIED Requirements

### Requirement: Copying and saving a table
A `table` component SHALL have a "…" menu in its header with "Copy table", which puts its
header and the rows it shows, in their current order, on the clipboard as tab-separated text,
and, when it belongs to a Project, "Save to Files", which saves the same rows as a CSV file of
the Project, named after the table's title in the generated file name format (`table.csv`
without a title), with the suffix when taken, and added by the user. Values SHALL be written as
stored, without the display's thousands separators. The header SHALL say briefly what happened
("Copied", "Saved as <name>") or why it failed.

#### Scenario: Pasting into a spreadsheet
- **WHEN** the user picks "Copy table" on a table sorted by `yield` and pastes into Excel
- **THEN** the header and rows land in separate cells, in the order shown

#### Scenario: Saving a preview
- **WHEN** the user picks "Save to Files" on "Yield by variety", a preview of 500 of 12,340 rows
- **THEN** `yield_by_variety.csv` with those 500 rows is added to the Project's Files, and the
  header says "Saved as yield_by_variety.csv"
