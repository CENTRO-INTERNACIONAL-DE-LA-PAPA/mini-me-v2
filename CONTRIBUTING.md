# Contributing to Mini-Me

Thank you for helping with Mini-Me. This page says how work is done here; the files it links to
hold the details. [`CLAUDE.md`](CLAUDE.md) holds the full rules. It is written for the AI
assistant used on this project, and the same rules apply to people.

## Setting up

[docs/development.md](docs/development.md) covers the requirements, running the app from source
as Mini-Me Canary, the tests, Canary builds and releases.
[docs/architecture.md](docs/architecture.md) explains how the UI, the Rust core and the Python
sidecar work together.

On Windows, PowerShell may refuse to run `npm` and `npx` because its execution policy blocks
scripts. Use `npm.cmd` and `npx.cmd` instead, for example `npm.cmd run tauri:dev`.

## Picking up work

- **Issues.** Work starts from an issue. New issues follow the
  [issue template](.github/ISSUE_TEMPLATE/issue.md): summary, context, steps to reproduce for
  bugs, scope and acceptance criteria. Labels say what an issue is (`bug`, `enhancement`,
  `documentation`, `exploration`), which part of the app it touches (`scope:…`), how soon it is
  wanted (`priority:…`) and how big it is (`effort:S`, `effort:M`, `effort:L`).
- **OpenSpec.** Every change to logic or behaviour is specified first as an
  [OpenSpec](https://github.com/Fission-AI/OpenSpec) change in [`openspec/`](openspec/), before
  any code is written. The glossary, architecture rules and rules for each artifact are in
  [`openspec/config.yaml`](openspec/config.yaml).
  1. Run `openspec list`. If a change is active, continue it rather than starting another.
  2. Propose the change: its proposal, design, specs and tasks under `openspec/changes/<name>/`.
     Have it reviewed before writing code.
  3. Apply it, one task at a time, each small enough to review in one sitting.
  4. When it is done and verified, archive it, which syncs its specs into `openspec/specs/`.
- **One change at a time.** Something else worth fixing, found along the way, gets its own issue
  rather than going into the current change.

## Branches, commits and pull requests

- **`dev` is where all work lands.** `main` holds released versions only: it changes when `dev`
  is merged into it to cut a release ([docs/development.md](docs/development.md#cutting-a-release)).
  Nothing else is pushed or merged to `main`.
- **Branches** start from `dev` and are named `<type>/<short-kebab-name>`, for example
  `feat/routing` or `fix/sidecar-bundle`.
- **Commits** follow [Conventional Commits](https://www.conventionalcommits.org):
  `<type>(<optional scope>): <description>`, for example `fix(ui): show why a reply failed`. The
  types are `feat`, `fix`, `docs`, `refactor`, `test`, `build`, `ci`, `perf`, `style` and
  `chore`. Do not use `!` after the type; describe a breaking change in a `BREAKING CHANGE:`
  footer.
- **Pull requests** go into `dev`, with a title in the same Conventional Commits format and a
  description following the [pull request template](.github/pull_request_template.md): summary
  with the issue and OpenSpec links, changes, how it was tested, and notes for review. CI runs
  the tests on every pull request into `dev` or `main`.
- **Merging.** A pull request is merged once it has been reviewed and approved, with a merge
  commit (not squash or rebase).
- **Small changes.** Maintainers may commit changes that alter no behaviour (documentation,
  comments, sample files, config) straight to `dev`. Direct pushes are not tested, so anything
  that changes logic or behaviour goes through a pull request. When unsure, open one.
- **The changelog.** If users will notice the change, add a line to
  [`CHANGELOG.md`](CHANGELOG.md) under "New", "Improved" or "Fixed", in plain language. The
  first change after a release replaces that release's notes.

## Tests

There is no test by default. A test exists only to catch a failure that using the app would not
show, or that would cost data. Write one only when it guards against:

1. lost or damaged data: saving and loading Projects, migrations, replaying events, writing files;
2. the UI, the Rust core and the sidecar disagreeing about their shared protocol;
3. crashes on input the app does not control: the user's files, malformed model answers, broken
   user-made library entries, a sidecar that stops;
4. safety: Project-folder confinement, secrets never leaking;
5. silently wrong results the user relies on, such as the numbers a data Trait computes.

UI rendering, wording, happy paths that using the feature once would show, what the compiler
catches and anything that needs a fake AI model are not tested. Keep to one test per guarded
behaviour, with the smallest input that shows it. Rust tests sit at the end of their file,
frontend tests are `*.test.ts` files next to their code, and sidecar tests are in
`sidecar/tests/`. The Tests section of [`CLAUDE.md`](CLAUDE.md#tests) has the full rules.

## Code and comments

In short:

- Imports go at the top of the file, unless there is a reason you can name in a comment.
- A block of code written twice becomes a helper in the file of its concern.
- Positional data is read into named structs or types, not long tuples.
- Code nothing calls is deleted.
- A comment says only what the code cannot: why, contracts, warnings. It must stay true a year
  from now with the git history gone, so it never describes the change ("previously", "fixed
  here"). Prefer a better name to a comment.

The Code conventions and Comments sections of [`CLAUDE.md`](CLAUDE.md#code-conventions) have the
full rules, and [DESIGN.md](DESIGN.md) holds the design rules for the interface.

## Licence

Mini-Me is released under the [GNU General Public License, version 3 or later](LICENSE). By
contributing, you agree that your contribution is released under the same licence
(GPL-3.0-or-later).
