# Contributing to Mini-Me

Thank you for helping with Mini-Me. This page sums up how work is done here.

## Setting up

[docs/development.md](docs/development.md) covers the requirements, running the app from source
as Mini-Me Canary, and the tests and checks.
[docs/architecture.md](docs/architecture.md) explains how the UI, the Rust core and the Python
sidecar work together, and [DESIGN.md](DESIGN.md) holds the design rules for the interface.

On Windows, PowerShell may refuse to run `npm` and `npx` because its execution policy blocks
scripts. Use `npm.cmd` and `npx.cmd` instead, for example `npm.cmd run tauri:dev`.

## Picking up work

- **Issues.** Work starts from an issue that follows the
  [issue template](.github/ISSUE_TEMPLATE/issue.md): summary, context, steps to reproduce for
  bugs, scope and acceptance criteria.
- **Labels.** Every issue and pull request has one type: `type:feature` (something new users can
  do), `type:qol` (something existing works better), `type:bug`, `type:maintenance` (never seen
  by users) or `type:docs`, plus `exploration` for an idea to investigate. Issues also get a
  `priority:…` (`high`, `medium`, `low`, `later`) and an `effort:…`. The release an issue is
  planned for is its milestone, named after the version.
- **OpenSpec.** Every change to logic or behaviour is specified first as an
  [OpenSpec](https://github.com/Fission-AI/OpenSpec) change in [`openspec/`](openspec/), before
  any code is written. The glossary and the architecture rules are in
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
  is merged into it to cut a release.
- **Branches** start from `dev` and are named `<type>/<short-kebab-name>`, for example
  `feat/routing` or `fix/sidecar-bundle`.
- **Commits** follow [Conventional Commits](https://www.conventionalcommits.org):
  `<type>(<optional scope>): <description>`, for example `fix(ui): show why a reply failed`. The
  types are `feat`, `fix`, `docs`, `refactor`, `test`, `build`, `ci`, `perf`, `style` and
  `chore`. A breaking change is described in a `BREAKING CHANGE:` footer, not with `!`.
- **Pull requests** go into `dev`, with a title in the same format and a description following
  the [pull request template](.github/pull_request_template.md). CI runs the tests and checks on
  every pull request. A pull request is merged once it has been reviewed and approved, with a
  merge commit (not squash or rebase).
- **Small changes.** Maintainers may commit changes that alter no behaviour (documentation,
  comments, sample files, config) straight to `dev`. Direct pushes are not tested, so anything
  that changes logic or behaviour goes through a pull request. When unsure, open one.
- **The changelog.** If users will notice the change, add a line to
  [`CHANGELOG.md`](CHANGELOG.md) under "New", "Improved" or "Fixed", in plain language.

## Keeping existing data working

People already use Mini-Me with their own Projects and library files. A change keeps them working:
a database change comes with a migration, stored events are never edited, an Interactive
Component's data changes by adding a version, and a protocol change bumps the protocol version on
both sides. Anything else is a breaking change and is marked as one.

## Tests

There is no test by default. A test exists only to catch a failure that using the app would not
show, or that would cost data:

1. lost or damaged data: saving and loading Projects, migrations, replaying events, writing files;
2. the UI, the Rust core and the sidecar disagreeing about their shared protocol;
3. crashes on input the app does not control: the user's files, malformed model answers, broken
   user-made library entries, a sidecar that stops;
4. safety: Project-folder confinement, secrets never leaking;
5. silently wrong results the user relies on, such as the numbers a data Trait computes.

UI components, wording, what using a feature once would show working, what the compiler catches
and anything that needs a fake AI model are not tested. Keep to one test per guarded behaviour,
with the smallest input that shows it. Rust tests sit at the end of their file, frontend tests are
`*.test.ts` files next to their code, and sidecar tests are in `sidecar/tests/`.

## Code and comments

Run `npm run lint` before pushing; it checks what a tool can check. In short:

- The Rust core owns everything durable; the sidecar only runs Traits. The two never do the same
  job.
- Imports go at the top of the file, unless there is a reason you can name in a comment.
- A file is named after what it holds. Dependencies point one way: lower modules never call
  higher ones.
- A block of code written twice becomes a helper in the file of its concern.
- Positional data is read into named structs or types, not long tuples.
- Code nothing calls is deleted.
- When a lint rule makes code read worse than a person would write it, change the rule, not the
  code, and say why in the pull request.
- A comment says only what the code cannot: why, contracts, warnings. It must stay true a year
  from now with the git history gone, so it never describes the change ("previously", "fixed
  here"). Prefer a better name to a comment.
- In the interface, follow [DESIGN.md](DESIGN.md): reuse existing components and values, use
  Tailwind's own scale, and take colours only from the theme tokens.

## Licence

Mini-Me is released under the [GNU General Public License, version 3 or later](LICENSE). By
contributing, you agree that your contribution is released under the same licence
(GPL-3.0-or-later).
