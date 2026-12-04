# Design

## Context

- **Where the evaluation stands.** The evaluation (`data-mini-me-evals`, paused) drives the
  sidecar in-process with `stand_in.StandIn` playing the core. `StandIn.run` already holds every
  frame the sidecar sent, `core.request`s included, in order (`Inbox.sent`). The provider keeps
  only a summary of them in `results/runs/<run-id>/result.json`. Input files sit in
  `input/<id>/`, saved files in `written/<id>/`, and code runs in `sandboxes/<id>/`.
- **How the app stores a Conversation.** Each Project is a folder holding `project.sqlite` and
  `assets/`. A Conversation is an event log plus projection tables, written in one transaction by
  `ProjectState::persist`. The app opens a Conversation from the projections, without replaying
  events.
- **The live path already exists.** In a live run, `sidecar/runs.rs` turns sidecar frames into
  calls to `conversations::*`:
  - `start_reply`, `append_delta`, `append_progress`, `append_step_started` and
    `append_step_completed` for the reply as it streams.
  - `add_component` for `component.add`, and `attach_generated` for `asset.write`.
  - `pause_reply`, `complete_reply` and `fail_reply` for how the reply ends.
  - `sidecar/runs/code.rs` adds the `code-run` and `code-output` components for `code.run`.
  - `answer_approval` stores the answer and resumes without calling the sidecar.
- **Where Projects live.** The data folder is `<Documents>/Mini-Me Data (Canary)` for Canary and
  `<Documents>/Mini-Me Data` for release (`projects::data_folder_name`). A Project folder that
  appears in the data folder is listed the next time the app lists Projects. `projects::create`
  makes a new folder named by a fresh UUID.
- **The core's modules are private** to `mini_me_lib`, and `src-tauri` has no other binary.

## Goals / Non-Goals

**Goals:**
- A loaded Conversation is stored exactly as a live run of the same frames would have stored it,
  so what the developer sees is what a user would have seen.
- Loading cannot change or delete anything that already exists.

**Non-Goals:**
- A general import or export of Conversations or Projects for users.
- Live behaviour after loading: a loaded paused reply cannot be resumed, and no sidecar is
  started.

## Decisions

