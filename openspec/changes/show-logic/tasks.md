# Tasks

Tasks are grouped by process (**Rust core**, **Python sidecar**, **React UI**) so authors can
work in parallel without file collisions once the protocol shapes in Section 1 are confirmed
(or in parallel against the agreed fixture schema). Per `CLAUDE.md`, tests are included only
where they guard against lost/damaged data, cross-process protocol disagreement, crashes on
uncontrolled input, or safety invariants.

## 1. Rust core (event protocol, SQLite migration, sidecar link)

- [ ] 1.1 Add `LogicKind` (`action`, `assumption`), `LogicEntry` (`kind`, `text`, optional
  `correction`, `component_ids`, optional `step_index`, with
  `#[serde(default, skip_serializing_if = "Option::is_none")]` on `correction` and `step_index`)
  and `EventKind::LogicAdded { message_id, entry }` to `src-tauri/src/protocol.rs`, and add
  `logic: Vec<LogicEntry>` to `MessageView`. Verify: `cargo test` compiles `protocol.rs` tests.
- [ ] 1.2 Bump `SCHEMA_VERSION` from 15 to 16 in `src-tauri/src/projects/db.rs` and add
  migration 16 creating `message_logic (message_id, position, kind, text, correction,
  component_ids, step_index)` with primary key `(message_id, position)` and foreign key to
  `messages(id)`. Add one inline migration test (`at_version(15, ...)` → `open`) verifying
  existing Projects upgrade cleanly and accept `message_logic` rows. Verify: `cd src-tauri &&
  cargo test projects::db`.
- [ ] 1.3 Project `EventKind::LogicAdded` in `src-tauri/src/projects/store.rs`
  (`apply_projection`) and load `logic` rows in `position` order in `message_views`. Add
  `append_logic` and `DELETE FROM message_logic WHERE message_id IN (...)` in
  `src-tauri/src/conversations.rs` (`delete_rows`), rejecting non-streaming replies and
  stripping any `component_id` that does not belong to `message_id`. Add inline tests for: (a)
  deleting a Conversation that has `message_logic` rows with foreign keys enabled, and (b)
  stripping a `component_id` belonging to another message (replay vs `open_conversation` parity
  is tested via `replay.json` in 1.5). Verify: `cd src-tauri && cargo test projects::store
  conversations`.
- [ ] 1.4 Bump `SIDECAR_PROTOCOL` from 24 to 25 and add `SidecarFrame::RunLogic { run_id,
  call_id, kind, text, correction, component_ids }` in `src-tauri/src/sidecar/link.rs` (with
  `#[serde(default, skip_serializing_if = "Option::is_none")]` on `correction`). Handle
  `RunLogic` inline on the reader thread in `src-tauri/src/sidecar/runs.rs` (`Runs::handle`),
  resolving `step_index` from `run.calls.get(&call_id)` → `latest_step_index`, trimming empty
  text, bounding length to 2,000 characters, and ignoring frames for closed runs. Verify: `cd
  src-tauri && cargo test sidecar`.
- [ ] 1.5 Update the shared protocol fixtures: add `logic.added` examples (one `"action"`
  linked to a component without `correction`, one `"assumption"` with `correction`) to
  `src-tauri/fixtures/events.json`, add `logic.added` events and `logic: [...]` fields on
  `opened.messages` in `src-tauri/fixtures/replay.json`, and add two `run.logic` examples (an
  `"action"` without `correction` and an `"assumption"` with `correction`) to
  `src-tauri/fixtures/sidecar-frames.json`. Verify: `cd src-tauri && cargo test` passes all
  fixture round-trip and replay tests.

## 2. Python sidecar (link, data Traits, Tool calls, Asta & Dataverse)

- [ ] 2.1 Bump `PROTOCOL` from 24 to 25 in `sidecar/src/mini_me_sidecar/link.py` and add
  `CallContext.logic(kind, text, *, component_ids=(), correction=None)` in
  `sidecar/src/mini_me_sidecar/context.py` (sending `run.logic` with `run_id` and `call_id`,
  omitting `correction` when `None`, only while `not self.ended`). Verify: `cd sidecar && uv
  run pytest` passes the shared `sidecar-frames.json` fixture check (`SentFrames`).
