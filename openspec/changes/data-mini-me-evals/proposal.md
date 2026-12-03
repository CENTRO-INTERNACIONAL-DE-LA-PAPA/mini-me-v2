# Proposal

## Why

People who tried the Exploratory Data Analysis and Diagnostic Analytics Mini-Mes find them
static: each Trait runs one fixed analysis. Three directions could make them better: writing and
running code for each request (Coder's *Run Python*), a methodologist's personality (agency-agents'
Statistician and Data Visualization Engineer), and the context files that AI harnesses such as
OpenClaw and Hermes Agent load into every session: who the assistant is, who the user is, and what
it remembers. Building any of them into the app is weeks of work, and nothing today measures whether an
answer got better or worse (#239). This change measures first: the same messages, sent to four
variants of the two Mini-Mes, graded the same way, so the next change builds the variant that
earns it.

## What Changes

- **A developer-only evaluation** in `sidecar/evals/`, run by hand with promptfoo against real
  Anthropic models. It never runs in CI or in `cargo test`, `npm.cmd test` or `uv run pytest`.
- **Four variants** of Exploratory Data Analysis and Diagnostic Analytics, each answering the same
  cases:
  1. **Fixed:** the built-in Mini-Mes as they are in `builtin.json`.
  2. **Code:** the Mini-Mes writing and running Python for each request through the code
     adapter, as Coder does (how their Workflows are shaped is an open question in `design.md`).
  3. **Code + personas:** variant 2, with the Statistician's and the Data Visualization
     Engineer's instructions from agency-agents added to its Traits.
  4. **Code + personas + harness files:** variant 3, with the context files AI harnesses use
     (`SOUL.md`, `USER.md` and `MEMORY.md`, shared by OpenClaw and Hermes Agent, and OpenClaw's
     `IDENTITY.md`), all with fixed example content written for this evaluation, added to its
     Traits.
- **Variants 2 to 4 exist only inside the evaluation**, as alternative library entries and
  instruction text. Nothing in the app's library, UI or core changes.
- **The sidecar is driven directly.** A small Python stand-in for the Rust core answers the
  sidecar's requests during a run: secrets from environment variables, the case's files from a
  temporary folder, and code runs through the app's own runner script with its guard.
- **Cases** on small tables with known contents (`sidecar/fixtures/data/`): typical requests,
  ambiguous ones, messy data, and requests that each Workflow condition and approval must handle.
- **Grading in two layers:** exact checks without a model where a result is known (numbers the
  table implies, a component of the right kind, a saved file, "association, not cause"), and an
  Anthropic model scoring the rest against a rubric per case, with its reason.
- **A report** per run, comparing the four variants case by case, kept locally; and how to run it
  and what it roughly costs, in `docs/development.md`.

## Capabilities

### New Capabilities

- `mini-me-evals`: developer-run evaluations of Mini-Mes against real models: how a run drives
  the sidecar without the core, the variants it compares, its cases and grading, its report, and
  what keeps it out of the app and the test suites.

### Modified Capabilities

(None.)

## Out of scope

- Building any variant into the app: the code versions of the data Traits, a persona field on a
  Mini-Me, and identity, user or memory files. The winner becomes its own change, crediting the
  experimental Mini-Mes it starts from.
- The rest of #239: the other built-in Mini-Mes and Traits.
- Runs through the Rust core, or a headless build of the app.
- Memory that fills itself between cases; variant 4's files are fixed.
- Other model providers than Anthropic, and comparing models.
- Running in CI, and sharing results through promptfoo's cloud (`promptfoo share`).
- A sandbox for code runs: variants 2 to 4 use the same on-device guard as Coder.

## Impact

- **New folder `sidecar/evals/`:** the promptfoo configuration, the Python provider and core
  stand-in, the variant definitions, the persona and file texts, the cases and graders. The
  sidecar's own code is imported, not changed.
- **Dependency:** promptfoo, a developer tool installed with `npm.cmd`, not shipped with the app.
  No new Python package is expected; the open questions in `design.md` say where that could change.
- **Third-party text:** the Statistician and Data Visualization Engineer instructions come from
  `msitarzewski/agency-agents` (MIT); they are credited and carry their license. From OpenClaw
  and Hermes Agent (both MIT) only the file convention is borrowed; variant 4's texts are written
  for this evaluation, so no third-party text is copied.
- **New cost:** every run calls Anthropic's API, once per case and variant for the Mini-Me's
  Steps and once more per graded answer, billed to the developer's own key
  (`ANTHROPIC_API_KEY`). The runner states the number of cases and variants before it starts.
  promptfoo's telemetry is turned off for these runs.
- **Docs:** `docs/development.md` gains how to run the evaluation; CLAUDE.md's Tests section may
  need one line saying these runs are not tests (an open question).
