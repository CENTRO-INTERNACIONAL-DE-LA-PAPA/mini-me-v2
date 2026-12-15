# Working on Mini-Me v2

Product overview and concepts are in `README.md`.
The glossary, architecture rules and per-artifact rules are in `openspec/config.yaml`;
follow them exactly.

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
  - the files changed, as `path:line` links;
  - why each change is there;
  - what deserves a careful look (a subtle line, a trade-off, an edge case);
  - how to check it works (the test to run, or what to try in the app).

## Picking up work

- Run `openspec list` first. If a change is active, continue it.
- If none is active, ask the user what the next change is, and confirm its scope before
  writing any artifacts.
- Work one change at a time: propose (`/openspec-propose`), let the user review, apply
  (`/openspec-apply-change`), have the user verify, then finish (below).
- During planning, ask instead of assuming; the user prefers questions to guesses.

## Builds and tests

- Do not run `cargo build`, `cargo test`, `npm install`, `npm test`, `npm run build`,
  `npm run tauri dev` or `npm run tauri:dev` yourself unless the user says it is allowed on
  the current machine: antivirus software has blocked builds started by Claude. Ask the user
  to run them (for example `! cd src-tauri && cargo test`) and read the output they paste
  back.
- Mark a task done only after the user's run confirms it.

## Finishing a change

1. If users will notice the change, add its line to `CHANGELOG.md` under "New", "Improved" or
   "Fixed", in plain language. The first change after a release replaces that release's notes.
2. Archive the change (`/openspec-archive-change`), syncing its delta specs into `openspec/specs/`.
3. Ask the user, then open the change's pull request into `dev` (see below).

## Commits

