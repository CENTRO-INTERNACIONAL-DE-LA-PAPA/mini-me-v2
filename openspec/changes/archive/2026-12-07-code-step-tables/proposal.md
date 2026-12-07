# Proposal

## Why

A code Trait's model can only run Python, so the tables it computes reach the user as saved CSV
files and printed text in the code-output card, never as the `table` Interactive Component every
other data Trait shows. The data Mini-Me evaluation shows it: every code-variant answer to "EDA,
typical" failed its "table" check, while the fixed Traits showed theirs. Each run also adds a code card and
an output card, so a reply with three runs shows six cards before its results.

## What Changes

- A code Trait's adapter offers its AI model a second Tool, show a table, besides run Python, so
  the model can show a table its run saved as a `table` Interactive Component.
- The result of a run that the model sees gives each saved file's ID with its name, so the model
  can name the file to show.
- The code adapter's instructions tell the model to show the tables worth seeing that way.
- A reply folds each group of a code Step's runs into one collapsed card, "Show code" with the
  number of runs, so the answer and its tables come first. Expanded, it shows each run's code
  and output as today. It starts expanded when the last run failed, and a run waiting for Run
  or Don't run stays outside it.

Out of scope:
- Charts from code Steps: the code runner cannot plot, and *Plot* reading a table an earlier Step
  saved is issue #267.
- Changing the `code-run` and `code-output` components themselves.
- Making Exploratory Data Analysis's Workflow branch on what the user asks.
- Any other Tool for code Traits.

No new external service, credential or cost.

## Capabilities

### New Capabilities

None.

### Modified Capabilities
- `code-traits`: the code adapter offers run Python and show a table; the model sees each saved
  file's ID.
- `interactive-components`: a reply folds consecutive code runs into one "Show code" card.

## Impact

- Sidecar: the code adapter (`sidecar/src/mini_me_sidecar/adapters/code.py`) adds the existing
  show-table Tool and passes saved files' IDs to its model.
- UI: where a reply draws its components (`src/components/chat/WorkflowProgress.tsx`,
  `MessageItem.tsx`) and a new "Show code" card.
- Rust core and the protocol: unchanged. The core already returns each saved file's ID from a run,
  and the show-table Tool already exists.
