import { Hono } from "hono";
import { z } from "zod";
import { authenticate } from "../auth.ts";
import { readBody } from "../body.ts";
import type { AppEnv } from "../context.ts";
import { consentRev, findById, revocationReason } from "../installations.ts";
import { isUniqueViolation } from "../pg-errors.ts";
import { rateLimit } from "../rate-limit.ts";
import { TOKEN_HASH_BYTES, hashesEqual } from "../tokens.ts";

// How long the superseded token keeps authenticating after a rotation, so a client that never
// saw the response to its rotate call can still reach the service with either token.
const TOKEN_GRACE_WINDOW = "5 minutes";

const tokenHash = z
  .base64url()
  .transform((value) => Buffer.from(value, "base64url"))
  .refine((hash) => hash.length === TOKEN_HASH_BYTES);

const enrollBody = z
  .object({
    installation_id: z.uuid(),
    channel: z.enum(["production", "canary", "dev"]),
    token_hash: tokenHash,
  })
  .strict();

const rotateBody = z.object({ new_token_hash: tokenHash }).strict();

const consentBody = z
  .object({ share_metrics: z.boolean(), share_history: z.boolean(), expected_rev: z.int().min(0) })
  .strict();

const revokeBody = z.object({}).strict();

export const identityRoutes = new Hono<AppEnv>();

identityRoutes.post("/enroll", rateLimit("enroll"), async (c) => {
  const body = await readBody(c, enrollBody);
  const db = c.get("db");

  try {
    const inserted = await db.query(
      `INSERT INTO installations (installation_id, token_hash, channel) VALUES ($1, $2, $3)
         ON CONFLICT (installation_id) DO NOTHING`,
      [body.installation_id, body.token_hash, body.channel],
    );
    if (inserted.rowCount === 1) return c.json({}, 201);
  } catch (error) {
    // The unique index over `token_hash` rejects a credential already issued to a different
    // identity, which keeps one token bound to exactly one installation.
    if (isUniqueViolation(error)) return c.json({ error: "already_enrolled" }, 409);
    throw error;
  }

  const existing = await findById(db, body.installation_id);
  if (existing === null) throw new Error("installation row absent after an insert conflict");

  // Checked before the credential matches: a revoked identity is never re-enrollable under its
  // own id, not even by the holder of its original token.
  if (existing.revoked_at !== null) {
    return c.json({ error: "revoked", reason: revocationReason(existing) }, 409);
  }
  if (!hashesEqual(body.token_hash, existing.token_hash)) {
    return c.json({ error: "already_enrolled" }, 409);
  }
  return c.json({}, 200);
});

identityRoutes.post("/rotate", authenticate(), async (c) => {
  const body = await readBody(c, rotateBody);

  // Every SET expression reads the row as it was, so one statement moves the current hash into
  // the grace slot. Matching no row means either that the stored hash is already the requested one
  // — this rotation committed on an earlier attempt whose response the client lost, and repeating
  // it would restart the grace window around a token that is no longer in play — or that the
  // credential this caller authenticated with has since been displaced by a concurrent rotation,
  // which only this statement can see: authentication read the row before that rotation committed.
  // Either way the answer is the same no-op 200, and the record is left as the rotation that won
  // made it.
  const credential = c.get("credential");
  try {
    await c.get("db").query(
      `UPDATE installations
          SET previous_token_hash = token_hash,
              previous_token_expires_at = now() + $2::interval,
              token_hash = $3
        WHERE installation_id = $1 AND token_hash <> $3
          AND CASE WHEN $5::boolean THEN token_hash = $4
                   ELSE previous_token_hash = $4 AND previous_token_expires_at > now() END`,
      [
        c.get("installation").installation_id,
        TOKEN_GRACE_WINDOW,
        body.new_token_hash,
        credential.hash,
        credential.current,
      ],
    );
  } catch (error) {
    // Another installation already holds this hash as its credential, so the caller has to pick a
    // different token: its request, not the service, is what cannot be satisfied.
    if (isUniqueViolation(error)) return c.json({ error: "token_in_use" }, 409);
    throw error;
  }
  return c.json({});
});

identityRoutes.post("/consent", authenticate(), async (c) => {
  const body = await readBody(c, consentBody);
  const db = c.get("db");
  const installation = c.get("installation");

  const applied = await db.query<{ consent_rev: string }>(
    `UPDATE installations
        SET share_metrics = $2, share_history = $3, consent_rev = consent_rev + 1
      WHERE installation_id = $1 AND consent_rev = $4
      RETURNING consent_rev`,
    [installation.installation_id, body.share_metrics, body.share_history, body.expected_rev],
  );
  const updated = applied.rows[0];
  if (updated !== undefined) return c.json({ consent_rev: Number(updated.consent_rev) });

  // The caller's revision is stale, so it is told what the record actually says rather than
  // being left to guess whether its own update or someone else's is the one that stands.
  const current = (await findById(db, installation.installation_id)) ?? installation;
  return c.json(
    {
      current_rev: consentRev(current),
      share_metrics: current.share_metrics,
      share_history: current.share_history,
    },
    409,
  );
});

identityRoutes.post("/revoke", authenticate({ allowRevoked: true }), async (c) => {
  await readBody(c, revokeBody);

  // Guarded on `revoked_at IS NULL`: an installation revoked administratively keeps that reason,
  // since overwriting it with 'self' would tell the official client it may enroll afresh.
  await c.get("db").query(
    `UPDATE installations SET revoked_at = now(), revoked_reason = 'self'
      WHERE installation_id = $1 AND revoked_at IS NULL`,
    [c.get("installation").installation_id],
  );
  return c.json({});
});
