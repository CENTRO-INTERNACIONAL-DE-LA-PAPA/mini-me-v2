import { createMiddleware } from "hono/factory";
import type { AppEnv } from "./context.ts";
import { findByTokenHash, revocationReason, type Installation } from "./installations.ts";
import { hashToken, hashesEqual, type Credential } from "./tokens.ts";

const BEARER = /^Bearer (\S+)$/;

function presentedToken(header: string | undefined): string | null {
  return header?.match(BEARER)?.[1] ?? null;
}

// Which credential was presented is decided here, in constant time, rather than inferred from the
// row having come back at all; `previous_valid` is read from the same statement as the row, so
// both halves of the decision are against one clock.
function presentedCredential(installation: Installation, presented: Buffer): Credential | null {
  if (hashesEqual(presented, installation.token_hash)) return { hash: presented, current: true };
  if (installation.previous_valid === true && hashesEqual(presented, installation.previous_token_hash)) {
    return { hash: presented, current: false };
  }
  return null;
}

// Resolves the caller from the bearer token alone; no request carries a client-asserted
// installation id. `allowRevoked` is for `POST /v1/revoke`, whose contract is to answer a
// retry against an already-revoked installation with a no-op 200 rather than report the
// revocation back.
export function authenticate(options: { allowRevoked?: boolean } = {}) {
  return createMiddleware<AppEnv>(async (c, next) => {
    const token = presentedToken(c.req.header("authorization"));
    if (token === null) return c.json({ error: "unauthenticated" }, 401);

    const presented = hashToken(token);
    const installation = await findByTokenHash(c.get("db"), presented);
    const credential = installation === null ? null : presentedCredential(installation, presented);
    if (installation === null || credential === null) {
      return c.json({ error: "unauthenticated" }, 401);
    }
    if (installation.revoked_at !== null && options.allowRevoked !== true) {
      return c.json({ error: "revoked", reason: revocationReason(installation) }, 401);
    }

    c.set("installation", installation);
    c.set("credential", credential);
    await next();
  });
}
