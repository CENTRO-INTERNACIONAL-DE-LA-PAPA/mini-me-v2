# Design

## Context

See `proposal.md` for why. What shapes the approach:

- **The sidecar holds no library.** Each `run.start` carries the Mini-Me's Workflow and, for every
  Trait, its `name`, `instructions` and `adapter` (`src-tauri/src/sidecar/link.rs`,
  `sidecar/src/mini_me_sidecar/runs.py`). A different Mini-Me can be run by sending a different
  frame; the app does not need to change.
- **During a run the sidecar asks the core for everything outside itself** with `core.request`:
  `secret.get`, `asset.read` (1 MiB chunks), `asset.write`, `component.add`, `component.read`,
  `conversation.history`, `conversation.results`, `features.active`, `code.run` and a few the
  data Mini-Mes do not use (`dataverse.search`, `document.suggest`, `reply.hand_off`). Tables and
  charts reach the reply only as `component.add` requests, never as events.
- **Results are spread over frames:** reply text in `run.delta`, each Step's output in
  `step.completed`, components and files in `component.add` and `asset.write`. A run ends with
  exactly one of `run.done`, `run.paused`, `run.error` or `run.cancelled`.
- **A Workflow approval** ends the run with `run.paused {step_id, output, state, prompt}`; the core
  resumes it with a new `run.start` carrying `resume {state, step_id, approved, text}`.
- **A code-run approval** never reaches the sidecar: the core waits for the user, then answers
  `code.run`. Code runs on the device through `src-tauri/runner/run_code.py`, which the sidecar's
  tests already drive standalone (`sidecar/tests/test_run_code.py`).
- **`sidecar/tests/test_frames.py` already drives the real frame handlers in-process**, answering
  every `core.request` in a loop. The evaluation's stand-in for the core grows from that pattern.
- **A multi-Step Workflow's reply ends with a summary** written from a fixed system prompt
  (`workflow/summary.py`), not from any Trait's instructions. Text added to Traits reaches the
  Step outputs but not the summary's voice.
- **Small tables with known contents** already exist: `sidecar/fixtures/data/field-trial.csv`
  (messy on purpose: `NA`, `Yungay ` with a trailing space, `yungay` in lower case) and
  `plots.csv`.

## Goals / Non-Goals

**Goals:**
- Every difference between two variants' answers comes from the variant, not from the harness:
  same cases, same model, same grader, same rubric.
- The fixed variant is the app's own behaviour: the sidecar's real Workflow, Trait and adapter
  code, and the real `builtin.json`.
- A run can be repeated after a change and compared with an earlier one.

**Non-Goals:**
- Measuring speed. Times are recorded, not compared.
- Making a variant production-ready. Variants 2 to 4 are prototypes for comparison.
- Faithfully reproducing the core's checks beyond confinement and limits (for example, which
  inputs a `code.run` may name).

## Decisions

Decided with the user:

1. **Evaluate before building.** No variant enters the app in this change.
2. **The sidecar is driven directly**, with a stand-in for the Rust core, not through the core or
   a headless build of the app.
3. **It lives in the repo**, in `sidecar/evals/`, as the part of #239 that covers these two
   Mini-Mes.
4. **Anthropic runs the variants and grades them.** The developer's `ANTHROPIC_API_KEY` is the
   only credential.
5. **Personas:** agency-agents' Statistician and Data Visualization Engineer.
6. **Variant 4's identity, soul, user and memory texts are fixed example content**, the same in
   every case.
7. **In-process.** The provider imports the sidecar's frame handlers into its own Python process,
   as `test_frames.py` does, and exchanges the same frames as dictionaries, rather than starting
   the sidecar as a subprocess over stdio. It is easier to debug, and a variant can change the
   Workflow summary's prompt (decision 9). The cost: the stdio framing and the hello handshake
   are not exercised; the stand-in still checks the protocol version.
8. **The code variant keeps the built-in Workflows.** Each Workflow keeps its conditions and
   approval; each data Trait Step becomes a code Trait (adapter `code`) asked to do that Step's
   analysis in Python, so code is the only difference from variant 1. *Profile Data* and *Plot*
   are data Traits too and become code Steps as well. Rejected: one Coder-like Step per Mini-Me,
   which would change the Workflow and the analysis at once.
9. **Personas and files reach the Steps and the summary.** For variants 3 and 4, their texts are
   added to every Trait's instructions and, inside the evaluation's process only, to the Workflow
   summary's system prompt, so the reply the user reads carries them. Rejected: Steps only, which
   leaves the summary in the app's voice.
