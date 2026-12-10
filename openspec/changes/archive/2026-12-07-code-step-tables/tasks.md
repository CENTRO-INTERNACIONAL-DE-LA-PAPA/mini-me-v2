# Tasks

## 1. Code Steps show tables (sidecar)

- [x] 1.1 In `sidecar/src/mini_me_sidecar/adapters/code.py`, make `bounded()` return `saved` as
  `{ asset_id, name }` for each saved file. Verify: `cd sidecar && uv run pytest` passes.
- [x] 1.2 Offer `MODEL_TOOLS["show_table"]` next to `run_python` in the code adapter, and add one
  sentence to `CODE_RULE`: show the tables worth seeing with show_table by the saved file's ID,
  rather than printing them in full. Verify: `cd sidecar && uv run pytest` passes.
- [x] 1.3 Update the "code" Trait's adapter description wherever the app or `docs/` says a code
  Trait has only the run Python Tool. Verify: `grep -rn "one tool" docs src sidecar/src` finds
  no stale wording.

## 2. One "Show code" card (UI)

- [x] 2.1 Revert the per-card toggles in `src/components/interactive/code-run.tsx` and
  `code-output.tsx`, keeping `CollapseButton` and `useOpen` in `ComponentCard.tsx` for the new
  card. Verify: `git diff dev -- src/components/interactive/code-run.tsx
  src/components/interactive/code-output.tsx` is empty.
- [x] 2.2 Add the "Show code" card: `StepComponents` folds consecutive `code-run` and
  `code-output` components (except a `code-run` asking for approval) into one collapsible card
  titled "Show code" with the number of runs, expanded when the last run failed; the reply's own
  component list draws through `StepComponents` too. Verify: `npx tsc --noEmit` and `npm test`
  pass.

## 3. Check in the app

- [x] 3.1 In Mini-Me Canary, ask Coder "#trial.csv what is the mean yield per variety?" with
  "Ask before each run": the code shows with Run / Don't run; after the reply, its runs are one
  collapsed "Show code · N runs" card above the table of means, and expanding it shows each run's
  code and output. Then a reply whose last run fails (for example "use the column Yield") shows
  the card expanded with the error.

## Workflow follow-up

- Once PR #270 is merged into `dev`, rerun the data Mini-Me evaluation's code variant and check
  that "EDA, typical" now passes its "table" check.
- Add a line to `CHANGELOG.md` under "Improved", archive the change and open its PR into `dev`.