- Commit messages follow [Conventional Commits](https://www.conventionalcommits.org):
  `<type>(<optional scope>): <description>`, for example `feat(routing): ask Jev which
  Mini-Me answers` or `docs: link the first Mini-Me version`. Use the types `feat`, `fix`,
  `docs`, `refactor`, `test`, `build`, `ci`, `perf`, `style` and `chore`. Do not use `!`
  after the type; describe a breaking change in a `BREAKING CHANGE:` footer instead.
- Branch names are `<type>/<short-kebab-name>`, with the same types, for example
  `feat/routing` or `fix/sidecar-bundle`.
- Commit, issue and PR messages carry no Claude co-author or attribution trailers.

## Branches and pull requests

- Ask the user before every commit, push, merge or pull request, saying what goes where,
  and wait for a yes. The rules below say where changes go, not that asking can be skipped.
- `dev` is where all work lands. Every change goes through `dev` first; nothing is pushed
  or merged to `main` by Claude. When enough has gathered on `dev`, the user merges `dev`
  into `main` and cuts a release.
- Small, non-breaking changes (documentation, comments, README edits, sample
  files, config that changes no behaviour) are committed and pushed directly to `dev`.
- Anything that changes logic or behaviour, and every OpenSpec change, is developed on its
  own branch from `dev` and reaches `dev` through a pull request into `dev`. Ask the user
  before opening a PR, and merge it only once the user has reviewed and approved it, with a
  merge commit (`gh pr merge --merge`).
- Every PR targets `dev`. The only PR into `main` is the one that merges `dev` into `main`,
  opened only when the user asks for it.
- CI (`.github/workflows/ci.yml`) runs the tests on every pull request into `dev` or
  `main`; direct pushes to `dev` are not tested.
- When unsure whether a change is small, ask.
- Issues and PRs follow the templates below. Titles follow the Conventional Commits format
  used for commits, for example `fix(ui): show why a reply failed`. GitHub pre-fills the same
  templates from `.github/ISSUE_TEMPLATE/issue.md` and `.github/pull_request_template.md`;
  keep them in step with this file.

### Issue template

```markdown
## Summary
One or two sentences: what is wrong, or what is wanted.

## Context
Why it matters, and links to the OpenSpec change or related issues.

## Steps to reproduce
(Bugs only.)
1. …

**Expected:** …
**Actual:** …

## Scope
- In: …
- Out: …

## Acceptance criteria
- [ ] …
```

### Pull request template

```markdown
## Summary
What this changes and why, in one to three sentences.

Closes #…
OpenSpec change: `openspec/changes/<name>/`
(Keep only the links that apply.)

## Changes
- …

## How it was tested
- [ ] `cd src-tauri && cargo test`
- [ ] `npm test`
- [ ] `cd sidecar && uv run pytest`
- [ ] In the app: …

## Notes for review
Risks, follow-ups, decisions the reviewer should know about, screenshots.
```

## Code conventions

`npm run lint` checks the rules below that a tool can check (`docs/development.md`, "Checks").

- Put imports at the top of the file. Import inside a function or condition only for a
  reason you can name, and state it in a comment: an optional or platform-specific module,
  a package that is slow to load and that most runs never use, or an import that must run
  after something else (such as reserving stdout in the sidecar). In TypeScript the
  equivalent is a dynamic `import()`, used only to split off code that loads on demand.
- Name a file after what it holds, so a reader can guess the file from the feature.
- Dependencies point one way: a lower module (storage, Assets) never calls a higher one
  (Conversations, the commands). When two modules need each other, the shared piece moves.
- Write code directly: no function that only forwards a call, no trait or interface with one
  implementation.
- Write a block of code once: its second copy becomes a helper in the file of its concern, never
  in a catch-all module. Merge only code that does the same thing; code that only looks alike
  stays apart.
- When a linter rule makes code read worse than a person would write it, raise it with the user;
  whether the rule changes or the code does is decided case by case.
- A function that does several things in turn is split into named steps.
- Delete code nothing calls, exports nothing imports, and code that exists only for a test.

## Tests

No test by default. A test exists only to catch a failure that using the app would not show,
or that would cost data. Write or keep one only when it guards against:

1. **Lost or damaged data:** saving and loading Projects, database migrations, replaying events,
   writing files.
2. **The processes disagreeing:** the protocol fixtures shared by the UI, the Rust core and the
   sidecar.
3. **Crashes on input the app does not control:** the user's files (CSV, Excel), malformed model
   answers, broken user-made library entries, a sidecar that stops.
4. **Safety:** Project-folder confinement, secrets never leaking.
5. **Silently wrong results the user relies on:** the numbers a data Trait computes.

Everything else is not tested: UI rendering, wording and labels; happy paths that using the
feature once would show working; what the compiler or `tsc` catches; version numbers,
constants, one-line lookups and the content of the built-in library; what a dependency already
guarantees (testing how our code uses it is fine); anything that needs a fake AI model.

- Add a test only when the user agreed to it.
- At most one test per guarded behaviour, with the smallest input that shows it; cases of one
  rule go in one test.
- No skipped or `#[ignore]`d tests, and no code that exists only for a test.
- Rust tests stay inline at the end of each file in `#[cfg(test)] mod tests { … }`. Frontend
  tests are `*.test.ts` files next to the code they test. Sidecar tests use pytest and live in
  `sidecar/tests/` as `test_<module>.py`.
- Evaluations (`sidecar/evals/`) are not tests: they call real models, cost money and are run by
  hand, never in CI or with the tests (`docs/development.md`).

## Comments

A comment is written for someone who opens the file a year from now and sees only the code as
it is. It must still be true and useful if the git history and the conversation were deleted.

- Write only what the code cannot say: what a non-obvious function or type is for, why a
  choice was made (as a present-tense fact: a constraint, an invariant, an outside quirk),
  contracts (units, side effects, errors) that names and types don't show, warnings about
  what breaks if the code is "simplified", and pointers to a spec or issue.
- Never describe the change: no history ("changed from", "previously", "no longer"), no
  edit markers ("NEW", "fix here"), no references to the conversation or the user ("as
  discussed"), no notes about removed code. That belongs in the commit or PR.
- Don't narrate the obvious, don't restate names or types, and don't hedge ("not sure why
  this works"). Improve a name rather than explain it.
- One line by default. Not every function needs a comment.
- New code adds no comment unless its contract cannot be shown by its name and signature, and
  then one line. Prefer a better name over any comment.
- No divider or banner comments. If a file seems to need sections, say so to the user.
- When a change makes an existing comment wrong, reword it. Leave other existing comments
  alone; list any that break these rules (`path:line` and why) for the user.
- Before finishing a task, reread the comments you wrote and drop any that mention a previous
  state, refer to the conversation or "the fix", or restate the next line.