- [ ] 2.2 Add `sheet_defaulted: bool = False` on `Table` (alongside its existing `sheets:
  list[str]`) in `sidecar/src/mini_me_sidecar/adapters/data/tables.py`, and update `_show_chart`
  and `_draw` in `sidecar/src/mini_me_sidecar/adapters/data/replies.py` to return `str | None`
  (`component_id` when shown). Add a small per-call logic collector helper in
  `adapters/data/replies.py` so shared read/fallback entries link cleanly to all
  `component_id`s a Trait call produces (and flush with `component_ids=[]` if a call ends
  without components). Verify: `cd sidecar && uv run pytest`.
- [ ] 2.3 Emit deterministic plain-language actions and assumptions from the core data Traits
  in `sidecar/src/mini_me_sidecar/adapters/data/` (*Profile Data*, *Validate Data*, *Clean
  Data*, *Join Data*, *Plot*): files read with row/column counts, fallback table without `#`,
  default Excel sheet, extra ignored tables, default `left` join and shared-key fallback, key
  type coercion, cleaning changes and held-back destructive actions, chart summaries, default
  `mean` aggregate, omitted missing rows, 2 MiB sampling, and dropped log scales. Add one
  focused pytest exercising the pure Python helpers (`parse_table` setting `sheet_defaulted` on
  a multi-sheet workbook, the `shared_key`/default-join helper, and the chart-assumption
  helper) with no fake AI model. Verify: `cd sidecar && uv run pytest`.
- [ ] 2.4 Emit deterministic plain-language actions and assumptions from the Exploratory Data
  Analysis and Diagnostic Analytics Traits in `sidecar/src/mini_me_sidecar/adapters/data/`
  (*Describe Variables*, *Find Correlations*, *Detect Outliers*, *Find Clusters*, *Compare
  Groups*, *Find Drivers*, *Check Confounders*, *Analyze Trends*): default Pearson method,
  default 1.5 IQR threshold, all-columns default, k-means fallback over 20,000 rows, `k` chosen
  by silhouette score, largest reference group, omitted missing rows and small groups/subgroups,
  linked to each Trait's produced `table` and `chart` component IDs. Verify: `cd sidecar && uv
  run pytest`.
- [ ] 2.5 Auto-record Tool calls for `prompt` and `code` Traits in
  `sidecar/src/mini_me_sidecar/adapters/model_chat.py` (`run_tool`): format plain-language
  entries for `read_file` (plus default Excel sheet assumption when applicable),
  `read_component`, `save_file`, `show_table` (linked to its returned `component_id` and any
  default Excel sheet assumption), `show_image`, `write_document`, `suggest`, `hand_off` and
  `run_python`, resolving Asset names from `ctx.results()` and never emitting raw prompts, raw
  JSON, raw Python code or secrets. Verify: `cd sidecar && uv run pytest`.
- [ ] 2.6 Record plain-language search entries and result counts in
  `sidecar/src/mini_me_sidecar/adapters/asta.py` (*Find Papers* query + paper count; *Theorize*
  query + theory and paper counts) and `sidecar/src/mini_me_sidecar/adapters/dataverse.py`
  (*Search CIP Dataverse* query, year filters and total dataset count). Verify: `cd sidecar &&
  uv run pytest`.

## 3. React UI (event store, composer pre-fill, logic panels)

- [ ] 3.1 Mirror `LogicKind`, `LogicEntry` and `logic.added` in `src/protocol/types.ts`, and
  add `logic: LogicEntry[]` on `MessageView` in `src/protocol/eventStore.ts` (initialized to
  `[]` on `message.created`, appended immutably on `logic.added`). Verify: `npm test` passes
  `src/protocol/eventStore.test.ts` against the updated `events.json` and `replay.json`
  fixtures, and `npx tsc --noEmit` passes.
- [ ] 3.2 Extend `ComposerHandle` in `src/components/chat/Composer.tsx` with `prefill(miniMe:
  MiniMe | undefined, text: string)` inserting the `@<Mini-Me>` `reference` node (when `miniMe`
  is defined) and non-empty editable draft text via `editor.chain().focus().selectAll()
  .insertContent(...).run()` so `UndoRedo` preserves any prior draft and the composer adopts
  the Mini-Me's pill, border and send button colour. Verify: `npx tsc --noEmit`.
- [ ] 3.3 Create `src/components/interactive/logic.tsx` (mirroring `featuring.tsx`, so
  `interactive/` never imports from `chat/`) providing `ComposerDraftContext`,
  `ReplyLogicContext`, `LogicPanel` (`"How <Mini-Me> got here"`, numbered action entries,
  Mini-Me `tint`/`ink` assumption blocks with `"Assumed"` and `"Change"` button, optional Step
  grouping for multi-Step replies), and `ComponentLogicToggle` / `ComponentLogicBand` styled
  strictly to `DESIGN.md`. Wire `table.tsx` and `chart.tsx` to render the collapsed `"Show
  logic"` / `"Hide logic"` toggle in `ComponentCard`'s header `actions` and the logic band when
  expanded (shown only when entries link to `componentId`). Verify: `npx tsc --noEmit`.
