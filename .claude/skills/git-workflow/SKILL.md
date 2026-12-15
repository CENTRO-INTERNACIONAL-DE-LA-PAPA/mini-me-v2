---
name: git-workflow
description: Mini-Me's commits, branches, pull requests, issues, labels, milestones and changelog lines. Load before any commit, push, branch, merge, issue or pull request, and when finishing a change.
---

# Git workflow

Always ask before a commit, push, merge or PR (AGENTS.md).

## Commits and branches

- [Conventional Commits](https://www.conventionalcommits.org): `<type>(<scope>): <description>`,
  e.g. `feat(routing): ask Jev which Mini-Me answers`. Types: `feat`, `fix`, `docs`, `refactor`,
  `test`, `build`, `ci`, `perf`, `style`, `chore`. The scope names the app area.
- A breaking change (existing Projects, library files or released apps can't handle it) gets a
  `BREAKING CHANGE:` footer. Never `!`.
- No AI co-author or attribution trailers in commits, issues or PRs.
- Branches: `<type>/<short-kebab-name>`, e.g. `fix/sidecar-bundle`.

## Where changes go

| Change | Route |
|---|---|
| No behaviour change (docs, comments, samples, config) | commit and push to `dev` |
| Logic or behaviour, every OpenSpec change | branch from `dev`, PR into `dev`, merge after the user approves, `gh pr merge --merge` |
| `dev` into `main` | only when the user asks; this cuts a release (`releases` skill) |

Unsure whether it's small? Ask. CI runs on PRs into `dev` or `main`, not on direct pushes.

## Issues and PRs

- Title in Conventional Commits format, e.g. `fix(ui): show why a reply failed`.
- Body from `.github/ISSUE_TEMPLATE/issue.md` or `.github/pull_request_template.md`.
- Labels: existing ones only (`gh label list`).
  - One type: `type:feature` (new for users), `type:qol` (existing works better), `type:bug`,
    `type:maintenance` (users never see it), `type:docs`. Plus `exploration` for an idea.
  - Issues also: one `priority:*` (`high`, `medium`, `low`, `later`), one `effort:*`. Say which you
    guessed.
  - No scope labels.
- Target release: a milestone named after the version (e.g. `0.8.3`), on issues only.

## Finishing a change

1. If users will notice it, add a plain-language line to `CHANGELOG.md` under "New", "Improved"
   or "Fixed". The first change after a release replaces that release's notes.
2. Archive it (`/openspec-archive-change`), syncing its specs into `openspec/specs/`.
3. Ask, then open the PR into `dev`.
