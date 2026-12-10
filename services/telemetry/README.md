# `services/telemetry`

The ingestion service for Mini-Me's usage data: a Neon Function (Hono, `pg`, Zod) in front of the
`mini-me-telemetry` Neon Postgres project. It is deployed on its own, independently of the desktop
app's release cycle.

The contract it implements is
`openspec/changes/2026-12-03-usage-data/design/api-contract.md`; the schema is the `migrations/`
directory, which is the executed form of that change's `design/remote-schema.sql`.

## Environment

- `DATABASE_URL` — the pooled endpoint; what the running function uses.
- `DATABASE_URL_UNPOOLED` — the direct endpoint; **required** to run migrations, which hold a
  session-scoped advisory lock that the pooled endpoint cannot keep on one server session.
- `RETENTION_DAYS` — how many days a deleted conversation's data is kept before the purge removes
  it; a positive whole number, 30 unless set. The service refuses to start on any other value.
  It applies to deletes received from then on: each one stores its own purge date.

The two URLs are injected by Neon; `RETENTION_DAYS` is set on the function when the default is
not wanted.

## Commands

```sh
npm run migrate     # apply every pending migration (needs DATABASE_URL_UNPOOLED)
npm run typecheck
npm test            # starts a real Postgres in Docker; Docker must be running
```

## Functions

Two are deployed from this directory (`neon.ts`):

- `telemetry` (`src/index.ts`) — the `/v1` service the API contract describes.
- `maintenance` (`src/maintenance.ts`) — the daily housekeeping a `0 3 * * *` schedule trigger
  invokes. It runs the retention purge and the rate-limit counter sweep, and nothing else. It is
  its own function rather than a path on the service so the `/v1` surface stays exactly what the
  contract names. Both of its steps act only on deadlines that have already passed, so an
  invocation from anywhere else repeats the same no-op and can reach nothing still retained. Once
  a day rather than once an hour because every invocation wakes the database's compute, which
  the free plan bills by the time it is awake, and the retention window is measured in days.

## Deployment

`neon deploy` applies `neon.ts` to one branch: it creates or updates both functions there, arms
the triggers they declare, and prints each function's invocation URL.

```sh
cd services/telemetry
neon deploy --project-id blue-band-19101509 --branch dev --no-env-pull
```

`--no-env-pull` matters: without it the deploy writes the branch's `DATABASE_URL` into a local
`.env` (so does `neon env pull`). Those files are gitignored, but the credential is still on disk
afterwards.

The CLI must be signed in (`neon auth`) as a member of the organization that owns the project;
another account cannot see it at all, and the error says only "not an organization member".

Deploying also arms `maintenance`'s `daily` trigger on that branch: from then on it runs at 03:00
UTC on its own.

A function's slug is part of its invocation URL and fixed for its lifetime, but the branch is in
the hostname too, so every branch deployed to answers at its own address. The `dev` branch
(`br-calm-surf-be2rq5fx`) serves:

- `telemetry` — `https://br-calm-surf-be2rq5fx-telemetry.compute.c-9.us-east-2.aws.neon.tech/`
- `maintenance` — `https://br-calm-surf-be2rq5fx-maintenance.compute.c-9.us-east-2.aws.neon.tech/`

Migrations are not part of a deploy: run `npm run migrate` against the same branch first, with
that branch's `DATABASE_URL_UNPOOLED`.

## Rate limiting

Fixed windows counted in `rate_limit_counters`, not per isolate: a function that scales out would
otherwise multiply every limit by however many isolates happen to be running. `src/rate-limit.ts`
holds the allowances. Three scopes share the table, told apart by `installation_id`: the caller's
own id, a UUID derived from its source address, and the all-zeros sentinel the schema reserves for
the aggregate across every installation. The window length is part of the counter's key, so a
daily and a per-minute window never share a row when their boundaries coincide at midnight.

A source address is the **last** `X-Forwarded-For` entry — the one the proxy in front of the
function appends, being the peer it accepted the connection from. Every entry to its left is
caller-supplied and may be invented, so counting the leftmost would let one source spread itself
over as many counters as it likes. Putting a second trusted hop in front of that proxy would mean
counting one entry further left.

`/v1/enroll` carries no credential, so its per-installation scope is the id the request claims,
counted by the handler once the body is read rather than by the middleware in front of it. It
bounds one installation's enrollment retries however many addresses they arrive from; a caller
inventing a fresh id per request is bounded by the address and aggregate scopes instead.

Per-IP allowances are deliberately far above per-installation ones. A research institute puts
every machine on its campus behind one address, so a per-IP limit tight enough to bound one
abusive client would lock out a whole site; it bounds a single source, and the aggregate scope is
what bounds the service as a whole.

A request over any of its limits is refused with `429` and a `Retry-After` before its handler
runs, so nothing it asked for is partially applied. Counters whose window closed are deleted by
the daily `maintenance` function rather than left to grow.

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
its retention window) or already-purged-but-tombstoned data ahead of schedule, for a genuine privacy
request, is a manual, access-controlled operation against the database. See the change's
`design.md` ("Deletion and retention") for what the ordinary, scheduled path does instead.

It is the purge's own statement, run early, against one conversation — in one transaction, taking
the same advisory lock every ingest transaction takes for that conversation, with the tombstone
written first:

```sql
BEGIN;
SELECT pg_advisory_xact_lock(hashtextextended(lower($1::text) || ':' || lower($2::text), 0));
INSERT INTO deleted_conversations (installation_id, conversation_id) VALUES ($1, $2)
  ON CONFLICT (installation_id, conversation_id) DO NOTHING;
DELETE FROM conversations WHERE installation_id = $1 AND id = $2;
COMMIT;
```

For every conversation of one identity, the same three over the whole installation — one lock per
conversation, in the ascending `id` order ingest also locks in, so the two can never deadlock:

```sql
BEGIN;
SELECT pg_advisory_xact_lock(hashtextextended(lower($1::text) || ':' || c.id::text, 0))
  FROM (SELECT id FROM conversations WHERE installation_id = $1
         ORDER BY id::text COLLATE "C") AS c;
INSERT INTO deleted_conversations (installation_id, conversation_id)
  SELECT installation_id, id FROM conversations WHERE installation_id = $1
  ON CONFLICT (installation_id, conversation_id) DO NOTHING;
DELETE FROM conversations WHERE installation_id = $1;
COMMIT;
```

The lock is what makes the erasure safe against a batch arriving as it runs: without it, an ingest
transaction that read `deleted_conversations` just before the erasure committed would write the
conversation back just after. A UUID is lowercased on the way into the key because that is the
spelling the service folds every id to, and the same text must hash to the same lock; `id::text`
already is lowercase, being a `uuid` column.

The tombstone is what makes the erasure hold afterwards: without it, the next ingest batch still
carrying the conversation would simply store it again. It is never deleted — that is why it
carries no foreign key to `conversations` and survives the cascade.

Erasing is not revoking. An identity whose data is erased keeps enrolling and sending unless it is
also revoked (above), and a revoked identity keeps whatever it already sent unless it is also
erased. Decide which of the two a request actually asks for.
