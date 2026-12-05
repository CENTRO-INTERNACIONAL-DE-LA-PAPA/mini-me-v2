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
