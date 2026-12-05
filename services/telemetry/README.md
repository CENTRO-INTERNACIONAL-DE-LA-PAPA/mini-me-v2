# `services/telemetry`

The ingestion service for Mini-Me's usage data: a Neon Function (Hono, `pg`, Zod) in front of the
`mini-me-telemetry` Neon Postgres project. It is deployed on its own, independently of the desktop
app's release cycle.

The contract it implements is
`openspec/changes/2026-12-03-usage-data/design/api-contract.md`; the schema is
`migrations/0001_init.sql`, which is the executed form of that change's `design/remote-schema.sql`.

## Environment

- `DATABASE_URL` — the pooled endpoint; what the running function uses.
- `DATABASE_URL_UNPOOLED` — the direct endpoint; **required** to run migrations, which hold a
  session-scoped advisory lock that the pooled endpoint cannot keep on one server session.

Both are injected by Neon.

## Commands

```sh
npm run migrate     # apply every pending migration (needs DATABASE_URL_UNPOOLED)
npm run typecheck
npm test            # starts a real Postgres in Docker; Docker must be running
```

## Functions

Two are deployed from this directory (`neon.ts`):

- `telemetry` (`src/index.ts`) — the `/v1` service the API contract describes.
- `maintenance` (`src/maintenance.ts`) — the hourly housekeeping an `0 * * * *` schedule trigger
  invokes. It runs the retention purge and the rate-limit counter sweep, and nothing else. It is
  its own function rather than a path on the service so the `/v1` surface stays exactly what the
  contract names. Both of its steps act only on deadlines that have already passed, so an
  invocation from anywhere else repeats the same no-op and can reach nothing still retained.

## Rate limiting

Fixed windows counted in `rate_limit_counters`, not per isolate: a function that scales out would
otherwise multiply every limit by however many isolates happen to be running. `src/rate-limit.ts`
holds the allowances. Three scopes share the table, told apart by `installation_id`: the caller's
own id, a UUID derived from its source address, and the all-zeros sentinel the schema reserves for
the aggregate across every installation. The window length is part of the counter's key, so a
daily and a per-minute window never share a row when their boundaries coincide at midnight.

Per-IP allowances are deliberately far above per-installation ones. A research institute puts
every machine on its campus behind one address, so a per-IP limit tight enough to bound one
abusive client would lock out a whole site; it bounds a single source, and the aggregate scope is
what bounds the service as a whole.

A request over any of its limits is refused with `429` and a `Retry-After` before its handler
runs, so nothing it asked for is partially applied. Counters whose window closed are deleted by
the hourly `maintenance` function rather than left to grow.

## Administrative revocation

Revoking an installation on the operator's initiative is deliberately **not** an endpoint. It is
the same `installations.revoked_at` column that `POST /v1/revoke` sets, written directly against
the database by whoever administers it, with `revoked_reason = 'admin'`:

```sql
UPDATE installations
   SET revoked_at = now(), revoked_reason = 'admin'
 WHERE installation_id = $1;
```

Why it is a database action and not a route: a route would be one more authenticated surface to
get wrong, and nothing an installation's own token can reach may ever decide this. The reason
matters as much as the revocation — the official desktop client mints a fresh identity and resumes
after a `'self'` revocation (its own "stop sharing" action), and must not after an `'admin'` one.
Every `401`/`409` "revoked" response reports whichever reason is stored, so leaving
`revoked_reason` unset would be reported as `'admin'` (the service never infers `'self'` from
anything but its own `POST /v1/revoke`), which is the safe direction but hides why the revocation
happened. Set it explicitly.

`POST /v1/revoke` cannot undo this: it only writes where `revoked_at IS NULL`, so an
administrative revocation's reason survives a client calling it afterwards.

Lifting a revocation is the same class of manual operation, and the identity cannot re-enroll
under its old id while `revoked_at` is set — `POST /v1/enroll` refuses a revoked id outright, with
its original credential or any other.

## Administrative immediate-erasure

Also not an endpoint, and for the same reason. Forcing erasure of retained (soft-deleted, inside
its 30-day window) or already-purged-but-tombstoned data ahead of schedule, for a genuine privacy
request, is a manual, access-controlled operation against the database. See the change's
`design.md` ("Deletion and retention") for what the ordinary, scheduled path does instead.

It is the purge's own statement, run early, against one conversation — in one transaction, with
the tombstone written first:

```sql
BEGIN;
INSERT INTO deleted_conversations (installation_id, conversation_id) VALUES ($1, $2)
  ON CONFLICT (installation_id, conversation_id) DO NOTHING;
DELETE FROM conversations WHERE installation_id = $1 AND id = $2;
COMMIT;
```

For every conversation of one identity, the same pair over the whole installation:

```sql
BEGIN;
INSERT INTO deleted_conversations (installation_id, conversation_id)
  SELECT installation_id, id FROM conversations WHERE installation_id = $1
  ON CONFLICT (installation_id, conversation_id) DO NOTHING;
DELETE FROM conversations WHERE installation_id = $1;
COMMIT;
```

The tombstone is what makes the erasure hold: without it, the next ingest batch still carrying the
conversation would simply store it again. It is never deleted — that is why it carries no foreign
key to `conversations` and survives the cascade.

Erasing is not revoking. An identity whose data is erased keeps enrolling and sending unless it is
also revoked (above), and a revoked identity keeps whatever it already sent unless it is also
erased. Decide which of the two a request actually asks for.
