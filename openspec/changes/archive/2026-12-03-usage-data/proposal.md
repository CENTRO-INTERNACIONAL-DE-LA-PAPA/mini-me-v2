# Proposal

## Why

Issue #160 asks to let the team see how Mini-Me is actually used — which Mini-Mes and Traits
run, how long calls take, where they fail, and their cost — to guide what to build and fix.
Today nothing leaves the machine, and not even locally: per-call metrics only exist as an
ephemeral record behind Developer Mode, and a failed model call leaves no record at all.

**Implementation does not start on this change until it has been reviewed by CIP's legal or
privacy office**, per the issue's own acceptance criteria ("Reviewed with CIP's legal or
privacy office before anything is built"). This proposal and its design are that review
artifact; `tasks.md` ends with the review as a gate, not a formality, before any task is picked
up.

## What Changes

- The Rust core captures every model call's outcome — success or failure, with time-to-first-
  token — unconditionally, independent of Developer Mode, in new permanent local tables
  (`model_calls`, `response_metrics`), written in two phases (started, then finished) so a
  sidecar crash or an interrupted app never silently loses a call's existence. Today's
  `on_llm_error` records nothing on failure; this fixes that gap regardless of whether any
  sharing is ever turned on.
- Usage metrics (timings, tokens, errors) are shared by every installation, with no toggle;
  one Settings toggle, "Share conversation history", decides whether **full conversation titles
  and message content** (not only titles) are shared — and it decides it per conversation, once,
  when the conversation is created: a conversation created while it is on shares the text of
  every message it ever holds, one created while it is off never does, whatever the toggle does
  later. The remote service stores that decision with the conversation and enforces it itself,
  so a client bug cannot leak a title or message body past it. (This revision supersedes the two
  separately-revocable tiers of the earlier draft, which CIP's privacy office reviewed; see
  design.md "Pending institutional policy".)
- A local outbox queues every conversation's terminal-state data for sync,
  atomically with the write that made it terminal (the same database transaction, not a
  follow-up step). Conversation deletion always queues a remote delete, regardless of either
  toggle's current state, so data synced during an earlier "on" period can still be deleted
  later — and survives both an app restart and the deletion of the Project it came from.
