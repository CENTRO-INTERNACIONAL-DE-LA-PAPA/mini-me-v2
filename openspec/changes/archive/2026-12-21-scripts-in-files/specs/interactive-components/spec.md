## ADDED Requirements

### Requirement: Saving a run's code
A `code-run` component SHALL have a "…" menu in its header with, when it belongs to a Project,
"Save to Files", which saves the run's code as a Python file of the Project in its `assets`
folder, through the same checks as any Asset, named `script.py`, with the suffix when taken,
and added by the user. The header SHALL say "Saved as <name>" or why it failed.

#### Scenario: Saving a run's code
- **WHEN** the user picks "Save to Files" on a run's code
- **THEN** `script.py` holding that code is added to the Project's Files, under Scripts, and the
  header says "Saved as script.py"

#### Scenario: Saved again
- **WHEN** the Project holds `script.py` and the user saves another run's code
- **THEN** the new file is `script-1.py`
