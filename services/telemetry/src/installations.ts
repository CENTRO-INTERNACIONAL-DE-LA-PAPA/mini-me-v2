import type { Queryable } from "./db.ts";

export type RevocationReason = "self" | "admin";
export type Channel = "production" | "canary" | "dev";

// Field names mirror `installations`' columns so this type can be read against
// `migrations/0001_init.sql` directly. `consent_rev` is a BIGINT, which the driver hands back as
// text; `previous_valid` is not a column but the grace window evaluated on the server's clock.
export type Installation = {
  installation_id: string;
  token_hash: Buffer;
  channel: Channel;
  previous_token_hash: Buffer | null;
  previous_valid: boolean | null;
  revoked_at: Date | null;
  revoked_reason: RevocationReason | null;
  share_metrics: boolean;
  share_history: boolean;
  consent_rev: string;
};

const COLUMNS = `installation_id, token_hash, channel, previous_token_hash,
  previous_token_expires_at > now() AS previous_valid,
  revoked_at, revoked_reason, share_metrics, share_history, consent_rev`;

// The same hash can sit in several rows at once: a current credential and any number of superseded
// ones still inside their grace windows, which the unique index over `token_hash` alone does not
// prevent — `POST /v1/enroll` takes a client-chosen hash, so a hash another installation is
// rotating away from can be claimed as a new installation's current one. A hash that matches more
// than one row names no installation: an ambiguous credential is not a credential, and resolving
// it by precedence or by whichever row Postgres reaches first would hand one installation's
// traffic to another. The second row is fetched only to detect that.
//
// Revocation is left to the caller: `POST /v1/revoke` accepts a credential the other routes refuse.
export async function findByTokenHash(db: Queryable, hash: Buffer): Promise<Installation | null> {
  const { rows } = await db.query<Installation>(
    `SELECT ${COLUMNS} FROM installations
      WHERE token_hash = $1
         OR (previous_token_hash = $1 AND previous_token_expires_at > now())
      LIMIT 2`,
    [hash],
  );
  return rows.length === 1 ? rows[0]! : null;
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