- A new ingestion service (a Neon Function, kept in its own repository, in front of a dedicated Neon
  Postgres project) receives synced data over HTTPS. Each installation enrolls automatically and
  transparently for a bearer token it generates itself (a new `telemetry_installation_id`,
  independent of the app's existing `installation_id`), stored in the OS keychain alongside AI
  provider keys; a lost credential re-enrolls under a fresh identity without ever touching the
  old one's already-synced data.
- A deleted conversation is soft-deleted remotely (a configurable retention window, 30 days by
  default, then purged by a scheduled daily job) rather than erased immediately, so an
  accidental or duplicate delete request is safe; an administrative, non-self-service
  immediate-erasure path exists for a genuine privacy request against already-retained data.
- Out of scope: the workshop-attendance/familiarity comparison and "accelerates discovery"
  measurement raised in the issue's comments; any cost/pricing methodology beyond schema-ready
  `NULL` columns; device-attestation-strength anti-abuse (the enrollment threat model names this
  as deliberate future work, not an MVP dependency); file attachments and Jev's own
  routing/inputs.
- New external service and cost: a dedicated Neon Postgres project (`mini-me-telemetry`, region
  `us-east-2`, free tier to start) and the Neon Functions runtime hosting the ingestion API —
  the first network destination the desktop app talks to besides CIP's existing Dataverse
  integration. Syncing is paced to stay inside the free tier: the app sends every five minutes
  and only when it has something queued, and the service's housekeeping runs once a day.
- Repository baseline verified against `dev` at commit `ff420a4`: `SIDECAR_PROTOCOL` is already
  `23` there (an unrelated change bumped it after this proposal's first draft), so this change's
  protocol bump is **23 → 24**; `SCHEMA_VERSION` is unchanged at `15`, so the local migration is
  still **15 → 16**. See `design.md`'s Context section for what else moved on `dev` since the
  first draft (the prompt-based Trait adapter split into `model_chat.py`).
- Both the local SQLite and remote PostgreSQL schemas in `design/` have been **executed and
  validated** — not only described — against disposable test environments (an in-process SQLite
  database and a throwaway Neon branch forked off the real `mini-me-telemetry` project, never
  `main`). This confirmed, among other things: an ordinary delete is a **soft** delete only (its
  conversation, messages, model calls, and response metrics all remain physically present,
  excluded only from ordinary queries, for the whole 30-day retention window) and hard,
  cascading removal happens only at the scheduled purge or an administrative erasure; a message
  cannot reference a reply in a different conversation; a model call cannot claim a conversation
  that disagrees with its own message. See design.md "Validation" for the complete list and the
  test branch's disposition.
- Every remote invocation of this change's own API is tracked by its own `operation_id`
  (distinct from any entity id), and concurrent requests touching the same conversation —
  including several at once within one batch — are serialized, in one fixed order, by a
  database-level lock — both corrections from an internal consistency review of
  this proposal's first draft, detailed in design.md §7.

## Capabilities

### New Capabilities

- `usage-data`: unconditional local capture of per-model-call metrics with a durable
  started/finished lifecycle; always-shared usage metrics with per-conversation text sharing
  decided when the conversation is created; the transactional local sync outbox; the remote
  ingestion service's enrollment, rotation, ingestion, idempotency, deletion/retention and
  rate-limiting contract; the pacing that keeps the service inside Neon's free tier; and the
  documented threat model for anonymous enrollment.

### Modified Capabilities

- `trait-execution`: the sidecar now reports each model invocation's start and finish as its own
  protocol frames (`ModelCallStarted`/`ModelCallFinished`), in addition to the lifecycle this
  capability already defines (`step.started`, `run.delta`, `run.progress`, etc.). Verified by
  reading `openspec/specs/trait-execution/spec.md`: its "Starting a Trait call" requirement
  already documents `call_id`/model/context resolution and is unaffected; the new frames are an
  addition, not a change to that requirement's text.
- `developer-mode`: Jev's record, model-call details and tool calls are stored for every message
  whatever the Developer switches say; the switches only decide what is shown. "Show what the AI
  read" keeps gating its own capture, since the full prompt of every step is what weighs.
- No other existing capability's documented requirements change. In particular,
  `conversations`' documented create/rename/send/delete/reply
  behavior is unchanged from the user's perspective (the new `sync_rev` column and outbox writes
  are internal bookkeeping inside those same operations, not a change to what they do or return).

## Impact

- Rust core: `projects/db.rs` (migration 15→16: `conversations.sync_rev`,
  `messages.sequence_number`, `model_calls`, `response_metrics`, `conversation_identities`,
  `sync_outbox`), a new app-level `telemetry.sqlite` (`pending_deletes`), `sidecar/link.rs`
  (protocol 23→24: `ModelCallStarted`/`ModelCallFinished` frames, `RunContext.metrics`),
  `sidecar/runs.rs` (frame handling, `trait_id` resolution, `recover_interrupted_model_calls`,
  run before the existing `recover_interrupted`), `conversations.rs`
  (`complete_reply`/`fail_locked`/`cancel_reply`/`create`/`rename`/`set_title_if_default` moved
  onto `persist_all` with a running-call sweep, metrics, and identity-stamped outbox writes all
  in the same transaction; delete cascade; conversation-identity-driven Project-deletion
  pending-delete hand-off), `accounts/settings.rs` (one new toggle, `telemetry_installation_id`,
  the revocation flags), `accounts/secrets.rs` (new keychain entry), `ipc.rs`/`lib.rs` (new
  commands, a shared `Arc<Mutex<Consent>>`), new `telemetry_sync.rs`/`telemetry_drain.rs`
  modules (HTTP client + a background drainer every five minutes that reads each conversation's
  own sharing flag, mirroring `accounts/dataverse.rs` and `app/updates.rs`).
- Sidecar: `debug.py` (always-on metrics recording, the `on_llm_error` fix), `providers.py` (ttft
  timestamping in `stream()`; the two new frames also wrap the non-streaming
  `structured_arguments`/`structured_answer`/`ask_arguments`/`ask_structured` calls used by
  decisions, approval questions, and summaries — not only the streamed Trait-answer path),
  `model_chat.py` (the two new frames sent around each `providers.stream()` call).
- UI: one new Settings toggle and a minimal sync-status row, modeled on the existing Developer
  Mode row in `AboutPage.tsx`; the Developer page's Jev and reply-debug switches become
  display-only.
- New service, in its own repository: a self-contained Node/TypeScript Neon Function (Hono,
  `pg`, Zod, hand-written SQL migrations), its own `package.json` and tests, deployed
  independently of the desktop app's release cycle. The API contract the app relies on is in `design/`.
