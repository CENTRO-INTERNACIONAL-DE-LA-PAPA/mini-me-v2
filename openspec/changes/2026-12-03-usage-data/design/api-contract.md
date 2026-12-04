# API Contract — `services/telemetry/` v1

Base path `/v1`. Every endpoint below is JSON in, JSON out, over HTTPS. Every authenticated
endpoint resolves the caller's identity solely from `Authorization: Bearer <token>` — no request
ever carries a client-asserted `installation_id`; the server looks it up by `sha256(token)`
against `installations.token_hash` (and, during a rotation grace window, also against
`previous_token_hash`, see `POST /v1/rotate`).

## `POST /v1/enroll` — unauthenticated (this call issues the credential)

The client generates its 256-bit random token and persists it to the OS keychain **before**
calling this endpoint, so a lost response never leaves the client without a token it can retry
with — see design.md "Enrollment reliability".

Request:
```json
{ "installation_id": "uuid", "channel": "production|canary|dev", "token_hash": "base64url(sha256(token))" }
```

Responses:
- `201 Created`, `{}` — no `installation_id` row existed; one is created with this `token_hash`.
- `200 OK`, `{}` — a row already exists for `installation_id` with this **same** `token_hash`
  (an idempotent retry of a call whose response was lost the first time).
- `409 Conflict`, `{ "error": "already_enrolled" }` — a row exists for `installation_id` with a
  **different** `token_hash` and is not revoked. Refused: this is the credential-replacement
  guard. The client must mint a fresh `installation_id` to enroll again (see "A definitively
  lost credential self-heals" in design.md) — it cannot recover the existing identity without
  its original token.
- `409 Conflict`, `{ "error": "revoked", "reason": "self" | "admin" }` — the identity exists and
  is revoked. **The official client's behavior differs by `reason`**: for `"self"` (the client's
  own earlier `POST /v1/revoke`), minting a fresh `installation_id` and enrolling again is the
  normal, expected path. For `"admin"`, the official client does **not** automatically mint a
  fresh identity — it persists this fact locally and durably and refuses further automatic
  enrollment attempts until something other than the ordinary consent toggle intervenes (design.md
  "Distinguish voluntary self-revocation from administrative revocation"). This distinction is
  reported here precisely so the client does not have to guess.
- `429 Too Many Requests` — rate- or quota-limited (§ Rate limiting).

## `POST /v1/rotate` — authenticated

Proof of possession of the current (or very recently superseded) token is what authorizes a
rotation — no separate secret.

Request:
```json
{ "new_token_hash": "base64url(sha256(new_token))" }
```

Responses:
- `200 OK`, `{}` — rotated. `token_hash` becomes `new_token_hash`; the previous value moves to
  `previous_token_hash` with `previous_token_expires_at = now() + 5m`.
- `200 OK`, `{}` (no-op) — the installation's current `token_hash` already equals the requested
  `new_token_hash` (this exact rotation already happened; idempotent retry).
- `401 Unauthorized` — the presented token matches neither `token_hash` nor a still-valid
  `previous_token_hash`.
- `429 Too Many Requests`.

## `POST /v1/consent` — authenticated

Updates this installation's consent record. `expected_rev` makes the update itself a
compare-and-swap (validated directly against a live `mini-me-telemetry` test branch: an update
whose `expected_rev` does not match the stored value is the one this endpoint refuses — see the
correction report for the exact query).

Request:
```json
{ "share_metrics": true, "share_history": false, "expected_rev": 3 }
```

Responses:
- `200 OK`, `{ "consent_rev": 4 }` — applied; `consent_rev` is always `expected_rev + 1` on
  success.
- `409 Conflict`, `{ "current_rev": 5, "share_metrics": true, "share_history": true }` — the
  installation's `consent_rev` was not `expected_rev`; the caller re-reads the current state
  (returned in the same response) and retries if it still wants to change it.
- `401 Unauthorized`.

Turning `share_history` off here is what makes the server stop accepting `title`/`content` on
the next ingest (§ "Consent contract" in design.md) — it is enforced here and at ingest time, not
only by the client choosing not to send them. **Revocation is not retroactive on an
already-in-flight request**: a batch built and sent before this call lands reflects whatever
consent was true at the moment the client serialized it, not a change that arrives after.

## `POST /v1/ingest` — authenticated

One Postgres transaction per request. Every array is optional; an absent array means "none of
this kind in this batch", not an error. Every entry in every array carries its own
`operation_id` — the id of the local outbox row (or `pending_deletes` row) that produced it, as
generated client-side (a UUIDv7). **`accepted`/`skipped` in the response report `operation_id`
values, never an entity id** (a message id, a `response_metrics.message_id`, etc.) — the two are
never interchangeable, since one outbox operation always corresponds to exactly one entity write,
but the entity's own identity is not what the client tracks its queue by.

