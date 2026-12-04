# Tasks

Commands that build, test or call a model are run by the user, who pastes the output back
(CLAUDE.md, Builds and tests). The exception: Claude may run promptfoo itself when the run calls
no model. On Windows, npm and npx are run as `npm.cmd` and `npx.cmd`.

## 1. Scaffolding

- [x] 1.1 Create `sidecar/evals/` with an empty `promptfooconfig.yaml` and a `provider.py` that
      returns a fixed text, run in the sidecar's `uv` environment; ignore `sidecar/evals/results/`
      in `.gitignore`. Verify: the user runs `npx.cmd promptfoo@<version> eval -c
      sidecar/evals/promptfooconfig.yaml` with `PROMPTFOO_DISABLE_TELEMETRY=1` and one dummy case
      passes; `git status` shows nothing under `results/`.

## 2. Stand-in for the core

- [x] 2.1 Write the stand-in's request loop in `stand_in.py`, growing from `test_frames.py`: drive
      the sidecar's frame handlers in-process, answer `features.active`, `conversation.history`
      and `conversation.results`, and answer any other method with an error naming it. Verify: an
      `echo` Trait run through the provider returns its text, and a Step sending a request the
      stand-in does not answer yet (`secret.get`) is reported failed, naming the method.
- [x] 2.2 Check the protocol version against the sidecar's and the frame shapes against
      `src-tauri/fixtures/sidecar-frames.json`. Verify: changing the stand-in's expected version
      by hand stops the run before the first case, naming both versions.
- [x] 2.3 Serve declared files and save written ones: `asset.read` from a fresh copy of the case's
      files in its run folder under `results/`, `asset.write`, `component.add` and
      `component.read` kept for the report; the core's `not_found` for any other asset ID. Verify:
      *Profile Data* on `field-trial.csv` returns its table component, and an undeclared asset ID
      is refused.
- [x] 2.4 Answer `secret.get` for `anthropic` from `ANTHROPIC_API_KEY`, and stop before the first
      case when it is unset. Verify: with the variable unset the run stops and names it; with it
      set, a `prompt` Trait answers, and a *Search Dataverse* Step reaches `dataverse.search` and
      is reported failed, naming that method.
- [x] 2.5 Answer `code.run` with `src-tauri/runner/run_code.py`: a run folder inside the case's
      folder, inputs copied in, an emptied environment, the app's limits, outputs saved as files
      of the reply. Verify by hand, with no new test: a code case whose code tries to open a file
      the case did not declare is refused, and code that prints its environment variables shows
      no API key.

## 3. Provider and the fixed variant

- [x] 3.1 Build the fixed variant's `run.start` from `builtin.json` at run time: the Mini-Me's
      Workflow, its Traits' instructions and adapters, the case's message with its `#` reference,
      and the model. Verify: one EDA case runs end to end and its Steps match the built-in
      Workflow.
- [x] 3.2 Collect the result: reply text from `run.delta`, Step outputs from `step.completed`,
      components, files and code runs, the end frame, time and tokens where available. Verify: the
      promptfoo output for the EDA case shows all of them.
- [x] 3.3 Resume Workflow approvals with the case's declared answer and record the questions; a
      pause without a declared answer is recorded as stopped. Verify: an unclear Diagnostic
      Analytics case resumes with its answer and reaches *Compare Groups*.
- [x] 3.4 Before the first model call, state the number of runs and graded answers and that they
      are billed to the developer's Anthropic key. Verify: the count printed for a filtered run
      (one Mini-Me, one variant) matches the cases it runs.

## 4. Variants

- [x] 4.1 Build the code variant from the fixed one: same Workflows, each data Trait Step except
      *Plot* a code Trait with instructions for that Step's analysis (design decision 17). Verify: an EDA case under the code variant
      shows `code.run` requests and their output for each analysis Step, and the same branches as
      the fixed variant.
- [x] 4.2 Add the Statistician and Data Visualization Engineer texts to `texts/` with their source
      repository, commit and MIT notice. Verify: the files open with the source and license at the
      top.
- [x] 4.3 Build the persona variant: the Statistician in every analysis Step and the summary, the
      Data Visualization Engineer in the Steps that choose or draw a chart; the summary's prompt
      changed only in the evaluation's process and restored after each run. Verify: a debug run
      shows the persona text in the Step and summary prompts, and a fixed-variant run right after
      shows the app's summary prompt.
- [x] 4.4 Write variant 4's identity, soul, user and memory texts for a made-up researcher, with no
      real person's data, and build the file variant on top of the persona variant. Verify: two
      cases run in a row see the same texts.

## 5. Cases and grading

- [x] 5.1 Write the Exploratory Data Analysis cases: typical, ambiguous, messy data, outside its
      job, and the "cluster"/"skip" and "chart"/"no chart" branches, on `field-trial.csv` and
      `plots.csv`. Verify: each case's expected branch is listed and the fixed variant reaches it.
      (Both tables are clustered, so the "skip" case uses a new four-row `sites.csv`.)
- [x] 5.2 Write the Diagnostic Analytics cases: clear, unclear (with a declared answer), and the
      "groups", "drivers" and "trend" branches, plus messy data and outside its job. Verify: same
      as 5.1. (The chart branch is in the trend case. The fixed variant stops with `column_role`
      in every Step that reads `yield_t_ha`, whose two "-" values make it text, so it does not
      reach Check Confounders; that is recorded as its result.)
- [x] 5.3 Write the exact checks in `graders.py` (numbers the table implies within a tolerance,
      component kinds, saved files, "association, not cause") with expected values worked out by
      hand from the fixtures. Verify: a fixed-variant run passes the checks its built-in Traits
      should pass. (It fails the 999 and 120.4 outliers: its Traits read `yield_t_ha` as text.)
- [x] 5.4 Add the rubric per case and the Anthropic grader, the same for all variants, keeping the
      score and reason. Verify: the promptfoo report shows a score and reason for each answer.
- [x] 5.5 Write the report: the four variants side by side per case, with links to the saved
      replies, files and code runs in `results/`. Verify: the user opens the report of a full run
      and can compare two runs.

## 6. Documentation

- [x] 6.1 Document in `docs/development.md` how to run the evaluation (setting
      `ANTHROPIC_API_KEY`, the pinned promptfoo version, `npm.cmd`/`npx.cmd` on Windows, running
      one Mini-Me, variant or case), what it roughly costs, that telemetry is off, and not to use
      `promptfoo share` with CIP data. Verify: the user follows the section from a fresh terminal
      and a single case runs.
- [x] 6.2 If the user settles design open question 6 that way, add the line to CLAUDE.md's Tests
      section. Verify: the user reviews the line.

## 7. Integration

- [x] 7.1 The user runs one case of each Mini-Me against all four variants. Verify: four answers
      per case, each graded, none failed for a harness reason.
      Result: the code variant is clearly better than fixed (clusters: rubric 0.95–1.00 against
      0.20–0.30); persona and files were no better than code and cost more.
- [ ] 7.2 The user runs the full evaluation and, if design open question 3 is settled that way,
      grades 5 answers by hand to compare with the grader. Verify: the report and the comparison
      are shared with the team.
      Moved to #269: persona and files are still to be compared with code on a recorded
      full run.

## Workflow follow-up

- Add no CHANGELOG line: users do not see this change.
- Archive the change with `/openspec-archive-change`, then ask before opening the pull request
  into `dev`.
