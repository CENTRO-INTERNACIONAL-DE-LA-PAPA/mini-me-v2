# Tasks

## 1. One data adapter

- [x] 1.1 Replace the 13 classes with `DataTrait` and `DATA_TRAITS`, register them in
  `load_adapters`, and declare `Adapter.info` as a plain attribute; verify
  `cd sidecar && uv run pytest` passes and `load_adapters()` returns the same 18 IDs with the
  same providers as before

## 2. Check in the app

- [x] 2.1 User check: Profile Data (no model) and one data Trait that uses a model, such as
  Validate Data, both answer on a table

## Workflow follow-up

- No `CHANGELOG.md` line: users see no change.
- Archive the change (`/openspec-archive-change`); it has no delta specs.
- Collected on `refactor/shared-conversation-delete` with #222's other parts; one PR into
  `dev` at the end.
