# Tasks

## 1. One file per page

- [x] 1.1 Move each page, its own rows and the shared rows into their files; verify
  `npx tsc --noEmit` is clean, `npm test` passes and every line of the old file is in one of
  the new ones

## 2. Check in the app

- [x] 2.1 User check: every Settings page opens and its rows work as before

## Workflow follow-up

- No `CHANGELOG.md` line: users see no change.
- Archive the change (`/openspec-archive-change`); it has no delta specs.
- Collected on `refactor/shared-conversation-delete` with #222's other parts.
