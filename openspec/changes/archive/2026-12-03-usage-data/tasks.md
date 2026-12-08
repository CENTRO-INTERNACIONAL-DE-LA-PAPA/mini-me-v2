# Tasks

**None of these tasks start until the gating review in "Workflow follow-up" has happened.** This
list exists so the scope is concrete for that review, not as a queue ready to pick up. Every task
cites the requirement(s) it implements, from `specs/usage-data/spec.md` unless another file is
named. The schema itself has already been executed and validated against disposable SQLite and
PostgreSQL environments (see design.md "Validation") — these tasks build the application code
around a schema already confirmed to behave as specified, not a schema still to be checked.

Builds and tests in this list follow CLAUDE.md: `cargo build`/`cargo test`/`npm install`/`npm
test`/`npm run build`/`npm run tauri dev` are run by the user, not by whoever implements this,
unless told it is allowed on that machine; each task names what to ask the user to run.

## 1. Baseline

- [x] 1.1 Before starting, re-confirm the live baseline against `origin/dev`: `SIDECAR_PROTOCOL`/
  `PROTOCOL`, `SCHEMA_VERSION`, and whether `model_chat.py`/`prompt.py`/`debug.py`/`providers.py`
  have changed again since this proposal's last revision. If any has moved, update the version
  numbers and citations below before touching code, the same way this revision corrected an
  earlier 22→23 draft to 23→24. **Verified 2026-12-04**: branch merged to `origin/dev@ff420a4`
  (9 commits, fast-forward, no conflicts); protocol=23, schema=15 confirmed unchanged from design.

## 2. Local schema (requirements: "Every model invocation is captured, streaming or not…", "A
   conversation's title change is visible to sync…", "A queued operation is owned by the
   telemetry identity…", "Durable evidence that a conversation may have been shared…")

- [x] 2.1 Apply migration 15→16 to `src-tauri/src/projects/db.rs` from `design/local-schema.sql`
  exactly as executed in validation: `conversations.sync_rev`, `messages.sequence_number` (with
  its positivity `CHECK`, its `UNIQUE(conversation_id, sequence_number)` index, and the
  deterministic backfill `UPDATE` for every pre-existing message, ordered by `created_at` then
  `id` — writes no `sync_outbox` row, purely local numbering), `model_calls` (with the
  strengthened running-state `CHECK` covering every outcome column, not only `completed_at`, and
  the symmetric `cost_usd`/`cost_source` `CHECK`), `response_metrics`, `conversation_identities`
  (single-row-per-conversation, `conversation_id` as its sole primary key),
  `sync_outbox` (including `metrics_gen_at_enqueue`/`history_gen_at_enqueue`); verify with a
  migration unit test
  (build a DB at version 15 with some pre-existing messages, migrate, assert the new
  columns/tables, the backfilled sequence numbers, and every new constraint) in the existing
  `#[cfg(test)]` style. **Done, verified 2026-12-04**: `SCHEMA_VERSION` bumped to 16; `cargo test
  db::tests` — 8 tests pass (6 pre-existing migration tests unaffected, plus
  `a_version_15_database_backfills_message_sequence_numbers_in_order` and
  `a_version_15_database_rejects_a_model_call_naming_the_wrong_conversation`)
- [x] 2.2 Add the app-level `telemetry.sqlite` (OS app-config directory) with `pending_deletes`
  from `design/local-schema.sql`; verify it is created on first use and is never placed inside a
  Project folder. **Done, verified 2026-12-04**: new `src-tauri/src/accounts/telemetry_db.rs`;
  `cargo test telemetry_db::tests` — 2 tests pass
  (`opens_in_the_config_dir_not_a_project_folder`, `reopening_keeps_existing_rows`). Not yet
  wired into `AppState::init` — that happens when the drainer needs it (§9.5), hence the current
  harmless `dead_code` warnings on `FILE_NAME`/`open`.

## 3. Protocol (requirements: trait-execution spec's "Each model invocation reports its own start
   and finish, streaming or not", "An invocation's own identity is independent of its Trait
   call's identity"; usage-data's "A reply's own metrics are not derived from summing or picking
   the first call")

- [x] 3.1 Bump `SIDECAR_PROTOCOL`/`PROTOCOL` 23→24 in `src-tauri/src/sidecar/link.rs` and
  `sidecar/src/mini_me_sidecar/link.py`; add `RunContext.metrics: bool`,
  `SidecarFrame::ModelCallStarted`, `SidecarFrame::ModelCallFinished` (no `messages` field on
  either, ever); update `fixtures/sidecar-frames.json`; verify the fixture round-trip test
  (`cd src-tauri && cargo test the_fixture_frames_round_trip`) **Done, verified 2026-12-04**:
  both constants read 24; `metrics` is set for every run in `runs.rs` and reaches the sidecar's
  `CallContext` through `Run._call`; neither frame carries `messages`. `cargo test
  the_fixture_frames_round_trip` — 1 test passes; `cargo test sidecar::` — 17 tests pass
- [x] 3.2 In `sidecar/src/mini_me_sidecar/adapters/model_chat.py`, send `ModelCallStarted` before
  each call to `providers.stream()` inside `_answer`'s retry loop, and `ModelCallFinished` on
  every exit path (success, failure, cancellation via `ctx.cancelled`) — wrapping only this
  innermost call, never `_answer`/`converse` themselves, so a forced final tool-to-auto round
  (`LAST_ROUND`) is reported as one ordinary invocation, not double-counted by an outer wrapper;
  verify with `cd sidecar && uv run pytest` that a tool-calling loop with two rounds reports two
  distinct invocation ids sharing one `call_id`, and that a round forced by hitting
  `MAX_TOOL_ROUNDS` produces exactly one more invocation, not two **Done, verified 2026-12-04**:
  the pair wraps only `stream()` inside `_answer`'s retry loop, and every exit path (success,
  `TraitError`, provider exception, `streamed.cancelled`) finishes it. New
  `sidecar/tests/test_model_chat.py`; `uv run pytest tests/test_model_chat.py` — 2 tests pass
  (`test_each_round_of_a_tool_calling_loop_is_its_own_invocation`,
  `test_the_forced_last_round_is_one_more_invocation_not_two`)
- [x] 3.3 Instrument the non-streaming invocations too, used by decisions, approval questions, and
  summaries (`structured_answer`/`ask_arguments`/`ask_structured`, which all route through
  `structured_arguments`, `providers.py:134-171`). **`structured_arguments()` itself makes up to
  two separate provider calls, not one**: a forced tool-choice `chat.with_structured_output(...,
  method="function_calling", include_raw=True).ainvoke(turns)`, and — only if that raises an
  exception matching `NO_FORCED_TOOL` — a fallback `chat.bind_tools([schema],
  tool_choice="auto").ainvoke(turns)`. Instrument each `ainvoke()` individually, inside
  `structured_arguments()`, with its own `ModelCallStarted`/`ModelCallFinished` pair and its own
  invocation id, both sharing the caller's `call_id`; the forced attempt resolves to `failed` with
  a normalized error code whenever it raises (whether or not that triggers the fallback); `ttft_ms`
  left `NULL` for both (non-streaming). **This is unrelated to `model_chat.py`'s `LAST_ROUND`
  mechanism (§3.2) — do not reuse that code path or conflate the two fallbacks.** Verify: a
  decision/approval-question/summary call that never needs the fallback produces exactly one
  invocation record; one that does need it produces exactly two, sharing one `call_id`, the first
  `failed`, the second resolved on its own merits **Done, verified 2026-12-04**: both `ainvoke`s
  go through one `_invoked` helper in `providers.py`, each with its own invocation id under the
  caller's `call_id` and `ttft_ms` left NULL; `ask_arguments`/`ask_structured` pass `ctx`/`model`
  through. `uv run pytest tests/test_providers.py` — 6 tests pass, including
  `test_a_structured_call_the_model_takes_is_one_invocation` and
  `test_falling_back_to_an_offered_tool_is_a_second_invocation`. Not instrumented, and outside
  this task's wording: `summary.py`'s Project Overview/title/model-test calls (no run or message
  to attribute them to) and the streamed `workflow/summary.py` Workflow summary, which does have
  a `CallContext` but calls `providers.stream()` directly rather than through `model_chat`, so it
  still produces no `model_calls` row — a gap against the trait-execution spec's "a summary …
  SHALL be reported the same way", needing its own task
- [x] 3.4 Add `first_chunk_at` to `Streamed` in `providers.py`'s `stream()`, timestamped at the
  first chunk of `chat.astream(...)`; fix `on_llm_error` (`debug.py:179`) to classify and report a
  failure instead of recording nothing; verify with a unit test that a forced early failure still
  produces a finished report with a normalized `error_code`, never the raw exception text
  **Done, verified 2026-12-04**: `on_llm_error` now records the call it started with
  `status: "failed"` and `classify_error`'s code, passed into `debug.callbacks` rather than
  imported, to keep `debug` free of a cycle with `providers`. New `sidecar/tests/test_debug.py`;
  `uv run pytest tests/test_debug.py` — 1 test passes
  (`test_a_failed_model_call_is_recorded_with_a_normalized_error_code`). The whole suite,
  `cd sidecar && uv run pytest` — 64 passed, with only the two failures that predate this change
  on Windows (`test_tables.py`'s CRLF comparison and `test_tools.py`'s over-long env var)
