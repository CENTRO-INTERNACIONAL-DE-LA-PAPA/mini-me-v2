## ADDED Requirements

### Requirement: Tool calls are recorded as logic entries
Every Tool call executed by a `prompt` or `code` adapter (`read_file`, `read_component`,
`save_file`, `show_table`, `show_image`, `write_document`, `suggest`, `hand_off`,
`run_python`) SHALL emit one short plain-language `"action"` entry via `run.logic` naming the
file, component, target Mini-Me or run outcome. Entries SHALL never include raw prompts, raw
JSON, Python source code, stack traces or secrets. Calls that invoke no Tools SHALL emit no
logic entries.

#### Scenario: Coder runs Python and saves a file
- **WHEN** Coder calls `run_python` with `field_trial.csv` and saves `means_by_variety.csv`
- **THEN** the reply records a plain-language entry naming `field_trial.csv` and
  `means_by_variety.csv` without including Python source code or raw stdout

#### Scenario: Assistant answers directly without Tools
- **WHEN** the user sends "@Assistant what is late blight?" and Assistant calls no Tool
- **THEN** zero `run.logic` frames are sent for that reply

### Requirement: Table and Excel Tool logic linking
`show_table` SHALL attach its returned `component_id` in `component_ids` so the resulting
`table` card offers `"Show logic"`. When `read_file` or `show_table` reads a multi-sheet Excel
Asset and defaults to its first sheet, it SHALL also emit an `"assumption"` entry naming the
sheet and file (linked to `[component_id]` for `show_table`).

#### Scenario: Assistant reads a file and shows a table
- **WHEN** Assistant calls `read_file` on `field_notes.txt` and `show_table` on `yields.csv`
- **THEN** the reply records one entry for reading `field_notes.txt` (`component_ids: []`) and
  one for showing `yields.csv` linked to the `table` component's ID, with no raw JSON