A `conversations`/`messages` entry's `title`/`content` field may be **entirely absent** — not
present at all, not `null` — when only `share_metrics` is on for that installation, or when the
local outbox row's own `history_gen_at_enqueue` stamp no longer equals history's current
generation (design.md "Consent history"): a metadata-only row is still required so
`model_calls`/`response_metrics` have a valid
foreign-key target, but nothing is lost by omitting a field that consent does not yet authorize
(design.md "Metadata-only parent rows"). **The server never trusts the client's omission alone**:
it independently checks the installation's *current* `share_history` and drops `title`/`content`
regardless of what the request contains — this is defense in depth against a client bug, not the
primary enforcement (the primary enforcement is the client's enqueue-time stamp, which the server
cannot see or second-guess, since it is never sent on the wire at all). Symmetrically, the server
also checks the installation's *current* `share_metrics` and drops any `response_metrics`/
`model_calls` entries if it is off, exactly as it drops `title`/`content` when `share_history` is
off — both consent tiers are enforced server-side, not only history.

Request:
```json
{
  "conversations": [
    { "operation_id": "uuid", "id": "uuid", "project_id": "uuid", "created_at": "...",
      "last_activity_at": "...", "sync_rev": 7, "title": "optional, omitted entirely if not authorized" }
  ],
  "messages": [
    { "operation_id": "uuid", "id": "uuid", "conversation_id": "uuid", "author_kind": "user|mini_me|system",
      "author_id": "string", "status": "complete|failed|cancelled", "reply_to": "uuid|null",
      "sequence_number": 7, "content": "optional, omitted entirely if not authorized", "created_at": "..." }
  ],
  "response_metrics": [
    { "operation_id": "uuid", "message_id": "uuid", "conversation_id": "uuid",
      "latency_ms": 1200, "active_duration_ms": 1100, "ttft_ms": 300, "error_code": null,
      "completed_at": "..." }
  ],
  "model_calls": [
    { "operation_id": "uuid", "id": "uuid", "conversation_id": "uuid", "message_id": "uuid", "call_id": "uuid",
      "run_id": "uuid", "step_id": "string|null", "trait_id": "string|null",
      "provider": "anthropic", "model": "...",
      "status": "success|failed|cancelled", "error_code": "string|null",
      "tokens_in": 400, "tokens_out": 60, "duration_ms": 900, "ttft_ms": 250,
      "cost_usd": null, "cost_source": null, "started_at": "...", "completed_at": "..." }
  ],
  "deletes": [ { "operation_id": "uuid", "conversation_id": "uuid" } ]
}
```

`response_metrics`/`model_calls` entries are present only when `share_metrics` is on for this
installation; `conversations`/`messages` entries are present whenever **either** tier is on (they
are the common parent rows both tiers need — see design.md). Every object schema is `.strict()`
(Zod) — an unknown key anywhere fails the **whole** batch, never silently stripped.

**Concurrency.** A batch commonly touches more than one `conversation_id` at once. Before touching
*any* row, the handler collects every distinct `conversation_id` the whole batch references, sorts
them (plain lexicographic order on the UUID text is sufficient — any total order works, as long as
it is the same one every request uses), and takes
`pg_advisory_xact_lock(hashtextextended(installation_id || ':' || conversation_id, 0))` for each,
**in that sorted order**, before doing any other read or write. Two concurrent requests that
share some conversations but list them in different orders would otherwise be a textbook
lock-ordering deadlock (request A locks X then waits on Y; request B locks Y then waits on X); a
single fixed global order across every request eliminates that cycle entirely. The lock is taken
whether or not a `conversations` row for it exists yet (an advisory lock is keyed on an arbitrary
value, not a row). Confirmed directly: the lock call, and the tombstone-insert/soft-delete it
guards, both ran successfully against the live test branch (see the correction report).

Processing order inside the one transaction, after every conversation's lock is held: (1) apply
any `deletes` first — **this is a soft delete, never a hard one**: insert the tombstone (if one
does not already exist for this installation/conversation) and, only if `deleted_at` is still
NULL, set `deleted_at = now()`, `purge_after = now() + 30 days`. It does **not** issue
`DELETE FROM conversations` — that statement is reserved for the scheduled purge job and the
administrative immediate-erasure path (design.md "Deletion and retention"); ordinary ingestion of
a delete operation leaves every dependent row physically present, merely excluded from here on by
the tombstone/`deleted_at` check in the next step. Validated directly: immediately after this
soft-delete, the conversation, its message, its `model_calls` row, and its `response_metrics` row
were all still physically present (`count = 1` each), while a query filtered the ordinary way
(`deleted_at IS NULL`, joined through for dependents) found none of them — and, separately, that
the scheduled purge's own `DELETE FROM conversations` (run only when `purge_after` has elapsed)
then correctly cascades them away while the tombstone survives.