- [x] 3.5 Report the Workflow summary's own invocation. `workflow/summary.py`'s `summarize` calls
  `providers.stream()` directly instead of going through `model_chat._answer`, so it produces no
  `model_calls` row even though it has a `CallContext` and belongs to a reply — leaving the
  trait-execution spec's "a decision, an approval's questions, and a summary … SHALL be reported
  the same way" unmet for summaries. Wrap that one `stream()` call with the same
  `ModelCallStarted`/`ModelCallFinished` pair `_answer` uses, under the caller's `call_id` and
  with its own invocation id, reporting a finish on every exit path including cancellation.
  Instrument only this call site: `summary.py`'s Project Overview and title calls, `_test_model`,
  and `documents.py`'s draft have no run or message to attribute an invocation to. Verify with a
  pytest that a Workflow summary produces exactly one invocation sharing the reply's `call_id`
  **Done, verified 2026-12-04**: the started/finished pair that `_answer` had inline is now
  `providers.reported_stream`, used by both `_answer` and `summarize` rather than written a third
  time; only `stream()` is wrapped, and the cancelled and provider-error paths each finish the
  invocation. The four call sites with no run to attribute an invocation to are untouched. New
  `sidecar/tests/test_workflow_summary.py`; `uv run pytest tests/test_workflow_summary.py
  tests/test_model_chat.py tests/test_providers.py tests/test_debug.py` — 10 tests pass. The whole
  suite, `cd sidecar && uv run pytest` — 65 passed, with only the two Windows failures that
  predate this change (`test_tables.py`'s CRLF comparison and `test_tools.py`'s over-long env var)

