# Tasks

## 1. One delete

- [x] 1.1 Move the ten statements into `conversations::delete_rows`, called by
  `conversations::delete` and `comments::delete` after their checks; verify
  `cd src-tauri && cargo test` passes with no warnings

## 2. Check in the app

- [x] 2.1 User check: deleting a Conversation and deleting a comment thread both work, and
  neither leaves the other's list showing it

## Workflow follow-up

- No `CHANGELOG.md` line: users see no change.
- Archive the change (`/openspec-archive-change`); it has no delta specs.
- Ask the user, then open the pull request into `dev`, referencing #222.
