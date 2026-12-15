# Working on Mini-Me v2

Product overview and concepts are in `README.md`.
The glossary, architecture rules and per-artifact rules are in `openspec/config.yaml`;
follow them exactly.

## Skills

Before starting work, load every skill below that matches it, from `.claude/skills/<name>/SKILL.md`.
Agents without skill support read the file directly.

| Skill | Load when |
|---|---|
| `architecture` | any code change or plan; finding where something lives |
| `coding-conventions` | writing, changing or reviewing code |
| `testing` | writing, changing, deleting or running tests; plans that mention tests |
| `ui` | anything under `src/components`, `src/index.css` or `DESIGN.md` |
| `git-workflow` | commits, branches, pushes, issues, pull requests, finishing a change |
| `releases` | the changelog, the version, release and Canary workflows |
| `feature-flags` | gating a feature or library entry behind a flag |
| `evals` | `sidecar/evals`, comparing how the data Mini-Mes answer |
| `add-trait` | adding or changing a Trait, a Mini-Me, an adapter or `builtin.json` |
| `add-interactive-component` | adding or changing a kind in `src/components/interactive` |
| `add-protocol-event` | adding or changing an event, a core-sidecar frame or a request from a Trait |
| `drive-mini-me` | checking a change in the running app (Windows) |
| `openspec-*` | proposing, applying, updating, syncing or archiving an OpenSpec change |

## Who decides

The user designs the architecture and makes the decisions, and is responsible for what the code
does. AI speeds up the coding; it does not decide for the user.

- When a choice comes up (structure, naming, an approach, a trade-off), lay out the options
  with a recommendation and let the user choose. Do not pick one and carry on.
- Work one task at a time: one OpenSpec task, or outside OpenSpec, one small group of related
  edits. When it is done, stop: show what changed and why, then wait until the user has
  reviewed and understood it before starting the next one.
- Keep each task small enough to review in one sitting.
- In a plan (`design.md` and the rest), a decision is one the user made. A choice made while
  drafting goes under "Open questions", with options and a recommendation, until the user
  settles it.
- Do only what the task says. Something else worth fixing, found along the way, is reported
  and left alone until the user asks for it.
- When a task is done, report it the same way each time:
  - the overall change in a few bullets: what was added, removed or merged, and why; not a
    walkthrough of every file;
  - the files changed, as a short list of paths;
  - what deserves a careful look (a subtle line, a trade-off, an edge case);
  - how to check it works (the test to run, or what to try in the app).

## Picking up work

- Run `openspec list` first. If a change is active, continue it.
- If none is active, ask the user what the next change is, and confirm its scope before
  writing any artifacts.
- Work one change at a time: propose (`/openspec-propose`), let the user review, apply
  (`/openspec-apply-change`), have the user verify, then finish it (`git-workflow` skill).
- During planning, ask instead of assuming.

## Builds and tests

- Do not run `cargo build`, `cargo test`, `npm install`, `npm test`, `npm run build`,
  `npm run tauri dev` or `npm run tauri:dev` yourself unless the user says it is allowed. 
  Ask the user to run them (for example `! cd src-tauri && cargo test`) and read the output
  they paste back.
- Mark a task done only after the user's run confirms it.

## Commits, pushes and pull requests

Ask the user before every commit, push, merge or pull request, saying what goes where, and wait
for a yes. The `git-workflow` skill says where changes go, not that asking can be skipped.
