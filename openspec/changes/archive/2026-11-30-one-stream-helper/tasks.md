# Tasks

## 1. One stream helper

- [x] 1.1 Add `stream` and `Streamed` to `adapters/providers.py` (moving `ENDING_FIELDS`), and
  use them in the reply, the Workflow summary and the draft; verify `cd sidecar && uv run
  pytest` passes

## 2. Check in the app

- [x] 2.1 User check: a Mini-Me replies (and one that uses a tool, so its reply comes in two
  parts); Investigator's Workflow summary is written; a document draft is written

## Workflow follow-up

- No `CHANGELOG.md` line: users see no change.
- Archive the change (`/openspec-archive-change`); it has no delta specs.
- Collected on `refactor/shared-conversation-delete` with #222's other parts.