- [ ] 3.4 Wire `ComposerDraftContext` in `src/components/chat/ChatView.tsx` (stable
  `useCallback` calling `composer.current?.prefill(...)`) and in
  `src/components/documents/CommentsSheet.tsx` (wired to the thread `<Composer>` ref when
  `!detached && !thread.resolved`, omitting `"Change"` on detached or resolved threads). Wire
  `ReplyLogicContext` in `src/components/chat/MessageItem.tsx` and
  `src/components/chat/SidePanels.tsx` (`StepsPanel`). Add the reply-level `"Show logic"` /
  `"Hide logic"` toggle and panel inside `<MiniMeSurface>` in `MessageItem.tsx` (shown only
  when the reply — or selected Step — has at least one logic entry, collapsed by default,
  visually distinct from `[DEBUG] AI` outside the card). Verify: `npx tsc --noEmit` and `npm
  test`.

## 4. In-app verification

- [ ] 4.1 **Data Traits and assumptions:** run Profiler on a multi-sheet `.xlsx` without naming
  a sheet, Linker on two CSVs without naming a join type, and Plotter on a table with missing
  values without naming an aggregate. Verify: every `table` and `chart` card starts with
  `"Show logic"` collapsed; expanding shows `"How <Mini-Me> got here"` with only the entries
  and assumptions for that card; the reply also offers `"Show logic"` collapsed by default
  inside the reply card.
- [ ] 4.2 **`"Change"` action and undo:** type an unsent note in the composer, click `"Change"`
  on an assumption (e.g. default Excel sheet or default `left` join). Verify: the composer is
  focused and pre-filled with `@<Mini-Me>` as a pill (tinting the border and send button) plus
  the editable correction draft; pressing `Ctrl+Z` / `Cmd+Z` restores the prior draft; editing
  and sending runs a follow-up reply using the user's chosen option.
- [ ] 4.3 **Prompt, code, Asta and Dataverse Traits:** ask Assistant a plain question with no
  Tool calls (verify no `"Show logic"` toggle appears); ask Assistant to read a file and show a
  table (verify both the `table` card and reply show `"Show logic"` with plain-language entries
  and no raw JSON or prompts); ask Coder to run Python on a CSV (verify `"Show logic"` shows a
  plain-language run summary without raw Python code); run Researcher and CIP's Archivist
  (verify search entries and result counts appear under the reply's `"Show logic"`).
- [ ] 4.4 **Multi-Step Workflows, persistence and deletion:** run Exploratory Data Analysis or
  Diagnostic Analytics (with `experimental-traits` on), check `"Show logic"` on individual
  result cards, inside Workflow progress when selecting a Step, and in the `"Show steps"` side
  panel; restart the app and reopen the Conversation to verify every logic entry and assumption
  persists identically; delete the Conversation and verify deletion succeeds cleanly.

## Finishing the change

- Add a `CHANGELOG.md` line under "New" in plain language.
- Archive the change (`/openspec-archive-change`), syncing the delta specs into
  `openspec/specs/`.
- Open the pull request into `dev` from `feat/show-logic`, after the user has reviewed.
