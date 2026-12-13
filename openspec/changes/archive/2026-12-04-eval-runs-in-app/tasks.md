# Tasks

Commands that build, test or call a model are run by the user, who pastes the output back
(CLAUDE.md, Builds and tests). On Windows, npm and npx are run as `npm.cmd` and `npx.cmd`.
Recording needs one evaluation run that calls a model; it stays inside the 10 USD cap and is
asked for before it runs.

## 1. Recording each run

- [x] 1.1 Make the stand-in keep each `core.request` next to the `core.response` it sent back,
      in order, and keep the frame that resumed the run (`stand_in.py`). A `secret.get` answer is
      kept with its value replaced by `"<not recorded>"`, so the key never enters the record. The stand-in has no
      tests, so it is verified by 1.2's run: in `frames.json`, every `core.request` is followed by
      the `core.response` with its ID.
- [x] 1.2 Write `frames.json` (`start`, `exchange`, `resume`) next to `result.json` in each run
      folder, from the stand-in's record (`provider.py`).
      Verify: one cheap case (EDA, chart, variant code) is run with the user's yes; its
      `frames.json` holds the chart's `component.add` with preview and source file, and a search
      of the run folder for the key's first characters finds nothing.

## 2. The command and its guard

- [x] 2.1 Add the `eval-loader` feature, `dirs` as a direct dependency, the binary
      `src-tauri/src/bin/load_eval.rs` with `required-features`, and the feature-gated public
      loader module in `mini_me_lib`. The binary only parses `<output.json>` and
      `--data-folder`, resolves Canary's folder and refuses any folder not named
      "Mini-Me Data (Canary)". Verify: the user runs `cargo build` (the binary is not built) and
      `cargo run --features eval-loader --bin load_eval -- x.json --data-folder
      "<Documents>/Mini-Me Data"`, which stops with the Canary-only message.

## 3. Loading

- [x] 3.1 Create the Project "Eval · <output file name> · <date>" with `projects::create`, and
      for each promptfoo result a Conversation titled "<case> · <variant> · <score>" (two
      decimals, or "no score"). Import the case's input tables as uploaded Assets with an old→new
      ID map, and send the case's message with its attachments and references remapped. Run
      folders without `frames.json` are skipped with a note naming them. Verify: the user loads
      the 1.2 run, opens Canary and sees the Project, the titled Conversation and the message
      with its table.
- [x] 3.2 Replay the reply through the core's own `Runs` (design decision 1): start the run as
      routing does, hand each recorded sidecar frame to `Runs::handle`, wait for the core's answer
      to each request and learn the IDs it assigns. Stop on an unknown frame, naming it. Verify:
      in Canary the reply shows its Steps, its text and the chart drawn under its Step, and
      opening the chart's file opens the file the Step saved.
- [x] 3.3 Code runs and approvals: a code runner that returns each run's recorded outcome
      (saved files read from the run folder), and a recorded `resume` answered with
      `conversations::answer_approval` and `Runs::resume`, as the app's command does. Verify: the
      user loads a run with a code Step and a run with a question; Canary shows the code, its
      output, the question and its answer.

## 4. Safety test and CI

- [x] 4.1 Write the one safety test in the loader module (decision 11) and change CI's Rust step
      to `cargo test --features eval-loader`. Verify: the user runs
      `cd src-tauri && cargo test --features eval-loader` and it passes, then `cargo test`
      without the feature still passes.

## 5. Docs and the real check

- [x] 5.1 Add "Seeing an evaluation in Mini-Me Canary" to `docs/development.md`: the command, that
      it only creates a new Project in Canary's folder, that the Project appears when Canary next
      lists Projects, and that a loaded paused reply cannot be resumed. Verify: the user follows
      the section as written.
- [ ] 5.2 The user loads a full recorded evaluation (all cases × 4 variants) into Canary and
      checks it against the spec: one Conversation per answer, titles with scores, charts drawn,
      a failed run shown as failed, and the release Mini-Me's conversation with assistant and
      plotter still there.
      Moved to #269, with the recorded full run.

## Workflow follow-up

- Archive `data-mini-me-evals` before archiving this change (its `mini-me-evals` capability must
  be in `openspec/specs/` first).
- `CHANGELOG.md` needs no line: users do not see a developer command.
- Ask the user, then open the pull request into `dev`.