1. **Replay through the core's own run handling.** The loader starts each run with
   `Runs::start`, as routing does, and hands every recorded sidecar frame to `Runs::handle`, as
   the sidecar link does, connected to a sink that only collects what the core sends back. The
   core answers each `core.request` itself (storing components and files), and its code runner is
   replaced by one that returns the recorded outcome. An approval is answered with
   `conversations::answer_approval` and resumed with `Runs::resume`, as the app's command does.
   - **Why:** what a frame becomes in storage is decided only by the live path, so a loaded
     reply is stored exactly as a live one, and the loader needs no copy of that mapping.
   - **Rejected:** writing `project.sqlite` from Python (the user chose against it), persisting
     hand-built events (it would bypass the core's checks), and calling `conversations::*` frame
     by frame (a second copy of what `Runs` does).
2. **Left out on replay:** `run.debug` frames (model call details are out of scope), and the
   API key: the replay's secret source has none, and nothing replayed calls a model.
3. **Recording format.** The provider writes `frames.json` next to `result.json`, holding:
   - `start`: the `run.start` frame, which carries the message, the Mini-Me and the context;
   - `exchange`: the frames in order, each `core.request` followed by the stand-in's
     `core.response`;
   - `resume`: the frame that resumed the run, if any.

   Each `secret.get` answer keeps its shape but has its value replaced by `"<not recorded>"`.
   `asset.write` keeps its parameters, file bytes included (base64, as sent), so the loader needs
   no other file. Inputs are read from the run's `input/` folder.
4. **IDs are remapped, not kept.** Assets get new IDs from the core when stored, and the loader
   keeps a map from each stand-in Asset ID to its new ID. It rewrites every reference before the
   call: the message's attachments and `text_components`, a component's `source_asset_id`, and a
   code run's inputs and saved files.
   - **Rejected:** keeping the stand-in's IDs, because the core assigns UUIDv7 IDs itself and
     the stand-in's IDs are not guaranteed to be v7.
5. **Authors.** The user message is written by Canary's own user, read from Canary's
   `settings.json` (fresh IDs when Canary has never run), so it shows as the developer's. The
   reply's author is the Mini-Me from `run.start`, so its avatar and name show as in the app.
6. **Approvals.** On a recorded `run.paused`, the core pauses the reply as in the app. If the
   case has a `resume`, the loader answers the approval with the case's answer and continues with
   the frames after it. Without one, the reply stays paused, as the evaluation left it.
7. **One Project per load**, created with `projects::create` and named "Eval · <output file name>
   · <date>". Conversations are created in the order of the promptfoo results and titled
   "<case> · <variant> · <score>".
8. **Process ownership.** The sidecar is not involved at load time. The evaluation harness (a
   developer tool in the sidecar's folder) records. The Rust core writes all durable state, as
   always. The UI only reads what the core stored.
9. **The command is a feature-gated binary.** `src-tauri/src/bin/load_eval.rs` has
   `required-features = ["eval-loader"]`, and `mini_me_lib` gains one public module built only
   with that feature. It runs as `cargo run --features eval-loader --bin load_eval --
   <output.json>`. Normal builds, `cargo test` without the feature and the Tauri bundle never
   compile it, and the library's public surface does not grow in the app.
   - **Rejected:** the same binary without a feature (built with every `cargo build`, internals
     public in every build); a hidden flag in the app binary (ships in every release).
10. **The command finds Canary's data folder itself.** It resolves
    `<Documents>/Mini-Me Data (Canary)` with the `dirs` crate, which becomes a direct dependency
    (already compiled into the app through Tauri; same on Windows, macOS and Linux; no system
    prerequisite). `--data-folder <path>` overrides it, and only a folder named
    "Mini-Me Data (Canary)" is accepted.
    - **Rejected:** always passing the folder, which leaves the name check as the only guard.
11. **One safety test.** The loader module has one Rust test, run with the feature: it loads a
    tiny recorded run (one message, one table component with a source file) into a temporary
    Canary folder that already holds a Project, and checks that the existing Project's files are
    byte-identical afterwards, that a folder named "Mini-Me Data" is refused, and that the
    component's source file is the new Asset. It guards Project-folder confinement and lost data
    (CLAUDE.md, Tests).
12. **CI runs the safety test.** CI's Rust step becomes `cargo test --features eval-loader`, so
    a change to how the core turns frames into events that breaks the loader shows in the pull
    request. The loader then compiles in CI, which is the cost.

## Risks / Trade-offs

- **[The recording drifts from the protocol]** → The frames are the same ones the harness already
  checks against `src-tauri/fixtures/sidecar-frames.json`. The loader deserializes them with the
  core's own frame types and stops on one it does not know, naming it.
- **[A large `frames.json`]** → File bytes are repeated in `asset.write`. These are developer
  files under the ignored `results/`, and fixtures are small.
- **[Loading while Canary is open]** → The new Project has a folder of its own that the running
  app has not opened, so there is no shared database. It appears when Canary next lists Projects
  (reopening the Projects list or restarting).
- **[A paused reply looks resumable]** → A loaded paused reply has no matching paused run in the
  sidecar. Answering it in Canary fails like answering a reply whose run was lost. That is
  acceptable for a record, and the docs say so.
- **[Scores in titles go stale]** → A title records the score at load time. Loading again after
  regrading makes a new Project.

## Migration Plan

None: the change adds a developer command and a file per run folder. Earlier run folders
without `frames.json` are skipped by the loader with a note naming them. Archive
`data-mini-me-evals` before this change, since this change's delta adds to the `mini-me-evals`
capability it introduces.

## Open Questions

None: the command's place, how it finds Canary's data folder, its test and where that test runs
are settled (decisions 9 to 12).