10. **Personas by job.** The Statistician is added to every analysis Step and to the summary; the
    Data Visualization Engineer is added to the Steps that choose or draw a chart (*Plot*, and
    code Steps whose task includes a chart). Rejected: both everywhere.
11. **Models.** Runs use Claude Sonnet 5.5 (`claude-sonnet-5-5`), the tier a researcher would
    typically choose; grading uses Claude Opus 5.5 (`claude-opus-5-5`). Either can be changed in
    the config.
12. **One answer per case and variant** on a full run, with an option to repeat a case a set
    number of times.
13. **The grader is calibrated once:** the developer grades 5 answers by hand and compares them
    with the grader's scores (task 7.2).
14. **Persona texts are used verbatim**, with their source and license, so the personas are tested
    as they are.
15. **promptfoo is pinned** in `docs/development.md` and run with `npx.cmd promptfoo@0.127.0`, not
    added to `package.json`.
16. **CLAUDE.md's Tests section gets one line** saying evaluations use real models, are not tests,
    and are run by hand.
17. **Plot stays the app's chart Trait in variants 2 to 4.** The app's code runner has no
    plotting library, so a code Step cannot draw a chart; *Plot* keeps its data Trait and gets the
    Data Visualization Engineer, and every other data Step becomes code. This refines decisions 8
    and 10. Rejected: code for *Plot* too (no charts at all), and a plotting library in the
    evaluation's runner only (a Coder the app does not have).

How each process takes part:

- **Sidecar:** unchanged; its Workflow, Trait and adapter code run as in the app.
- **Rust core:** not involved. The stand-in plays its part for the length of a run and keeps
  nothing afterwards except the report and the run folders, which belong to the evaluation, not
  to any Project.
- **UI:** not involved.

Layout of `sidecar/evals/` (names are drafts):

- `promptfooconfig.yaml`: the cases as promptfoo tests, the four variants as promptfoo
  providers, the grader and the output folder.
- `provider.py`: the promptfoo provider. It builds the `run.start` frame for a case and variant,
  drives the run, answers approvals and returns the reply with its Step outputs, components,
  files and code runs.
- `stand_in.py`: the stand-in for the core: answers each `core.request`, serves the case's files,
  saves written files, runs code with `run_code.py`.
- `variants/`: how each variant is built from `builtin.json` (decisions 8 to 10).
- `texts/`: the persona texts with their source and license, and variant 4's identity, soul, user
  and memory texts.
- `cases/`: the cases for each Mini-Me, and the expected values of their exact checks.
- `graders.py`: the exact checks.
- `results/`: reports and run folders, ignored by git.

The cost count, the missing-key stop and the protocol check run before the first case.

## Risks / Trade-offs

- **[The stand-in drifts from the core]** → It answers from the shapes in
  `src-tauri/fixtures/sidecar-frames.json`, the fixture the core and the sidecar's tests share,
  and checks the protocol version before running. A frame the fixture lacks fails the run.
- **[A model grading answers from the same family]** → The exact checks carry the numbers; the
  grader scores the rest with a reason; a few cases are graded by hand once to see whether the
  grader agrees (open question 3).
- **[One answer per case is noisy]** → Results are read as signals, not proof; repeats are an
  option (open question 2).
- **[The summary prompt is changed in the evaluation's process]** → Only for variants 3 and 4,
  restored after each run, and never written to the sidecar's files; the fixed and code variants
  use the app's prompt unchanged. Step outputs are graded alongside the summary.
- **[Code variants run model-written code on the developer's computer, approved without
  asking]** → Same runner, guard, emptied environment and limits as Coder, in a folder under
  `results/`; the code and its output are kept in the report.
- **[Cost]** → Counted and stated before the run; a developer can run one Mini-Me, one variant or
  one case.
- **[Persona text is third-party]** → MIT; the texts keep their source commit and license notice.
- **[promptfoo telemetry and sharing]** → Telemetry is off through
  `PROMPTFOO_DISABLE_TELEMETRY=1`; `docs/development.md` says not to use `promptfoo share` with
  CIP data.
- **[Platforms]** → promptfoo runs on Node, which the project already needs. The provider runs in
  the sidecar's own Python environment (`uv`), on Windows, macOS and Linux, with no system
  prerequisite. On Windows the documented commands use `npm.cmd` and `npx.cmd`.

## Open Questions

None open.
