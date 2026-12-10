# Design

## Context

- The code adapter (`sidecar/src/mini_me_sidecar/adapters/code.py`) binds one Tool, `run_python`,
  and hands each run's result to the model through `bounded()`, which keeps only the saved
  files' names.
- The core's `code.run` answer already carries each saved file as an Asset reference with its ID
  (`src-tauri/src/sidecar/runs/code.rs`), and the core attaches those files to the reply.
- `show_table` (`sidecar/src/mini_me_sidecar/tools/tables.py`) already shows a CSV, TSV or Excel
  file of the Conversation by its ID, including a file the same reply saved, and prompt-based
  Traits are already offered it through `MODEL_TOOLS`.
- Each run adds a `code-run` card ("Python") and a `code-output` card ("Output"), so a Step with
  three runs adds six cards. `dataset-results.tsx` already has a collapse toggle: a ghost button
  with a chevron and `aria-expanded`.

## Goals / Non-Goals

**Goals:**
- A code Step can show its computed tables the way every other data Trait shows tables.
- A reply with several runs reads as its answer and tables, with the code and output a click away.

**Non-Goals:**
- No change to the Rust core, the protocol or the component previews.
- No change to the `code-run` and `code-output` components themselves.

## Decisions

- **Sidecar: reuse `MODEL_TOOLS["show_table"]`.** The code adapter offers it next to `run_python`,
  so the table looks, previews and saves exactly as it does for any Trait. Alternative: the
  adapter shows every saved CSV on its own; rejected because it shows intermediate
  files too.
- **Sidecar: `bounded()` returns `saved` as `{ asset_id, name }` pairs.** This is the smallest change
  that gives the model the IDs `show_table` needs. The same shape names the file as the
  Conversation's other Tools do (`asset_id`).
- **Sidecar: one sentence added to `CODE_RULE`.** It tells the model to show the tables worth
  seeing with `show_table` by the saved file's ID, instead of printing them in full.
- **UI: one "Show code" card per group of runs.** Where a reply draws its components
  (`StepComponents` in `src/components/chat/WorkflowProgress.tsx`, which the reply's own list
  now uses too), consecutive `code-run` and `code-output` components fold into one card, at the
  place of the first. Its header reads "Show code" with the number of runs and has a chevron
  toggle (a ghost icon button with `aria-expanded`, as in `dataset-results.tsx`). Expanded, it
  draws the same `code-run` and `code-output` components, without the hairline under their
  headers (a `HeaderLines` context in `ComponentCard`), and a separator between runs. Alternatives: a
  toggle on each card, rejected because a reply with a table and several runs still showed too
  many cards; one card per run, rejected for the same reason.
- **UI: when the card starts expanded.** Only when the group's last `code-output` has an
  `error`, since the answer then rests on a failed run. Earlier failures that a later run fixed
  stay folded. The open state is local React state, not stored.
- **UI: a run asking for approval stays outside the card.** It is drawn on its own, as today, so
  the user always sees the code they approve.
- **Process ownership:** the sidecar decides which Tools the model gets, the UI decides how the
  cards show; durable state stays in the Rust core and nothing new is stored.

## Risks / Trade-offs

- [The model may not call `show_table`] → The rule names it; the data Mini-Me evaluation's
  "components" check measures how often it does.
- [A table appears twice: printed in the output and shown as a component] → The rule asks the
  model not to print tables it shows; the output is folded anyway.
- [A folded card hides an error] → The card starts expanded when the last run failed.