## 4. Rust-core ingestion of the new frames, and the terminal-before-all-calls-finish sweep
   (requirements: same as §3, plus "A reply can become terminal before every one of its model
   calls finishes", "A reply's own metrics are not derived from summing or picking the first
   call")

- [x] 4.1 Handle `ModelCallStarted`/`ModelCallFinished` in `src-tauri/src/sidecar/runs.rs`
  alongside the existing `RunDebug` handling, resolving `trait_id` via the same
  `RunSpec::trait_of` path `step_started` already uses; a finish for an already-resolved
  invocation is a no-op (`UPDATE ... WHERE id = ? AND status = 'running'`); verify with a unit
  test that `trait_id` matches what `step_started` resolves for the same `call_id`, and that a
  late finish after resolution changes nothing **Done, verified 2026-12-05**: both frames
  handled in `runs.rs::handle`; `model_call_started` reads the call's `step_id` out of
  `Run::calls` and resolves the Trait through `RunSpec::trait_of`, the one path `step_started`
  uses. The write side is the new `src-tauri/src/conversations/usage.rs`: `call_started` inserts
  through `SELECT ... FROM messages WHERE id = ?3 AND status IN ('streaming', 'paused')`, so a
  frame that arrives after the reply was stopped stores nothing instead of leaving a row no sweep
  will ever resolve; `call_finished` updates `WHERE id = ?1 AND status = 'running'`.
  `cargo test a_model_invocation_takes` -- 1 test passes
  (`a_model_invocation_takes_its_steps_trait_and_ignores_a_late_finish`)
- [x] 4.2 At every one of the five terminal-reply call sites in §5, sweep any still-`'running'`
  `model_calls` row for that message to `'cancelled'` before computing `response_metrics`; verify
  with a unit test that a reply completing/failing/cancelling while a branch's call is still
  `'running'` leaves no row `'running'` afterward **Done, verified 2026-12-05**: `usage::end_of_reply`
  sweeps then records, and is called at all five sites -- `complete_reply`, `fail_locked`,
  `cancel_reply`, `stop_reply` and `answer_approval`'s non-resume branch. The two that already use
  `persist_all` call it inside their `also` closure; the other three call it right after their
  `persist`, since moving them onto `persist_all` is §5.2's. `cargo test usage::tests` -- 3 tests
  pass, including `a_reply_that_ends_leaves_no_model_call_running` (one case per terminal path)
- [x] 4.3 Add `recover_interrupted_model_calls`, run **before** the existing
  `recover_interrupted` at startup, resolving any `status = 'running'` row to `failed`/
  `interrupted`; verify with a unit test that a row left `running` across a simulated restart
  ends up failed with no fabricated numeric values, and that `recover_interrupted`'s own
  `response_metrics` computation (run afterward) sees a fully-resolved set **Done, verified 2026-12-05**: added as
  `usage::recover_interrupted_calls`, called from `projects::open` on the line above
  `conversations::recover_interrupted`. It sets only `status`, `error_code = 'interrupted'` and
  `completed_at`; every token, duration, ttft and cost column stays NULL, which the test asserts
  by counting the row with all six `IS NULL`. `cargo test usage::tests` -- passes
  (`a_call_left_running_by_a_previous_session_is_failed_without_invented_numbers`, which also
  asserts the `response_metrics` row written afterward carries the `interrupted` code and that no
  row is left `running`)
- [x] 4.4 Compute `response_metrics.ttft_ms` from the first non-empty `run.delta`/
  `message.delta` received for a run, never from any single `model_calls.ttft_ms`; compute
  `latency_ms`/`active_duration_ms` from the reply's own wall-clock span and paused time, never
  by summing `model_calls.duration_ms`; verify with a unit test using two model calls — one with
  no visible output before one that writes text — that `ttft_ms` reflects the second **Done, verified 2026-12-05**:
  `usage::record_response_metrics` reads the reply's own `message.delta`/`message.paused`/
  `message.resumed` events and touches `model_calls` for nothing. `latency_ms` is the span from
  `messages.created_at`, `active_duration_ms` that span less every approval wait, `ttft_ms` the
  first non-empty delta. The events are stored as `{type, payload}` (`EventKind` is
  `tag = "type", content = "payload"`), so the paths are `$.payload.text`/`$.payload.message_id`
  -- with `$.text`/`$.message_id` the query matches nothing and the test goes red
  (`ttft_ms: None, active_duration_ms == latency_ms`), confirmed by reverting it.
  `cargo test usage::tests` -- passes
  (`a_replys_metrics_come_from_its_own_events_not_from_its_model_calls`: a first invocation
  reporting `ttft_ms` 1 and writing nothing, an approval wait, then a second that writes text)

## 5. Transactional outbox, consent-at-enqueue, and identity-stamped operations (requirements:
   "Outbox writes are atomic…", "A conversation's title change is visible to sync…", "Eligibility
   to send is fixed when data is queued, not re-decided at send time — symmetrically for both
   tiers", "A queued operation is owned by the telemetry identity…", "Durable evidence that a
   conversation may have been shared…", "A conversation's owning telemetry identity is fixed for
   its local life", "A pending remote deletion survives…")

- [x] 5.1 Add `share_metrics_generation`/`share_history_generation: u64` (both starting at `0`) to
  `Settings`, each incremented by exactly 1 by its own IPC handler on an on-to-off transition of
  that specific tier only (never on turning on, never redundantly); add the shared
  `Arc<Mutex<Consent>>` — `{ share_metrics, share_history, metrics_generation, history_generation
  }` — to `AppState`, updated in lockstep with `Settings` by the same IPC handlers, cloned into
  `Project::new` via `projects::open`; verify a toggle-off increments exactly its own tier's
  generation (never the other's), a redundant off-call does not double-increment, and the change
  is visible in an already-open Project without reopening it **Done, verified 2026-12-05**: both
  counters live in `Settings`, advanced only by `set_share_metrics`/`set_share_history` through
  one `turn` helper, and only on an on-to-off transition. `AppState` holds the shared
  `Arc<Mutex<Consent>>`, replaced by `change_consent` in the same call that saves `Settings`, and
  cloned into `Project::new` through `projects::open`. `Consent` carries a **fifth** field the
  task does not list, `telemetry_installation_id` — §5.2's ownership check and every outbox stamp
  need the current identity, and the cell is the only thing already reaching `ProjectState`.
  `cargo test settings::tests` (Linux) — `turning_a_tier_off_advances_only_its_own_generation`
  passes, covering its own tier, the other left alone, a redundant off, turning on, and both
  surviving a save and reload; the already-open-Project half is what
  `outbox::tests::every_path_that_ends_a_reply_queues_its_metrics_and_its_calls` relies on, since
  it turns sharing on through the cell a Project already holds
- [x] 5.2 Move `complete_reply`, `fail_locked` (covering `fail_reply` and `recover_interrupted`),
  and a terminal-aware `cancel_reply` from `persist` onto `persist_all`, each `also` closure:
  sweep running model calls (§4.2), insert `response_metrics`, check `conversation_identities` for
  this conversation (if a row exists under a *different* identity than the current one, skip
  queuing anything for this conversation entirely — § "Identity continuity"), and otherwise, for
  each entity queued, stamp `metrics_gen_at_enqueue`/`history_gen_at_enqueue` from the shared
  `Consent` cell's *current* generation numbers for whichever tier(s) are currently on (NULL for a
  tier that is off) plus a `conversation_identities` row (insert-or-ignore) under the current
  identity; extend `stop_reply`'s and `answer_approval`'s existing `persist_all` closures the same
  way; verify with a unit test per path that the terminal event, its metrics, and its
  outbox/identity rows are all written together (simulate a failure inside the closure and assert
  none of them commit), and that a conversation already owned by a different identity queues
  nothing **Done, verified 2026-12-05**: all three moved onto `persist_all`, and `cancel_reply`
  now leaves a reply that has already ended alone instead of failing, which is what its own
  comment always claimed. The three steps are one call, `usage::end_of_reply(tx, &consent,
  message_id, error_code)`, inside each `also` closure at all five sites; it sweeps, writes
  `response_metrics`, then queues through the new `conversations/outbox.rs`, which checks
  `conversation_identities` first and stamps each row from the shared cell's current
  generations. `cargo test outbox::` (Linux) — 7 tests pass, including
  `every_path_that_ends_a_reply_queues_its_metrics_and_its_calls` (one case per terminal path,
  sharing turned on only after the Conversation exists so the queue can only hold what the
  ending put there), `a_reply_that_cannot_record_its_metrics_queues_nothing_and_does_not_end`
  (a `response_metrics` row already present makes the closure fail partway: the reply stays
  Streaming, the invocation stays `running`, the queue and `conversation_identities` stay empty)
  and `a_conversation_owned_by_another_identity_queues_nothing_under_either`. Each was shown to
  go red against a broken implementation: putting `end_of_reply` back after `persist` fails the
  atomicity test, and dropping the owner check fails the ownership one
- [x] 5.3 Extend `send_message`/`system_reply` to queue a content-tier outbox entry (stamped per
  5.2's rule) when "Share conversation history" is on; change `conversations::create`/`insert` and
  `rename`/`set_title_if_default` to bump `sync_rev` and queue a conversation-upsert entry in the
  same transaction; verify a title-only rename is queued and its `sync_rev` is strictly greater
  than before **Done, verified 2026-12-05**: `insert` writes `sync_rev = 1` and queues the
  conversation; `rename` and `set_title_if_default` bump `sync_rev` and queue inside one
  transaction with the `UPDATE`; `send_message`/`system_reply` moved onto `persist_all` and queue
  the message with its conversation. One departure from this task's wording, following design.md
  §6 "Metadata-only parent rows" rather than the summary here: a message is queued when
  **either** tier is on, not only history, because `response_metrics`/`model_calls` hold foreign
  keys through `messages` and a metrics-only installation still needs the parent row. The row
  carries `content` only when history's stamp is set, which is what keeps it content-free.
  `cargo test outbox::` (Linux) —
  `a_title_change_alone_is_queued_and_moves_the_conversation_forward` passes; dropping the
  `sync_rev + 1` from `rename` turns it red
- [x] 5.4 Extend `delete_rows` to remove pending upserts for the deleted conversation, read the
  single `conversation_identities` row for it (if any), and queue one delete op under its recorded
  identity — carrying neither generation stamp, exempt from every consent check at enqueue and
  drain time; copy every still-pending delete op, preserving its recorded owning identity and
  operation id, into `telemetry.sqlite`'s `pending_deletes` before a whole-Project deletion removes
  its files — reading `conversation_identities` for every conversation in the Project, not only
  ones with an already-pending delete row; verify: a conversation deleted without ever syncing
  produces no queued delete; a pending delete survives a simulated Project deletion even when
  nothing was left in `sync_outbox` for it; a delete op still sends when both consent tiers are,
  and have always been, off **Done, verified 2026-12-05**: `delete_rows` now calls
  `outbox::queue_delete` first — dropping every pending upsert for the conversation, reading its
  one `conversation_identities` row, and queuing a `'delete'` under that identity with neither
  stamp — and then also clears `response_metrics`, `model_calls` and `conversation_identities`,
  which it did not before. `ipc::delete_project` calls `keep_owed_deletes` before the folder
  goes: `outbox::owed_deletes` returns the deletions already queued, keeping their own operation
  id and identity, plus one fresh instruction for every conversation still recorded as shared,
  and `telemetry_db::keep` stores them outside the Project. This also fixes the suite's one
  pre-existing failure, `deleting_a_conversation_clears_every_table_that_points_at_it`: it filled
  every non-key column with `0`, which `model_calls.status` refuses, and followed composite
  foreign keys by whichever column `pragma_foreign_key_list` returned first. It now follows only
  the key pointing at the parent's own `id` and fills each column with a value its constraints
  accept. `cargo test conversations::` (Linux) — 15 tests pass, including that one and
  `only_a_conversation_that_was_shared_leaves_a_deletion_behind` (nothing queued for a
  conversation never shared; one delete, still `Send`, for one shared under both tiers since
  turned off) and `a_deletion_outlives_the_project_that_owed_it`. Narrowing `owed_deletes` to
  what is still queued turns the last one red
- [x] 5.5 Implement the drainer's generation-comparison eligibility check, reading
  `share_metrics_generation`/`share_history_generation` fresh from `Settings` at the moment each
  batch is built (not from any per-row sweep, and not cached from an earlier read): for a
  `response_metric`/`model_call` row, send only if `metrics_gen_at_enqueue` equals the metrics
  tier's current generation, else discard unsent; for a `conversation`/`message` upsert, include
  `title`/`content` only if `history_gen_at_enqueue` equals history's current generation, and send
  the row at all if *either* stamp still equals its tier's current generation (discard unsent if
  neither does); a `'delete'` op always sends, unconditionally; verify: a row stamped at an older
  metrics generation than current is discarded even though metrics is on again now; a
  `conversation`/`message` row stamped with only a (now-stale) metrics generation and a NULL
  history stamp is discarded entirely, not sent metadata-only; the same checks for history produce
  symmetric results **Done, verified 2026-12-05**: `outbox::eligibility` compares each
  stamp with the generation `Generations::of` reads from `Settings`, and `outbox::next_batch`
  applies it to the whole queue at the moment the batch is built. No tier's on/off state is
  consulted anywhere: an on-to-off transition is what advances a generation, so a stamp that
  still matches already means the tier has been on continuously. `cargo test outbox::` (Linux) —
  `a_stamp_from_before_its_tier_was_turned_off_never_authorizes_anything_again` passes, covering
  a stale metrics stamp discarded while metrics is on again, a `message` with only a stale
  metrics stamp discarded rather than sent metadata-only, a stale history stamp withholding only
  the content, and history alone carrying the title. Judging by whether a stamp exists rather
  than by its value turns it red. **Not done here, and not this task's**: nothing calls
  `next_batch`/`remove`/`pending` outside their tests yet, so the lib build reports 13
  `dead_code` warnings across `outbox.rs` — the drainer in §9.5 is what consumes them, the same
  way §2.2 left `telemetry_db::open` unwired
- [x] 5.6 Verify the generation mechanism's durability directly: write a `sync_outbox` row stamped
  at generation N for a Project, close it (no live connection), bump the relevant `Settings`
  generation to N+1 through a toggle off/on cycle while that Project stays closed, reopen the
  Project and drain it; confirm the row is discarded (or sent metadata-only, as applicable) exactly
  as if the Project had remained open throughout — this is the fix for the sweep-based approach's
  gap on closed Projects, and needs no sweep of that Project's database at all **Done, verified 2026-12-05**: `cargo test outbox::` (Linux) —
  `a_tier_turned_off_while_a_project_was_closed_still_invalidates_its_queue` queues a
  conversation and a message under generation 0, drops the `Project` so nothing holds its
  database, cycles both tiers off and on through a `Settings` saved to disk, reloads `Settings`
  from disk, reopens the database on its own and builds a batch: every queued operation is
  discarded, none is sent, and no sweep of that database happened or could have. It goes red if
  eligibility is judged by a stamp existing rather than by its generation
- [x] 5.7 Tell the server what the user consented to. Nothing calls `POST /v1/consent`, and
  `installations.share_metrics`/`share_history` default to false (`design/remote-schema.sql:62`),
  so a freshly enrolled identity has every metric dropped as `consent_metrics_off` and every
  title nulled however the local toggles are set — the two tiers are enforced correctly on both
  sides and still never agree. Send the current state at enrollment and on every toggle, through
  the contract's `expected_rev` compare-and-swap, persisting the revision the server returns in
  `Settings`; on a stale-revision refusal, take the state the response carries and retry once.
  Verify the server's stored consent matches the local toggles after enrollment, after each
  toggle, and after a refused stale update **Done, verified 2026-12-05**: `telemetry_sync` now
  reaches the service through a `Service` trait (`Http` over HTTPS, a fake in tests), which
  `enroll` uses too rather than writing the request a second time. `report_consent` sends the
  compare-and-swap and, on a refusal, uses the state it carries: already what was asked for
  means nothing to do, otherwise one more update on the revision the refusal named.
  `AppState::share` saves the toggle, enrolls when a tier was turned on and nothing has enrolled,
  and then reports consent on **every** toggle — including turning one off, which the previous
  early return skipped. `Settings.telemetry_consent_rev` holds the revision, reset to 0 by
  `Settings::enrolled` since a new identity counts from zero. `cargo test telemetry_sync`
  (Linux) — 4 tests pass, including
  `the_service_is_told_what_was_consented_to_however_stale_the_revision` (after enrollment, after
  each toggle, after a refusal whose state differs, and after one whose state already stands —
  asserting the request counts, so the retry is one call and the no-op none). Returning the error
  instead of retrying turns it red. **Not covered by a test**: `AppState::share` itself needs a
  `tauri::State`; what it decides is `report_consent`, tested directly
- [x] 5.8 Assign `messages.sequence_number` when a message is created. §2.1 backfilled the
  pre-existing rows and left new ones NULL; the column is `NOT NULL CHECK (sequence_number > 0)`
  remotely, so no message queued today can be ingested at all. Assign it in the same transaction
  as the insert, per conversation, so the `UNIQUE(conversation_id, sequence_number)` index holds
  under concurrent sends. Verify two messages created in one conversation get consecutive numbers
  and that a duplicate is impossible **Done, verified 2026-12-05**: the position is read and
  written by the one `INSERT ... SELECT COALESCE(MAX(sequence_number), 0) + 1 FROM messages WHERE
  conversation_id = ?2` in `store.rs`'s `MessageCreated` projection, inside the same transaction
  as the event. SQLite admits one writer at a time, so two concurrent sends cannot settle on the
  same number, and `messages_conversation_sequence` refuses a repeat if one somehow did.
  `cargo test conversations::` (Linux) — 16 tests pass, including
  `each_message_takes_the_next_position_in_its_own_conversation` (consecutive within one
  Conversation, counting from one in each, and a duplicate refused by the index). Putting the
  plain `VALUES` insert back turns it red (`InvalidColumnType(0, "sequence_number", Null)`)
- [x] 5.9 Keep a reply's `reply_to` parent resolvable remotely. A reply queued after consent was
  turned on mid-conversation can name a parent the server never received, which ingest refuses as
  `invalid_batch`. Decide the rule and implement it — queue the parent alongside the reply, or
  send `reply_to` only when the parent is known to have been queued — and say which in the task
  note. Verify a reply whose parent was never queued does not fail its batch **Done, verified
  2026-12-05**: **the rule chosen is "queue the parent too"**. The alternative needs durable
  evidence that a given message was once sent, and there is none: an acknowledged `sync_outbox`
  row is removed by design, and `conversation_identities` records the conversation, not its
  messages. Any stand-in for that evidence (comparing a message's `created_at` against
  `first_queued_at`, say) is a heuristic that still orphans a reply whose parent was created
  while both tiers were off. `outbox::with_parents` instead walks each queued message's
  `reply_to` chain and places every ancestor before it, so the parent is in the same batch or an
  earlier one; the service's own `parentsFirst` orders them within the request. The cost is one
  idempotent upsert per reply, and — worth a careful look — a parent written before sharing began
  is sent under the consent in force **now**, content included if history is on then. That is a
  fresh enqueue under current consent, not a stale stamp regaining authorization, but it is
  visible behaviour the privacy review should see. `cargo test conversations::outbox` (Linux) —
  10 tests pass, including `a_reply_queues_the_message_it_answers_even_when_sharing_began_after_it`
  (nothing queued while the question is asked; completing the reply queues the question and then
  the reply, in that order). `pending` also now drains in `queued_at, rowid` rather than
  `queued_at, id` order, so a batch boundary cannot put a reply ahead of its parent
- [x] 5.10 Bump `sync_rev` when a terminal reply queues its conversation. The upsert carries the
  conversation's unchanged `sync_rev`, so the server's ordering guard answers
  `skipped: stale_sync_rev` every time and `last_activity_at` never advances remotely. Verify a
  reply's conversation upsert is applied, not skipped, and that `last_activity_at` moves
  **Done, verified 2026-12-05**: fixed one level up from this task's wording, because the same
  bug is in every other path that queues a conversation — `send_message` after the first one,
  and `system_reply`, would each have been skipped too. `outbox::advance` is now the **only**
  writer of `sync_rev`, called whenever a conversation upsert is actually queued; `insert`,
  `rename` and `set_title_if_default` no longer bump it themselves, so there is one rule in one
  place: a queued upsert always carries a number no earlier one carried. A conversation nothing
  is queued for keeps its `sync_rev`, which orders nothing. `last_activity_at` is read from the
  conversation row at send time, so it moves with the reply that `persist_all` already records.
  `cargo test conversations::outbox` (Linux) —
  `every_queued_upsert_of_one_conversation_is_newer_than_the_last` passes (creation, the
  question, then the reply ending), as does §5.3's existing title test, which now depends on the
  same single writer. Dropping the `advance` call turns both red

## 6. Consent, identity, and Settings UI (requirements: "Two independent, separately-revocable
   consent tiers", "Automatic, transparent enrollment…", "Re-registering an active identity…",
   "A definitively lost credential self-heals…", "A revoked credential does not trigger automatic
   re-enrollment", "Administrative revocation cannot be bypassed by the official client's own
   consent toggle")

- [x] 6.1 Add `share_usage_metrics`/`share_conversation_history` toggles,
  `telemetry_installation_id`, `share_metrics_generation`/`share_history_generation` (§5.1), and a
  persisted `telemetry_admin_revoked: bool` flag to `Settings`; add IPC commands mirroring
  `get_developer_mode`/`set_developer_mode`; verify a settings file without these fields still
  loads **Done, verified 2026-12-05**: all six fields added, with
  `share_usage_metrics` defaulting on and `share_conversation_history` off, as the spec's "Two
  independent, separately-revocable consent tiers" requires — a privacy-visible default that the
  pending legal review should confirm before release. IPC: `get_usage_sharing`,
  `set_share_usage_metrics`, `set_share_conversation_history`, registered in `lib.rs` beside
  `get_developer_mode`/`set_developer_mode`. `cargo test settings::tests` (Linux) —
  `settings_without_ai_load_with_defaults` now also asserts a file holding only the two ids loads
  with metrics on, history off, both generations 0, no identity and no administrative
  revocation
- [x] 6.2 Add a `telemetry_token` entry to `KEY_ACCOUNTS` (`accounts/secrets.rs`); verify save/
  read/remove round-trips **Done, verified 2026-12-05**: `TELEMETRY_TOKEN` added to
  `KEY_ACCOUNTS` (now 9), alongside a new `KeychainSecrets::find`, which tells "there is no
  entry" apart from "the keychain could not be asked" — a distinction §6.3 depends on and
  `KeychainSecrets::get` cannot make. **The live round trip was not run**: it needs a real OS
  keychain, which the Linux test box has no secret service for, and `cargo test` on this Windows
  machine does not start under its antivirus. Please run the save/read/remove round trip in the
  app on Windows before this is called verified
- [x] 6.3 Implement the Rust-side client in a new `telemetry_sync.rs`: generate and persist the
  token before calling `/v1/enroll`; distinguish four cases when a call fails: a temporary
  keychain error, a network error, a definitively lost local credential (nothing in the keychain —
  the only case that triggers automatic re-enrollment under a fresh identity), and a `409`/`revoked`
  response to a call made with a credential that **is** still present locally — for the last case,
  branch on the response's `reason`: `"self"` is the expected outcome of the client's own earlier
  `POST /v1/revoke` and needs no special handling (the client already knows); `"admin"` sets the
  persisted `telemetry_admin_revoked` flag and does **not** mint a new identity, now or on any
  later toggle; verify all cases are handled distinctly, that `reason: "admin"` never causes a new
  identity to be minted automatically either immediately or via a subsequent toggle while the flag
  is set, and that a fresh identity (when one is minted) never touches the old one's already-synced
  or still-queued data (rows stamped with the old identity are dropped, per §5.2's ownership check,
  not re-sent under the new one) **Done, verified 2026-12-05**: new
  `src-tauri/src/accounts/telemetry_sync.rs`. `enroll` reuses the credential already in the
  keychain, or generates and stores one before the request, so a lost answer is a harmless
  retry. `SyncError` names the four cases apart — `Keychain` (ask again later), `Unreachable`,
  `CredentialLost` (nothing in the keychain) and `Revoked(RevokedBy)` — and `next_step` turns
  only the first two into waiting, only `CredentialLost`/`AlreadyEnrolled` into a fresh identity,
  and everything else into stopping. `admin_revoked` short-circuits every case to `Stop`, and
  `ensure_identity` refuses before touching the keychain at all while it stands. `cargo test
  telemetry_sync::` (Linux) — 3 tests pass, including
  `only_a_credential_that_can_never_be_proven_again_earns_a_fresh_identity` (a revocation whose
  credential is still held never mints one; the remembered administrative revocation stops even
  the lost-credential path, which is the toggle-off-and-on bypass) and
  `the_service_reports_who_revoked_an_identity`. The old identity's rows are left alone by §5.2's
  ownership check, covered by
  `outbox::tests::a_conversation_owned_by_another_identity_queues_nothing_under_either`. **Two
  things needing the user**: the service address is read from the `MINI_ME_TELEMETRY_URL`
  environment variable with **no default**, since the Neon Function is not deployed — until one
  is set, enrollment reports `NotConfigured` and nothing is ever sent; and `sha2` and
  `getrandom` are now direct dependencies (both were already in `Cargo.lock` as transitive ones,
  so no new crate enters the build)
- [x] 6.4 Make the consent-toggle-on IPC handler check `telemetry_admin_revoked` before attempting
  enrollment: if set, refuse to enroll and return a distinct state the UI can show as
  "sharing unavailable" rather than silently doing nothing or erroring generically; verify toggling
  on while the flag is set produces this distinct state, not a silent no-op and not a fresh
  enrollment **Done, verified 2026-12-05**: `AppState::share` saves the toggle and
  its generation first, then enrolls only when the tier was turned on, nothing has enrolled yet,
  and `telemetry_admin_revoked` is clear; it returns a `UsageSharing` carrying
  `unavailable: true` in that last case, which the Settings row shows as its own line. An
  enrollment refused with `reason: "admin"` sets the flag then and there, so it survives
  restarts. Enrollment runs on a plain thread, as `reqwest`'s blocking client must outside the
  async runtime. **Not covered by a test**: the handler itself needs a `tauri::State`, and the
  decision it makes is `telemetry_sync::next_step`, which is tested directly in §6.3
- [x] 6.5 Add the two Settings rows and a minimal sync-status line to `AboutPage.tsx` (including
  the "sharing unavailable" state from 6.4), mirroring the existing Developer Mode row; verify in
  the app (ask the user to run `npm run tauri dev` if not already running) **Done, verified 2026-12-05 as far as this machine allows**: two
  `SwitchRow`s and a status line in `AboutPage.tsx`, built like the Developer mode row above
  them, reading `UsageSharing` through the new `useUsageSharing` shared value and showing
  whichever of four states holds — unavailable, registered, waiting to register, or sharing
  nothing. `npx tsc --noEmit` — clean; `npm test` — 9 files, 23 tests pass, unchanged.
  **In-app verification is left to the user**: `npm run tauri dev` needs a GUI session and was
  not run here

## 7. Remote service scaffolding and schema (`services/telemetry/`)

- [x] 7.1 Scaffold the Neon Function project (Hono, `pg`, Zod, its own `package.json`/tests)
  against the `mini-me-telemetry` Neon project (`blue-band-19101509`, `us-east-2`).
  **Done, verified 2026-12-04**: `services/telemetry/` as its own npm package (`neon.ts` declaring
  the `telemetry` function, `src/index.ts` Hono entry with a module-scope `pg` pool, `src/env.ts`
  Zod-validated `DATABASE_URL`); Node 24 runs the TypeScript sources directly, no build step.
  `cd services/telemetry && npm install && npx tsc --noEmit` — clean. Root suite kept separate:
  `vite.config.ts` now scopes vitest to `src/**/*.test.ts`; root `npx tsc --noEmit` and `npm test`
  — 9 files, 23 tests pass, unchanged. New `telemetry` job in `.github/workflows/ci.yml`.
- [x] 7.2 Apply `design/remote-schema.sql` as `migrations/0001_init.sql` via the hand-written
  migration runner — the exact statements have already been executed successfully against the
  disposable `schema-validation-test` branch (`br-lucky-resonance-bef9nwrf`); apply against a
  fresh test branch for this task's own verification, never the project's default branch, until
  review clears. **Done, verified 2026-12-04**: `src/migrate.ts` (session advisory lock, one
  transaction per migration, `schema_migrations` probed with `to_regclass` since `0001_init`
  creates it) plus the `npm run migrate` CLI. `cd services/telemetry && npm test` — 1 test passes
  (`applies 0001_init to a fresh database and never reapplies it`), against a real Postgres 17
  started by `@testcontainers/postgresql`; `npm run migrate` also run twice by hand against a
  throwaway Docker Postgres (`Applied 0001_init.` then `No pending migrations.`, 8 tables
  present). **Not applied to any Neon branch** — that needs the user's explicit go-ahead.

## 8. Enrollment, rotation, consent (requirements: same as §6, plus "The server enforces the
   consent split…")

- [x] 8.1 Implement `POST /v1/enroll` per `design/api-contract.md`: idempotent same-credential
  retry, refuse a different credential for an active identity, and include `reason` (`"self"` or
  `"admin"`, from `installations.revoked_reason`) in every `409`/`revoked` response; verify both
  conflict cases, plus that a revoked identity cannot be re-enrolled under its old id and that the
  reported `reason` matches how it was actually revoked **Done, verified 2026-12-04**:
  `services/telemetry/src/routes/identity.ts`; `cd services/telemetry && npm test` — 9 tests pass
  against a Dockerised Postgres 17, including
  `re-enrolling repeats the first credential or is refused, and never replaces it` and
  `a revoked identity cannot be re-enrolled under its old id, and the refusal says how it was
  revoked`; `npx tsc --noEmit` clean
- [x] 8.2 Implement `POST /v1/rotate` with the previous-token grace window (the paired
  `previous_token_hash`/`previous_token_expires_at` update was already validated directly against
  Postgres); verify a client that doesn't know whether its last rotate landed can authenticate
  with either token during the window and converges on the new one **Done, verified 2026-12-04**:
  `cd services/telemetry && npm test` —
  `either token authenticates during the rotation grace window, and only the new one after it`
  passes, as do the two credential-collision guards it needed
  (`a hash held as one installation's superseded token resolves to the installation holding it
  now`, `rotating into a credential another installation holds is refused, not a server error`)
- [x] 8.3 Implement `POST /v1/consent` with `expected_rev` compare-and-swap (already validated
  directly: an update only applies when `expected_rev` matches, incrementing exactly once);
  verify a stale update is refused and returns the current state **Done, verified 2026-12-04**:
  `cd services/telemetry && npm test` —
  `a stale consent revision is refused and answered with the state that stands` passes
- [x] 8.4 Implement `POST /v1/revoke`, setting `revoked_at`/`revoked_reason = 'self'` (idempotent;
  does not overwrite an existing `'admin'` reason); document the administrative revocation path
  (the same `revoked_at` column, set directly by an access-controlled database action with
  `revoked_reason = 'admin'` — not a new endpoint) in the service's own operational notes; verify
  every authenticated endpoint's `401`/`409` "revoked" response reports whichever `reason` is
  actually stored **Done, verified 2026-12-04**: endpoint in
  `services/telemetry/src/routes/identity.ts`, administrative path in
  `services/telemetry/README.md`; `cd services/telemetry && npm test` —
  `self-revocation is idempotent and never replaces an administrative revocation` and
  `an authenticated call from a revoked installation reports the reason that is stored` pass

## 9. Ingestion, concurrency, deletion/retention (requirements: "Idempotent, commit-acknowledged
   ingestion, tracked by operation id", "Concurrent operations on the same conversation are
   serialized", "Out-of-order conversation updates are rejected", "Deleted conversations are
   retained, then purged, with races prevented", "The server enforces both consent tiers
   independently…", "Rate limits and quotas…", "No credential or sensitive content in logs")

- [x] 9.1 Implement `POST /v1/ingest` per `design/api-contract.md`: bearer-only identity
  resolution, `.strict()` Zod schemas keyed by `operation_id`; collect every distinct
  `conversation_id` the batch touches, sort them into one deterministic order, and take an
  advisory-xact-lock for each in that order before any read/write (the lock call itself was
  already validated directly against Postgres) — this ordering is what actually prevents a
  deadlock between two concurrent batches sharing conversations in different orders, not merely
  "ordering within one batch"; apply writes in dependency order, `conversations` before `messages`
  before `response_metrics`/`model_calls`; server-side consent enforcement, symmetric across both
  tiers (drop `title`/`content` when `share_history` is off, drop entire
  `response_metrics`/`model_calls` entries when `share_metrics` is off — report both as `skipped`,
  not errors); one transaction per batch, idempotent upserts, `sync_rev`-guarded conversation
  updates, acknowledgement by `operation_id` only after commit; verify idempotency (resend yields
  one row), the `sync_rev` ordering guard, that a disallowed field/entry is dropped-and-skipped
  without failing the rest of the batch, that two concurrent requests touching the same
  conversation (one upsert, one delete) cannot interleave past each other, and that two concurrent
  batches sharing two conversations in opposite orders do not deadlock **Done, verified 2026-12-05**:
  new `services/telemetry/src/ingest.ts` (the `.strict()` schemas, the sorted
  `pg_advisory_xact_lock` per conversation taken before any read, dependency-ordered upserts,
  symmetric consent enforcement, one transaction, acknowledgement built only after `COMMIT`) and
  `src/routes/ingest.ts`; `src/installations.ts` now also reads `channel`, which the request
  never carries and every analytical row needs. `cd services/telemetry && npm test` — 17 tests
  pass (3 files); `npx tsc --noEmit` clean. Each new test was shown to fail against a broken
  implementation before being kept: dropping the sort in `lockOrder` turns the deadlock test red
  (`expected [ 500, 200 ] to deeply equal [ 200, 200 ]` — a real Postgres deadlock), and removing
  the lock call turns both the serialization test (`expected true to be false`) and the deadlock
  test red. Note for the drainer (§9.5): a byte-identical resend acknowledges every operation,
  but the `conversations` entry comes back `skipped: stale_sync_rev`, since its `sync_rev` is no
  longer *greater* than what is stored — dequeued exactly like an applied one
- [x] 9.2 Implement delete handling as a **soft** delete inside the ingest transaction: insert the
  tombstone (idempotent) and, only if not already deleted, set `deleted_at`/`purge_after` —
  **never** issue `DELETE FROM conversations` here (that statement belongs only to §9.3); verify
  that immediately afterward the conversation and its dependents are still physically present
  (`count = 1` each, as already shown live in design.md's Validation) while an ordinary
  `deleted_at IS NULL`-filtered query finds none of them, and that duplicate delete requests never
  extend `purge_after` **Done, verified 2026-12-05**: `softDelete` in
  `services/telemetry/src/ingest.ts` inserts the tombstone `ON CONFLICT DO NOTHING` and sets
  `deleted_at`/`purge_after` only `WHERE deleted_at IS NULL`; no `DELETE FROM conversations`
  anywhere in the ingest path. Covered by `tests/ingest.test.ts`'s "a deleted conversation keeps
  its data physically…": all four counts stay at 1 while the ordinary `deleted_at IS NULL` query
  sees none of them, and a repeated delete leaves `purge_after` identical. Replacing the soft
  delete with a hard one turns that test red (`expected { conversations: +0 … } to deeply equal
  { conversations: 1 … }`)
- [x] 9.3 Implement the hourly purge trigger (its `DELETE FROM conversations WHERE deleted_at IS
  NOT NULL AND purge_after <= now()` is the **only** place a hard delete happens during normal
  operation — cascading dependent-row removal via `ON DELETE CASCADE` was already validated
  directly for this exact statement shape) and the administrative immediate-erasure path (an
  access-controlled operation, not a public endpoint); verify a past-retention conversation is
  fully purged, cascading correctly, leaving only its tombstone, and that a late upsert attempt
  against it is rejected both right after the soft-delete and after this purge has run **Done, verified
  2026-12-05**: `purgeExpired` in `services/telemetry/src/retention.ts`, invoked hourly by the new
  `maintenance` function (`src/maintenance.ts`) through the `0 * * * *` schedule trigger declared
  in `neon.ts` — a function of its own rather than a path on the service, so `/v1` stays exactly
  the contract's surface. Immediate erasure stays a manual, access-controlled operation and is now
  written out in `README.md` beside the administrative-revocation note, tombstone-first so an
  in-flight batch cannot store the conversation again. Verified by the same test: the purge
  removes the conversation and all three dependent tables, leaves the tombstone, and the late
  upsert is `skipped: tombstoned` both before and after it. Declaring the trigger is repository
  configuration only — applying it to the Neon project needs the user's go-ahead
- [x] 9.4 Implement the Postgres-backed rate limiter (per-installation, per-IP, and the global
  aggregate counter keyed by the all-zeros sentinel installation id) and its hourly expiry sweep;
  verify an over-limit request is refused without partial effect **Done, verified 2026-12-05**: `services/telemetry/src/rate-limit.ts` — fixed windows in
  `rate_limit_counters`, one statement bumping every scope at once (the caller's installation, a
  version-8 UUID derived from its source address, and the all-zeros aggregate sentinel), a daily
  per-installation quota alongside the per-minute one, `Retry-After` on the refusal, and
  `sweepRateLimitCounters` run by the hourly `maintenance` function. Applied to `/v1/enroll` and
  `/v1/ingest`; `/v1/ingest` also refuses a body over 1 MiB with `413` before reading it and caps
  each array at 500 entries. `tests/ingest.test.ts`'s "a request over its rate limit is refused…"
  shows the `429` leaving the database exactly as it was
- [x] 9.5 Implement the Rust-side drainer: batch by entity type from both `sync_outbox` and
  `pending_deletes`, resolve local content applying the generation-comparison eligibility check
  (§5.5), send, remove local rows only for `operation_id`s present in `applied` or `skipped`; on a
  `422`, retry the same operations individually (batch
  size one) rather than resending the identical batch, and log-and-exclude (not infinite-retry)
  any operation that still `422`s alone; on a network error, timeout, or `429` (respecting any
  `Retry-After`), leave rows queued for the next natural drain tick; verify a network error leaves
  rows queued and a later retry succeeds, and that a permanently-malformed single operation does
  not block the rest of the queue from draining **Done, verified 2026-12-05**: new
  `src-tauri/src/accounts/telemetry_drain.rs`. A pass is three steps — `batch`/`owed_batch` read
  what is owed, `send` makes the request, `settle`/`settle_owed` remove what settled — rather
  than one, so **no request is ever made while a Project's lock is held**; one function holding
  the connection throughout would have stopped every reply in that Project for as long as the
  service took to answer. `batch` applies §5.5's eligibility through `outbox::next_batch`, drops
  operations stamped with another identity, and leaves queued anything not yet sendable (a
  message still streaming, an invocation still running). Only operation ids in `applied` **or**
  `skipped` are removed; a `422` is retried an operation at a time and one that still `422`s
  alone is logged and dropped, never retried for ever; a network error, a timeout or a `429`
  settles nothing and carries `Retry-After` back to the caller. `cargo test telemetry_drain`
  (Linux) — 3 tests pass:
  `a_pass_the_service_never_answers_leaves_everything_queued_for_the_next` (nothing dequeued, the
  later attempt drains the lot in one request),
  `one_operation_the_service_will_never_take_does_not_hold_back_the_rest` (the whole batch first,
  then one at a time, the queue empty afterward) and
  `a_batch_carries_each_entity_as_the_service_reads_it` (the payload's shape, RFC 3339 times, the
  title present only because history is on). Both of the first two go red against a drainer that
  dequeues on a transient failure or does not isolate a `422`. **Wired, which the task does not
  spell out but §5.5's 13 `dead_code` warnings did**: `AppState::drain_periodically` runs a pass
  every 60 seconds over every open Project plus `telemetry.sqlite`, honouring `Retry-After` up to
  an hour. Nothing leaves the device until `MINI_ME_TELEMETRY_URL` is set and an identity has
  enrolled — **the 60-second cadence, and that there is now a background sender at all, deserve
  the user's explicit look before release**. `time` is a new direct dependency (already in
  `Cargo.lock` transitively, so no new crate enters the build), for the RFC 3339 timestamps the
  service takes
- [x] 9.6 Verify logging never includes a bearer token, full request bodies, or raw database
  error detail, across a success, a validation failure, and a rate-limit rejection **Done,
  verified 2026-12-05**: one request log line per response in `src/app.ts` (method, path, status,
  installation id — never the token, the body or a field of it), and `onError` now reports the
  error class plus the SQLSTATE from the existing `src/pg-errors.ts`, never the driver's message
  or detail. `tests/ingest.test.ts`'s "no log line carries a token, a request body, or a database
  error's own detail" captures `console.log`/`console.error` across a success, a `422`, a `422`
  from a foreign-key violation and a `429`, asserts each was logged, and asserts no line contains
  the bearer token, the conversation title or the message content

## 10. End-to-end verification

A dedicated pass, run only once the sections above are implemented and only against a fresh test
branch/database distinct from both `main` and the already-used `schema-validation-test` branch
(which held only synthetic schema-level fixtures, not application traffic) — never with real user
conversation content.

- [x] 10.1 Set up: a separate Neon branch (or a wholly separate throwaway project), and a local
  build with both consent toggles reachable; use synthetic, clearly-fake conversation content
  throughout, never real user data **Done, verified 2026-12-08** on `AI` against the Neon branch `dev`: see §11.9 for the setup; all content synthetic.
- [x] 10.2 Real Mini-Me run, real provider: send a message to a Mini-Me whose Workflow makes more
  than one model call under one `call_id`, including at least one non-streaming decision/
  summary call; inspect `project.sqlite` directly and confirm distinct invocation ids sharing the
  `call_id`, a `model_calls` row for the non-streaming call with `ttft_ms` NULL, and a
  `response_metrics` row whose `ttft_ms` matches the call that actually produced visible text. If
  reachable with an available model/provider, also force the forced-tool-choice fallback in
  `structured_arguments()` (§3.3) and confirm it records as two invocations under one `call_id`,
  the first `failed` **Done, verified 2026-12-08** on `AI` against the Neon branch `dev`: Investigator (parallel Scout and Wonder, Plan, a Refute/Revise loop with a decision, a Testable? decision, an approval, Experiment, then the summary) produced nine `model_calls` rows under one reply, each Step its own `call_id`; the two decisions (`stress-test`, `testable`) are non-streaming with `ttft_ms` NULL and `tokens_out` 13 and 14; `response_metrics.ttft_ms` was 220696 ms, inside the summary call that produced the visible text, not the 157 s first token of the parallel Steps. The forced-tool-choice fallback was not forced (llama-swap's gemma4 accepts a forced tool).
- [ ] 10.3 A Workflow hand-off between two Mini-Mes in one reply: confirm each Mini-Me's calls
  are attributed to the right `trait_id` **Not exercised**: no built-in Mini-Me's Workflow hands off
  to another, so it needs a user-made one; the attribution path is covered by
  `a_model_invocation_takes_its_steps_trait_and_ignores_a_late_finish`
- [x] 10.4 Pause and resume (an approval component): confirm `active_duration_ms` excludes the
  paused span while `latency_ms` includes it **Done, verified 2026-12-08** on `AI` against the Neon branch `dev`: the approval held the reply 36 s; `latency_ms` 223255 against `active_duration_ms` 187049, the difference being the pause.
- [x] 10.5 Cancel a reply with a model call still in progress on another branch: confirm that
  call's record reaches `cancelled`, not left `running`, and that `response_metrics` reflects it **Done, verified 2026-12-08** on `AI` against the Neon branch `dev`: stopping a reply while Refute ran left that row `cancelled` with every number NULL, the earlier Steps `success`, no row `running`, and `response_metrics` for the cancelled reply (13089 ms, no `ttft_ms`).
- [x] 10.6 Offline recovery: kill the app mid-call (after a `ModelCallStarted` report, before
  `ModelCallFinished`); reopen it; confirm the row resolves to failed/interrupted with no
  fabricated values, confirm this happens before `recover_interrupted`'s own message-level sweep,
  and confirm a message left `Streaming` is recovered the same way `recover_interrupted` already
  does today **Done, verified 2026-12-08** on `AI` against the Neon branch `dev`: `kill -9` while Plan ran; after reopening the app the row stayed `running` until the Project was opened, which resolved it to `failed`/`interrupted` with every number NULL and `completed_at` set, and the reply to `failed` with `response_metrics.error_code = interrupted`.
- [x] 10.7 **Superseded by §11.9** (consent is now decided per conversation; the checks below
  describe the generation mechanism §11 removes). Consent changes mid-flight, symmetrically for both tiers: queue a conversation/message
  row while "Share conversation history" is off (metrics-only), turn history on, let it drain —
  confirm it sends without content (enqueue-time generation stamp, not current state, decided
  that); separately, queue a `model_calls` entry while metrics is on, turn metrics off then back
  on before it drains — confirm it is discarded unsent, symmetric with the history case; queue one
  while history is on, turn history off then back on before it drains — confirm it still sends
  without content (the off/on cycle invalidated it, permanently, for that row); confirm nothing
  already synced under either tier is ever backfilled Superseded; §11.9 covers the per-conversation decision.
- [x] 10.7b **Superseded by §11.9.** Closed-Project durability: queue operations in a Project, close it, toggle a consent
  tier off and back on while it stays closed, reopen and drain it; confirm invalidation applied
  exactly as if the Project had stayed open — no sweep of that Project's database was needed or
  possible while it was closed Superseded; §11.9 covers the per-conversation decision.
- [x] 10.8 Duplicate delivery: resend an already-acknowledged batch; confirm no duplicate rows
  in the test database Covered by `tests/ingest.test.ts` `a resent batch is stored once and acknowledged the same way again` against a real Postgres; not repeated through the app.
- [x] 10.9 Concurrent deletion: delete a conversation locally while a batch containing an upsert
  for it is in flight from a genuinely separate concurrent request; confirm the remote result is
  deleted, not updated, and that the advisory lock actually serialized the two Covered by `tests/ingest.test.ts`'s lock-serialization test against a real Postgres.
- [x] 10.10 Deadlock avoidance: construct two genuinely concurrent ingest requests that each touch
  the same two conversations in opposite orders; confirm neither blocks on the other indefinitely Covered by `tests/ingest.test.ts`'s opposite-order deadlock test, ten rounds against a real Postgres.
- [x] 10.11 Lost-credential recovery with pending operations: queue some operations for an
  existing conversation, simulate a *lost* keychain credential, let the app re-enroll
  automatically under a fresh identity; confirm the old-identity-stamped operations are dropped
  (never sent under the new identity), that the same old conversation does not resume syncing
  under the new identity (its sync simply stops), and that a brand-new conversation created after
  re-enrollment syncs correctly under the new one **Done, verified 2026-12-08** on `AI` against the Neon branch `dev`: with 30 operations queued and three conversations owned by identity `…fa1b02`, the keyring was removed with the app closed; the next pass registered `…5db34c` (`POST /v1/enroll` 201), the following pass dropped the 30 old operations without a request and sent a new conversation under the new identity; `conversation_identities` kept `…fa1b02` for the old ones, which never synced again; Neon shows nothing under `…fa1b02`.
- [x] 10.12 Revoked vs. lost, and self vs. administrative: with the credential still present in
  the keychain, have the server respond `409`/`revoked, reason: "self"` (simulating the client's
  own earlier `/v1/revoke`) to an authenticated call; confirm toggling consent off and back on
  mints a fresh identity and resumes sharing normally. Separately, have it respond `409`/`revoked,
  reason: "admin"`; confirm the app does **not** automatically register a new identity, that
  toggling consent off and back on in the official client **still does not** enroll a fresh
  identity (the administrative revocation is not bypassed this way), that a distinct
  "sharing unavailable" state is shown instead of a silent no-op, and that this held even across
  a simulated app restart **Done, verified 2026-12-08** on `AI` against the Neon branch `dev`: `revoked_reason = 'admin'` set in Neon → the next pass got `401 revoked/admin`, `telemetry_admin_revoked` saved, About says "Sharing is unavailable…", the switch off-and-on changed nothing (no enroll request), and so after a restart. `revoked_reason = 'self'` on the next identity → `401 revoked/self`, identity dropped and `telemetry_self_revoked` saved, a whole pass went by with no registration, and the switch off-and-on registered `…321a44` on the following pass.
- [x] 10.13 Whole-Project deletion: share data for a conversation, let it fully sync and
  acknowledge (nothing left pending), then delete the whole Project; confirm a delete instruction
  is still generated from `conversation_identities` and eventually reaches the server **Done, verified 2026-12-08** on `AI` against the Neon branch `dev`: deleting the Project kept five instructions in `telemetry.sqlite` (three per the admin-revoked identity, one per the self-revoked one, one per the current one) with the Project folder; the next pass sent the current identity's deletion (soft delete and tombstone in Neon) and dropped the other four, whose identities can never be presented again.
- [x] 10.14 Soft-delete-then-purge, through the real app: delete a conversation that was shared,
  confirm (via direct inspection) its dependent rows are still physically present immediately
  afterward while the app/any ordinary query shows it as gone; shorten the test branch's retention
  window via configuration, let it elapse, confirm the scheduled purge removes its data and leaves
  only the tombstone, and that a subsequent upsert attempt for it is rejected both before and
  after that purge **Done, verified 2026-12-08** on `AI` against the Neon branch `dev`: both soft-deleted conversations kept their rows; with `purge_after` moved into the past the maintenance function (run by hand) purged 2, cascading their messages, calls and metrics, and both tombstones survive. The late-upsert rejection before and after the purge is covered by `tests/ingest.test.ts`, not repeated through the app.
- [x] 10.15 Permanent vs. transient ingest failures: send a deliberately malformed operation
  alongside valid ones in one batch; confirm the valid ones are not blocked forever by the
  malformed one once the drainer retries individually, and that the malformed one is logged and
  excluded rather than retried indefinitely; separately, confirm a simulated network error leaves
  everything queued and a later retry succeeds Covered by `telemetry_drain`'s `one_operation_the_service_will_never_take_does_not_hold_back_the_rest`, `one_operation_too_large_for_the_service_does_not_block_the_queue_for_ever` and `a_pass_the_service_never_answers_leaves_everything_queued_for_the_next`; the real service's `401` and `201` were seen in §10.11-10.12.
- [x] 10.16 Inspect both databases directly (`sqlite3`/`node:sqlite` against
  `project.sqlite`/`telemetry.sqlite`; `psql`/the Neon console against the test branch) at each
  step above, rather than only trusting application-level success responses **Done, verified 2026-12-08** on `AI` against the Neon branch `dev`: every step above was read from `project.sqlite`/`telemetry.sqlite` with Python's sqlite3 and from Neon with SQL, never only from the app.

## 11. Per-conversation text sharing, metrics always, Neon quota (requirements: "Usage metrics
   are always shared; conversation text is decided per conversation", "Whether a conversation
   shares its text is fixed when it is created and durable", "The server never stores text for a
   conversation not marked as shared", "Automatic, transparent enrollment…", "Syncing is paced to
   spend little on the service", "Deleted conversations are retained, then purged…";
   developer-mode's "Jev's answers need Developer mode" and "Reply debug details need Developer
   mode" as modified)

The 2026-12-07 revision (design.md §6, "Neon quota"). It replaces the generation mechanism of
§5.1/§5.5/§5.6, the consent reporting of §5.7 and the two-toggle UI of §6.1/§6.5, and absorbs the
open findings of the branch review (oversized text, enrollment on a fresh install, configurable
retention, the contract's wording). One task at a time; the user runs every build and test.

- [x] 11.1 Revise this change's artifacts for the new model: `design.md` §6 and "Neon quota",
  the `usage-data` spec delta, a `developer-mode` spec delta, `design/api-contract.md`,
  `design/local-schema.sql` (16→17), `design/remote-schema.sql` (`0002`), `proposal.md`, this
  section **Done 2026-12-07** through `/openspec-update-change`
- [x] 11.2 Service, per-conversation sharing: migration `0002_share_content.sql`
  (`conversations.share_content`; drop `installations.share_metrics`/`share_history`/
  `consent_rev`); `conversationEntry` gains `share_content`; `upsertConversation` writes it once
  (`ON CONFLICT` leaves it) and stores `title` only where it is true; after the conversations are
  upserted, read the flag of every conversation the batch touches (as `tombstones` does) and let
  `upsertMessage` store `content` only where it is true; remove `currentConsent`, the
  `consent_metrics_off` reason, `POST /v1/consent` and `installations.ts`'s consent fields;
  `channel` comes from the authenticated installation. Tests: drop the consent ones; add one that
  a message carrying `content` for a conversation stored with `share_content = false` is stored
  with `content` NULL (safety). Verify: `cd services/telemetry && npm run typecheck && npm test`
  **Done, verified 2026-12-07**: `npm run typecheck` clean; `npm test` (Windows, Docker) — 3 files,
  24 tests pass, including `text sent for a conversation that does not share it is dropped, and
  the decision never flips`
- [x] 11.3 Service, quota: `RETENTION_DAYS` in `env.ts` (positive integer, default 30, validated
  at start) feeding `RETENTION_WINDOW`; the maintenance trigger daily (`0 3 * * *`); README's
  "Environment" and "Functions". Verify: `npm run typecheck && npm test`; the service refuses to
  start with `RETENTION_DAYS=abc` **Done, verified 2026-12-07**: `retentionDays()` is read apart from the
  URLs so `retention.ts` loads where no database is configured (the tests); loading it with
  `RETENTION_DAYS=abc` throws `Invalid environment`, with `7` gives `7 days`, unset `30 days`.
  `npm run typecheck` clean; `npm test` (Windows, Docker) — 24 tests pass
- [x] 11.4 Client, queue and schema: migration 16→17 in `projects/db.rs` from
  `design/local-schema.sql` (`conversations.share_content`; `sync_outbox` rebuilt without the
  stamps, rows carried over), `SCHEMA_VERSION = 17`; `conversations::insert` writes
  `share_content` from `consent.share_history`; `outbox.rs` loses `Generations`, `Eligibility`,
  `Stamps`, `Sending.content`, `Queuing` and the discard path — `queue` keeps the identity and
  owner gates, `with_parents` and `advance`; `telemetry_drain.rs` loses `Carries` and the
  generation arguments, reads `share_content` (a join for messages) to include `title`/`content`
  and sends `share_content` on the conversation entry, and leaves out text over
  `MAX_CONTENT_BYTES` (256 KiB) with a line in stderr; `ipc.rs` adapted only as far as compiling
  needs. Tests: drop the generation and stamp tests; add one that a conversation with
  `share_content = 0` goes without `title`/`content` and one with 1 goes with both (safety), and
  one that text over the cap leaves the entry without `content` but with its metrics queued
  (lost data). Verify: `cd src-tauri && cargo test outbox:: && cargo test telemetry_drain::` **Done, verified 2026-12-07** (Windows): `cargo test outbox::` 10 pass,
  `cargo test telemetry_drain::` 7 pass (including the two new ones), `cargo test db::tests` 11
  pass including `a_version_16_database_keeps_its_queue_and_shares_no_conversations_text`
- [x] 11.5 Client, state and sending: `Settings` loses `share_usage_metrics`, both generations,
  `telemetry_consent_rev`, `telemetry_consent_reported` and gains `telemetry_self_revoked` (set
  by `forget_identity`, cleared by the history switch's off→on); `Consent { share_history,
  telemetry_installation_id }`; `telemetry_sync.rs` loses `report_consent` and its types;
  `ipc.rs`: `DRAIN_EVERY` five minutes, the drain enrolls whenever there is no identity and no
  revocation is remembered (no toggle condition), `set_share_usage_metrics` removed,
  `set_share_conversation_history` only saves, `UsageSharing` without `share_usage_metrics` and
  with `trouble` always computed. Verify: `cd src-tauri && cargo test`; in the app, a fresh
  config dir with `MINI_ME_TELEMETRY_URL` set registers an identity within five minutes without
  Settings being opened
- [x] 11.6 UI: `AboutPage.tsx` with one switch whose text says it applies to conversations
  created from now on and that usage metrics are always shared; `api.ts`, `protocol/types.ts`,
  `useUsageSharing.ts`, `lib.rs` without the metrics command. Verify: `npm test`, and Settings
  → About in the app
- [x] 11.7 Local debug always stored: `jev_record` always returns the full record and
  `RouteSettings` loses `show_answers`/`show_asked`; `Settings::reply_debug` sends `details` and
  `tools` as always on and keeps `input` behind its switch and Developer mode; DeveloperPage's
  switch descriptions say "show". Verify: with Developer mode off, a sent message writes a Jev
  record and `model_call`/`tool_call` entries without `messages` into `debug_records`; with
  "Show what the AI read" on, with `messages`
- [x] 11.8 Finish: CHANGELOG line, archive the change (syncing the `usage-data`,
  `trait-execution` and `developer-mode` deltas), pull request into `dev` — asking first **Done 2026-12-08**: CHANGELOG line written; archived with `openspec archive`,
  syncing the three deltas (25 added, 2 added, 2 modified); pull request opened from
  `feat/usage-data-sharing-consent` into `dev` with the evidence in `evidence/`
- [x] 11.9 End-to-end, against the local service and PostgreSQL, replacing §10.7/10.7b: with the
  switch off create conversation A and send a message → remote `share_content = false`, `title`
  and `content` NULL, `response_metrics` present; with the switch on create conversation B →
  `share_content = true`, title and text present; turn the switch off and keep writing in B → the
  text still arrives; write in A → still no text; paste more than 256 KiB in B → row and metrics
  arrive, `content` NULL; with the switch on, reply to a question older than the identity → the
  reply and its parent both arrive; delete B with the switch off → the soft delete arrives

## What §10 already has evidence for

None of §10 is ticked: every task there is written against a fresh Neon branch and a real
provider, and neither was available. What follows was exercised instead on a Linux workstation,
through the real app on a private display, against the real service run locally over a real
PostgreSQL — so it is evidence that reduces what §10 has left to find, not a substitute for it.

- The migration runs in the app: a Project created by the running app opens at `user_version` 16.
- `POST /v1/enroll` → `201` and `POST /v1/consent` → `200`, and `installations` then held
  `share_metrics`/`share_history` matching the two switches with `consent_rev = 1`. This is the
  gap §5.7 was added for: without that second call the server keeps both tiers false and shares
  nothing, whatever the app shows.
- Recovery without anyone asking: with the service stopped, turning a tier on left a pending
  identity and no active one; when the service came back the drain registered it ~40s later
  **under that same pending identity**, and reported consent ~50s after that.
- Creating a Conversation wrote `sync_rev = 1`, one `sync_outbox` row stamped with both tiers'
  current generations, and one `conversation_identities` row.
- `POST /v1/ingest` → `200`, after which the local queue was empty: the row reached
  `conversations` remotely with its `project_id`, its title (history was on) and `sync_rev = 1`.
- A title-only rename raised `sync_rev` to 2 and queued again, and the service applied it rather
  than refusing it as stale — §5.3's own check, end to end.
- §6.5 was read on screen, including the new sentence Settings shows when the keychain refuses.

- Messages: sending one stored it with `sequence_number` 1, its failed reply 2, and both reached
  `messages` remotely carrying their text while history was on. Without §5.8's numbering no
  message could have been ingested at all.
- A reply that ends without reaching a provider still records `response_metrics`: it arrived with
  `latency_ms = 6`, `active_duration_ms = 6`, `ttft_ms` **NULL** (nothing was ever shown, so there
  is no first token to time) and the normalized `error_code = model_not_set`.
- **Consent decided at enqueue, not at send.** A message queued while "Share conversation history"
  was **off** was stamped `(metrics 0, history NULL)`; history was switched back **on** before the
  drain, and the row still reached the server with `content` **NULL**, while the two queued while
  it was on kept their text. Reading the switch at send time would have sent it. Switching a tier
  on left its generation at 4, as §5.1 requires -- only switching off advances it.
- Deleting a Conversation cleared `conversations`, `messages`, `response_metrics` **and**
  `conversation_identities` locally, leaving one `('conversation', 'delete', NULL, NULL)` row --
  no generation stamp, as a deletion carries none. Remotely it wrote the tombstone and set
  `deleted_at` while the conversation and all four messages stayed **physically present**: the
  soft delete §9.2 corrected, without which the retention window would not exist.

**Not covered, and why:** anything that needs a real model invocation -- `model_calls` and a real
`ttft_ms`, an approval pause, a cancellation, recovery after a kill (§10.2-10.6). The workstation's
GPU could not load a model. The scheduled purge was not watched elapse either; it is covered by
the service's own tests against real PostgreSQL.

## Workflow follow-up

- **Two pre-existing weaknesses in how an enrollment answer is read.** `POST /v1/enroll` is
  taken as successful from its status code alone, so a gateway answering `200` with an HTML page
  would have the client save an identity the service never registered and call it shared. And a
  `429` carrying `Retry-After` is classed as the service being unreachable, so the client retries
  on its own minute rather than the pace it was asked for, and says it could not reach CIP when
  CIP answered. Neither is new to this change; both are worth closing before real traffic.
- **About does not hear a change made while it is open.** Why sharing has not started is read
  when the page mounts and when a toggle answers, so a registration that succeeds — or starts
  failing — on a drain tick while the page is on screen is not shown until it is reopened. The
  same gap makes a revocation the drainer learns about invisible until then. Closing it needs a
  core-to-UI event for settings changes, which does not exist yet; reopening About is correct
  today, and nothing is wrong once it is reopened.
- **Privacy review needed again (2026-12-07).** CIP's privacy review accepted metrics on by
  default, on the grounds that every workshop attendee is told about the sharing and shown how
  to turn it off if they would rather not. §11 goes further: usage metrics have no switch at all,
  and conversation text is decided per conversation when it is created. Both are to be put to
  the privacy office before release; the code does not wait for that answer.
- **A part-removed Project's deletions: a trade-off you should settle, not a defect.** Removing a
  Project is not one step, and the two ways it can fail want opposite answers. The instructions it
  owes the service are written down before the removal, so stopping midway loses nothing; what is
  left is deciding when they may be sent. **The implementation sends them once the folder is no
  longer a Project** (its `project.sqlite` has gone), because a removal that took the database and
  then failed on a file Windows held open leaves a folder the app no longer lists and the user can
  no longer ask to delete — waiting for it to disappear would strand the deletion for good, and
  the user did ask for it. The cost: if that `project.sqlite` is then restored from a backup, the
  Project comes back locally while the service has already tombstoned its conversations, and they
  can never sync again. The alternative — wait for the whole folder — swaps a stranded deletion
  for that. Both outcomes are permanent; this one at least does what the user asked. Say if you
  want it the other way.
- **`telemetry.sqlite`'s `pending_deletes` has a column the design file does not list.** The above
  needs `project_folder TEXT NOT NULL` on `pending_deletes`, which `design/local-schema.sql:220`
  does not have. The migration carries it; the design file needs it added by whoever owns that
  artifact.
- **The schema cannot express "a token hash is unique among live credentials"**, because the
  previous-token grace window is time-bounded and `now()` is not immutable in an index. The lookup
  therefore fails closed — a hash matching more than one installation authenticates as none — which
  is correct but query-shaped rather than structural. The clean fix is a credentials table keyed on
  the hash, which is a design decision, not an implementation one.
- **Gate: this proposal, `design.md`, and the schema/API contract in `design/` must be reviewed
  and approved by CIP's legal or privacy office before any task above is picked up** — the
  two-tier consent model, message-content sharing specifically, the 30-day retention default,
  and the administrative privacy-request process are policy decisions, not engineering ones, and
  the issue's own acceptance criteria require this review explicitly. See design.md's "Pending
  institutional policy" for the exact list of what still needs sign-off.
- The disposable Neon branch used for schema validation (`schema-validation-test`,
  `br-lucky-resonance-bef9nwrf`) holds only synthetic fixture data and can be deleted whenever
  asked; it was left in place rather than deleted automatically since deletion is a destructive
  action requiring direct instruction.
- Add this change to the Roadmap (`docs/roadmap.md`) once the review above has happened and
  implementation is about to start.
- Add a CHANGELOG entry once shipped (new Settings toggles are user-visible).
- Archive the change with `/opsx:archive`, syncing the `usage-data`, `trait-execution` and
  `developer-mode` spec deltas, then open the pull request into `dev`, closing #160 (or the
  follow-up issue it is split into, if legal/privacy review changes scope). **Done, verified 2026-12-07** (Windows): `cargo test` — 93 **Done, verified 2026-12-07**: `npx tsc --noEmit` clean, `npm test` — 9 files, 23 **Done, verified 2026-12-07** (Windows): `cargo test` — 93 pass,
  `npx tsc --noEmit` clean, `npm test` — 23 pass; the `debug_records` check in the app is left
  to 11.9. The Windows run of `cargo test` was then found to kill its runner on any test that
  spawns a child process (an environment problem, not this change); the same working tree ran
  on the Ubuntu host `AI` through Slurm (job 66): `cargo test` — 93 pass
  tests pass; the About page is looked at in 11.9
  tests pass; the in-app registration check is left to 11.9
  **Done, 2026-12-07/08** on the Ubuntu workstation `AI` (debug build on a virtual display with a
  GNOME keyring, the service run with `@hono/node-server` on `127.0.0.1:8787` against the Neon branch
  `dev` (`br-calm-surf-be2rq5fx`, migrations `0001` + `0002` applied there), driven with pynput
  and screenshots). Seen so far: a fresh install registered on the second drain pass without
  Settings being touched (`POST /v1/enroll` 201; the first pass found no keyring collection and
  About said so); Conversation A, created with the switch off, reached Neon with
  `share_content = false`, `title` NULL, every `content` NULL and `response_metrics` rows
  (`latency_ms` 4-5, `error_code = model_not_set`); Conversation B, created with the switch on,
  arrived with its title and text, and the message written in B after the switch was turned off
  still arrived with its text; a rename of B reached `title` with `sync_rev` 6; deleting A
  soft-deleted it remotely (`deleted_at` set, `purge_after` 30 days later, both messages kept, one
  tombstone); the queue drained in three `/v1/ingest` requests in half an hour, one per pass
  that had something queued; with Developer mode off, `debug_records` holds a Jev record per
  message. 2026-12-08: with the Custom provider pointed at `AI`'s llama-swap (`gemma4`), the
  model call failed server-side (every llama-swap model answered 500, "upstream command exited
  prematurely" — the workstation's LLM service, not the app), which still exercised the path: a
  `model_calls` row (`custom`/`gemma4`, `failed`, `provider_unavailable`, 2803 ms, no tokens),
  a `reply` debug record with details and no `messages` while Developer mode was off, and both
  rows reached Neon on the next pass with the reply's `response_metrics` (5293 ms). Once the
  workstation's GPU driver was fixed, a streamed reply from `gemma4` succeeded: `model_calls`
  (`success`, 614 ms, `ttft_ms` 286, tokens NULL — llama-swap reports no usage when streaming),
  `response_metrics` (`latency_ms` 727, `ttft_ms` 390, no error), the reply's text in `messages`
  since Conversation B shares it, and a `reply` debug record with details and no `messages`; all
  of it reached Neon on the fifth `/v1/ingest` pass. Not exercised: a reply to a question older
  than the identity, covered by `outbox`'s
  `a_reply_queues_the_message_it_answers_even_when_the_identity_came_after_it`. The oversized text
  is covered by `telemetry_drain`'s unit test; typing 256 KiB through the UI driver is not practical
