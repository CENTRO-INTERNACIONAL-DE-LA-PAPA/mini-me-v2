import type { ClientBase, Pool } from "pg";

export type RevocationReason = "self" | "admin";

type Queryable = Pool | ClientBase;

// Field names mirror `installations`' columns so this type can be read against
// `migrations/0001_init.sql` directly. `consent_rev` is a BIGINT, which the driver hands back as
// text; `previous_valid` is not a column but the grace window evaluated on the server's clock.
export type Installation = {
  installation_id: string;
  token_hash: Buffer;
  previous_token_hash: Buffer | null;
  previous_valid: boolean | null;
  revoked_at: Date | null;
  revoked_reason: RevocationReason | null;
  share_metrics: boolean;
  share_history: boolean;
  consent_rev: string;
};

const COLUMNS = `installation_id, token_hash, previous_token_hash,
  previous_token_expires_at > now() AS previous_valid,
  revoked_at, revoked_reason, share_metrics, share_history, consent_rev`;

// The same hash can sit in two rows at once: one installation's current credential and another's
// superseded one, which the unique index over `token_hash` alone does not prevent. The current
// holder always wins — it is the only one the hash still belongs to — and the superseded holder
// only ever matches while its grace window is open, so neither row's existence can make the other
// unreachable. That unique index makes the winning row singular, so the ordering decides it
// outright rather than leaving it to whichever row Postgres reaches first.
//
// Revocation is left to the caller: `POST /v1/revoke` accepts a credential the other routes refuse.
export async function findByTokenHash(db: Queryable, hash: Buffer): Promise<Installation | null> {
  const { rows } = await db.query<Installation>(
    `SELECT ${COLUMNS} FROM installations
      WHERE token_hash = $1
         OR (previous_token_hash = $1 AND previous_token_expires_at > now())
      ORDER BY (token_hash = $1) DESC
      LIMIT 1`,
    [hash],
  );
  return rows[0] ?? null;
}

export async function findById(db: Queryable, installationId: string): Promise<Installation | null> {
  const { rows } = await db.query<Installation>(
    `SELECT ${COLUMNS} FROM installations WHERE installation_id = $1`,
    [installationId],
  );
  return rows[0] ?? null;
}

// Only `POST /v1/revoke` ever writes 'self'; a revocation that reached the database any other way
// is administrative. Reporting an unrecorded reason as 'self' would invite the official client to
// mint a fresh identity and resume, which is exactly what an administrative revocation stops.
export function revocationReason(installation: Installation): RevocationReason {
  return installation.revoked_reason === "self" ? "self" : "admin";
}

export function consentRev(installation: Installation): number {
  return Number(installation.consent_rev);
}
