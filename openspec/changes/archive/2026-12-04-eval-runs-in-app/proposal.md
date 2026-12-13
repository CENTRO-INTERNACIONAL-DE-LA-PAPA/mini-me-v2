# Proposal

## Why

The data Mini-Me evaluation (`data-mini-me-evals`) writes its answers to an HTML report that shows
each Interactive Component only as text: a chart is "Chart template histogram… Data 'bins': 7
rows", and tables have no layout. Judging an answer means seeing it as a user would, so a
developer needs to open the evaluation's Conversations in the app itself. The same need returns
for every later evaluation graded against a rubric.

## What Changes

- **The evaluation records each run in full.** Next to `result.json`, each run folder keeps every
  frame the sidecar sent, in order: deltas, Step starts and ends, approvals, and the
  `component.add`, `asset.write` and `code.run` requests with their full parameters (chart and
  table previews included). It also keeps the user's message with its references.
- **A developer command loads an evaluation into Mini-Me Canary.** It is run from a terminal on a
  promptfoo output file. It creates one new Project in the Canary data folder, named after the
  evaluation and its date. In that Project it creates one Conversation per case and variant,
  titled with the case, the variant and the grader's score (for example "EDA, chart · code ·
  0.43"). Each Conversation holds the case's message and the Mini-Me's reply, built through the
  core's own conversation and Asset code, so the app shows it as if the run had happened there.
- **Files come along.** The case's input tables become uploaded Assets and the files a run saved
  become generated Assets, with every reference (attachments, `#name` references, a component's
  source file) pointing at the new Assets.
- **It never touches existing data.** The command only creates a new Project folder. It refuses
  any data folder other than Canary's, and it never opens or writes an existing Project or
  anything in the release "Mini-Me Data" folder.
- **The grader's reasons stay in the HTML report.** The app gets no new UI; only the title carries
  the score.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `mini-me-evals` (introduced by the paused change `data-mini-me-evals`, not yet in
  `openspec/specs/`): adds requirements that each run is recorded in full and that a developer
  can load an evaluation into Mini-Me Canary as a new Project of Conversations.

## Impact

- **Sidecar evaluation harness** (`sidecar/evals/provider.py`, `stand_in.py`): saves the frames and
  the user's message per run.
- **Rust core:** a developer-only command that reads an evaluation and writes a new Project
  through `projects`, `conversations` and `projects/assets`. It is not part of the app's window,
  IPC or release bundle.
- **UI:** none.
- **Docs:** `docs/development.md` gains how to load an evaluation into Canary.
- **No new external service, credential or cost.** Loading calls no model; it only reads files an
  evaluation already wrote.

**Out of scope:**
- Showing several variants side by side in the app, or the grader's reasons and exact checks in a
  reply. Both stay in the HTML report; a comparison view is a later change.
- Loading into the release app's data folder, or into an existing Project.
- A button in Settings → Developer; the command runs from a terminal.
- Model call details (`run.debug` records) in the loaded Conversations.
- Re-running or continuing a loaded Conversation as a live run; it is a record of what happened.
- Evaluations other than the data Mini-Me one; the format is meant to serve them later.
