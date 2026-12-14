# Spec Delta

## Purpose

The automated checks every change to Mini-Me's code passes before it merges: the lint, format
and convention rules for the Rust core, the Python sidecar and the UI, how a contributor runs
them, and how CI enforces them.

## ADDED Requirements

### Requirement: Checked code
The checks SHALL cover the Rust core (`src-tauri/src`), the Python sidecar (`sidecar/`) and the
code-run guard (`src-tauri/runner/`), and the UI (`src/`) with the developer scripts
(`scripts/`, `sidecar/evals/`). The shadcn components in `src/components/ui/` SHALL be checked for
formatting only.

#### Scenario: Problem in a shadcn component
- **WHEN** a file in `src/components/ui/` exports something nothing imports
- **THEN** the checks pass

#### Scenario: Unformatted shadcn component
- **WHEN** a file in `src/components/ui/` is not formatted
- **THEN** the checks fail and name that file

### Requirement: Checking everything with one command
`npm run lint` SHALL run every check on all checked code and fail when any check fails, naming
each violation with its file, line and rule. It SHALL change no file.

#### Scenario: Clean code
- **WHEN** no check finds a violation and a contributor runs `npm run lint`
- **THEN** it exits successfully

#### Scenario: A violation
- **WHEN** a Python function has an import inside it with no stated reason
- **THEN** `npm run lint` fails and names the file, the line and the rule

### Requirement: Formatting with one command
`npm run format` SHALL format all checked code in the three languages, after which the format
checks pass. Formatting SHALL change only layout, never what the code does.

#### Scenario: Formatting an unformatted file
- **WHEN** a Rust file is not formatted and a contributor runs `npm run format`
- **THEN** the file is formatted and `npm run lint` reports no formatting violation for it

### Requirement: Same results for every contributor
Every check tool SHALL run at a version pinned in the repository, and the Rust toolchain SHALL
be pinned, so the checks give the same result on any machine and in CI. A tool version SHALL
change only through a change to the repository.

#### Scenario: A new Rust release
- **WHEN** a new stable Rust version with new Clippy warnings comes out
- **THEN** the checks give the same result as before until the pinned version is changed

### Requirement: CI enforces the checks
Every pull request into `dev` or `main` SHALL run all checks, and the run SHALL fail when any
check fails.

#### Scenario: Pull request with a violation
- **WHEN** a pull request into `dev` adds an unformatted Python file
- **THEN** its CI run fails

#### Scenario: Clean pull request
- **WHEN** a pull request into `dev` passes every check and every test
- **THEN** its CI run succeeds

### Requirement: Function size
The checks SHALL fail on a function longer than 80 lines, not counting blank lines and comments,
or with a complexity above 15. In Python, where lines are not counted, they SHALL fail on a
function with more than 50 statements.

#### Scenario: Long function
- **WHEN** a TypeScript function has 81 lines of code
- **THEN** the checks fail and name the function

#### Scenario: Complex function
- **WHEN** a Rust function has a cognitive complexity of 16
- **THEN** the checks fail and name the function

### Requirement: Imports at the top
The checks SHALL fail on an import placed after other code or inside a function, unless a
comment right above it states its reason. A TypeScript dynamic `import()` SHALL be allowed.

#### Scenario: Inline import with a reason
- **WHEN** a Python function imports a slow, rarely used package and a comment above it states why
- **THEN** the checks pass

#### Scenario: Inline import without a reason
- **WHEN** a Python function imports a module with no reason stated
- **THEN** the checks fail

### Requirement: Unused code
The checks SHALL fail on an unused import or variable in any language, on Rust code nothing
calls, on a UI file nothing uses, on a UI export nothing imports, and on a declared npm
dependency nothing uses.

#### Scenario: Unused export
- **WHEN** a UI module exports a function no other module imports
- **THEN** the checks fail and name the export

#### Scenario: File used only by configuration
- **WHEN** a script is referenced only from a tool's configuration file
- **THEN** the checks treat it as used

### Requirement: Blocks written twice
The checks SHALL fail when the same block of 8 or more lines appears twice in checked code.

#### Scenario: Copied block
- **WHEN** two Rust functions contain the same 10 lines
- **THEN** the checks fail and name both places

### Requirement: Comment and separator conventions
The checks SHALL fail on a divider or banner comment (a comment made of a run of repeated
characters such as `-`, `=` or `*`, alone or around a title) and on the `·` character anywhere
in checked code.

#### Scenario: Divider comment
- **WHEN** a TypeScript file contains `// ---------- Helpers ----------`
- **THEN** the checks fail and name the line

#### Scenario: Middle dot in a label
- **WHEN** a UI string contains `·`
- **THEN** the checks fail and name the line

### Requirement: No skipped tests
The checks SHALL fail on a test that is skipped or ignored: `#[ignore]` in Rust, `.skip` or
`.todo` in a frontend test, and `skip` or `skipif` in a sidecar test.

#### Scenario: Ignored Rust test
- **WHEN** a Rust test is marked `#[ignore]`
- **THEN** the checks fail and name the test

### Requirement: Common mistakes
The checks SHALL fail on the mistakes each language's linter flags by default, and in the UI on
a promise that nothing awaits or handles and on breaking the rules of React hooks.

#### Scenario: Unhandled promise
- **WHEN** a UI event handler starts an async call and nothing awaits it or handles its error
- **THEN** the checks fail and name the line
