# Tasks

Tests: none; the sort is a UI order checked by looking (testing skill).

## 1. Trait order

- [x] 1.1 Sort the Traits in `MiniMeEditor.tsx` by name (`localeCompare` with `numeric` and base sensitivity) and pass the sorted list to `WorkflowCanvas` and `StepInspector`; verify with `npx tsc --noEmit`, then in the app: in a user-made Mini-Me's Workflow tab, the Trait step picker and the inspector's Trait dropdown both list Traits A to Z, with "Trait 2" before "Trait 10".

## Workflow follow-up

- Add a line under "Improved" in `CHANGELOG.md`.
- Archive the change with `/openspec-archive-change`, then ask before opening the PR into `dev`.