(2) **Dependency order, parents before children**: within the remaining arrays, `conversations`
rows are upserted first, then `messages`, then `response_metrics`/`model_calls` — never the
reverse, since a child's foreign key would otherwise fail against a parent row from the same
batch that has not been written yet. (3) For every row in every array, skip (do not insert or
update, but still acknowledge — see "Acknowledgement" below) any whose `conversation_id` has a
`deleted_conversations` row — validated directly: a conditional insert guarded by
`WHERE NOT EXISTS (SELECT 1 FROM deleted_conversations ...)` inserted nothing against an
already-tombstoned id, both immediately after a delete and, separately, after a later purge. (4)
Within `conversations`, upsert only where incoming `sync_rev` is greater than stored. (5) Within
`messages`/`response_metrics`/`model_calls`, upsert by primary key (naturally idempotent) — but
first, drop (not store, but still acknowledge as skipped) any `response_metrics`/`model_calls`
entry if this installation's current `share_metrics` is off, and drop `title`/`content` from any
`conversations`/`messages` entry if `share_history` is off, regardless of what the request
contains. (6) Commit.

Response, only sent after commit:
```json
{
  "applied": ["operation-id-1", "operation-id-2", "..."],
  "skipped": [
    { "operation_id": "operation-id-3", "reason": "tombstoned" },
    { "operation_id": "operation-id-4", "reason": "stale_sync_rev" },
    { "operation_id": "operation-id-5", "reason": "consent_metrics_off" }
  ]
}
```
A `conversations`/`messages` entry whose `title`/`content` was dropped but whose other fields were
otherwise stored is reported in `applied`, not `skipped` — the operation itself succeeded, only
one field inside it was withheld. `consent_metrics_off` is for the case where an entire
`response_metrics`/`model_calls` entry was dropped because `share_metrics` is currently off.
A `skipped` entry is **not** a failure — it is a safe no-op the client should dequeue exactly like
an `applied` one, since resending it would change nothing (it is either for data already deleted,
or superseded by a newer update already stored). The client removes a local outbox row from
`sync_outbox`/`pending_deletes` once its `operation_id` appears in **either** list. An
`operation_id` absent from both (because the whole batch failed schema validation, `422`) stays
queued for retry.

Status codes: `200` (processed — see `applied`/`skipped` for what happened to each operation; a
batch can "succeed" at the HTTP level while every operation in it was skipped), `401` (bad token,
or `{ "error": "revoked", "reason": "self" | "admin" }` for a revoked one — same `reason`
semantics as `/v1/enroll`'s `409`), `413` (body over the size limit, rejected before JSON
parsing), `422` (schema validation failed — whole batch rejected, nothing applied), `429` (rate-
or quota-limited).

## Retry behavior: permanent vs. transient failures

A `422` is a **permanent** failure for the exact bytes that produced it — the drainer never
resends a byte-identical batch expecting a different result, since nothing about the server's
state will change what is, by definition, a malformed request. On a `422`, the drainer retries the
same operations individually (batch size of one) on its next attempt, to isolate which single
operation is malformed rather than letting one bad entry block every other operation behind it in
the queue indefinitely. An operation that still `422`s alone is logged clearly (so it is visible
in diagnostics) and excluded from further automatic retries — resolving it is an administrative
follow-up, not something an automated retry loop can safely guess at.

A network error, a timeout, or a `429` is **transient**: the operations involved stay queued and
are retried on the next natural drain tick (the existing periodic cadence, e.g. every 60s, is the
retry backoff — no additional tight in-process retry loop within one tick). A `429` response may
carry a `Retry-After` value; when present, the drainer waits at least that long before its next
attempt rather than relying solely on its own fixed cadence.

## `POST /v1/revoke` — authenticated

Self-revocation (e.g. a future "stop sharing entirely / forget this device" action). Sets
`revoked_at` and `revoked_reason = 'self'`; the token (and, during its grace window,
`previous_token_hash`) stops authenticating anything immediately. Idempotent: revoking an
already-revoked installation is a no-op `200` (its existing `revoked_reason` is left as it was —
calling this endpoint on an installation already revoked `'admin'` does not overwrite that with
`'self'`).

## Administrative revocation

Not a distinct endpoint — the same `revoked_at` column `/v1/revoke` sets, but written by an
access-controlled administrative action directly against the database (the same class of
operation as "Administrative immediate-erasure" below, not a new one), with
`revoked_reason = 'admin'` instead of `'self'`. This is the mechanism an abuse response uses. Every
authenticated endpoint's `401`/`409` "revoked" response reports whichever `reason` is actually
stored, so the official client can tell the two apart without guessing (design.md "Distinguish
voluntary self-revocation from administrative revocation").

## Administrative immediate-erasure

Deliberately **not** a public endpoint. Forcing erasure of retained (soft-deleted, within its
30-day window) or already-purged-but-tombstoned data ahead of schedule, for a genuine privacy
request, is an access-controlled, manual operation performed directly against the database by
whoever administers it — not something any installation's token can trigger, and not part of
this v1 contract's attack surface.

## Status codes used throughout
`200` success / idempotent no-op / partially-skipped-but-processed, `201` created, `401`
unauthenticated or revoked, `409` conflict (enrollment replacement guard, consent revision
mismatch), `413` payload too large, `422` schema validation failure, `429` rate/quota limited.
`5xx` is never returned for a client error — a request this contract rejects always gets a `4xx`
with no retry benefit from the client's side other than correcting the request itself.
