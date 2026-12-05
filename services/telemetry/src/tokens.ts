import { createHash, timingSafeEqual } from "node:crypto";

export const TOKEN_HASH_BYTES = 32;

// The digest is taken over the token exactly as it travels in `Authorization: Bearer <token>`,
// never over any decoding of it — the client's own `token_hash` has to be computed the same way
// or enrollment and authentication would disagree. The token itself is never stored.
export function hashToken(token: string): Buffer {
  return createHash("sha256").update(token, "utf8").digest();
}

// Which of an installation's two stored hashes the caller actually presented. A write that must
// not land on a credential displaced since the caller authenticated pins itself to this one.
export type Credential = { hash: Buffer; current: boolean };

export function hashesEqual(presented: Buffer, stored: Buffer | null): boolean {
  if (stored === null || presented.length !== stored.length) return false;
  return timingSafeEqual(presented, stored);
}
