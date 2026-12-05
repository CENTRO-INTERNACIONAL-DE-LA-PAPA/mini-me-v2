import { randomUUID } from "node:crypto";
import type { Hono } from "hono";
import { afterAll, beforeAll, expect, test } from "vitest";
import { createApp } from "../src/app.ts";
import type { AppEnv } from "../src/context.ts";
import { hashOf, newToken, testClient, type Result } from "./support/client.ts";
import { applyMigrations, startPostgres, type TestPostgres } from "./support/postgres.ts";

let db: TestPostgres;
let app: Hono<AppEnv>;
let post: (path: string, body: Record<string, unknown>, token?: string) => Promise<Result>;
let postRaw: (path: string, body: string, token?: string) => Promise<Result>;
let enroll: () => Promise<{ installationId: string; token: string }>;

beforeAll(async () => {
  db = await startPostgres();
  await applyMigrations(db.pool);
  app = createApp(db.pool);
  ({ post, postRaw, enroll } = testClient(app));
});

afterAll(async () => {
  await db?.stop();
});

function reEnroll(installationId: string, token: string): Promise<Result> {
  return post("/v1/enroll", {
    installation_id: installationId,
    channel: "dev",
    token_hash: hashOf(token),
  });
}

// Whether a token authenticates is all this asks. A consent update naming a revision the record
// does not hold is refused before anything is written, so asking leaves the record exactly as it
// was — unlike a rotation, which would answer the question by changing the answer.
const AUTHENTICATED = 409;
const UNAUTHENTICATED = 401;
const NO_SUCH_REVISION = 9_999;

async function authenticating(token: string): Promise<number> {
  const probe = { share_metrics: false, share_history: false, expected_rev: NO_SUCH_REVISION };
  return (await post("/v1/consent", probe, token)).status;
}

// Administrative revocation is not an endpoint: it is this statement, run by whoever administers
// the database (see README.md).
async function revokeAsAdmin(installationId: string): Promise<void> {
  await db.pool.query(
    "UPDATE installations SET revoked_at = now(), revoked_reason = 'admin' WHERE installation_id = $1",
    [installationId],
  );
}

async function revocation(installationId: string): Promise<{ revoked_at: Date; revoked_reason: string }> {
  const { rows } = await db.pool.query<{ revoked_at: Date; revoked_reason: string }>(
    "SELECT revoked_at, revoked_reason FROM installations WHERE installation_id = $1",
    [installationId],
  );
  return rows[0]!;
}

async function consentRevisions(...installationIds: string[]): Promise<Record<string, number>> {
  const { rows } = await db.pool.query<{ installation_id: string; consent_rev: string }>(
    "SELECT installation_id, consent_rev FROM installations WHERE installation_id = ANY($1)",
    [installationIds],
  );
  return Object.fromEntries(rows.map((row) => [row.installation_id, Number(row.consent_rev)]));
}

async function storedTokens(installationId: string): Promise<{ current: string; previous: string | null }> {
  const { rows } = await db.pool.query<{ token_hash: Buffer; previous_token_hash: Buffer | null }>(
    "SELECT token_hash, previous_token_hash FROM installations WHERE installation_id = $1",
    [installationId],
  );
  const row = rows[0]!;
  return {
    current: row.token_hash.toString("base64url"),
    previous: row.previous_token_hash?.toString("base64url") ?? null,
  };
}

test("re-enrolling repeats the first credential or is refused, and never replaces it", async () => {
  const { installationId, token } = await enroll();

  expect(await reEnroll(installationId, token)).toEqual({ status: 200, body: {} });

  const replacement = newToken();
  expect(await reEnroll(installationId, replacement)).toEqual({
    status: 409,
    body: { error: "already_enrolled" },
  });

  expect(await authenticating(token)).toBe(AUTHENTICATED);
  expect(await authenticating(replacement)).toBe(UNAUTHENTICATED);
});

test("a revoked identity cannot be re-enrolled under its old id, and the refusal says how it was revoked", async () => {
  const mine = await enroll();
  await post("/v1/revoke", {}, mine.token);
  expect(await reEnroll(mine.installationId, mine.token)).toEqual({
    status: 409,
    body: { error: "revoked", reason: "self" },
  });

  const theirs = await enroll();
  await revokeAsAdmin(theirs.installationId);
  expect(await reEnroll(theirs.installationId, theirs.token)).toEqual({
    status: 409,
    body: { error: "revoked", reason: "admin" },
  });
});

test("either token authenticates during the rotation grace window, and only the new one after it", async () => {
  const { installationId, token } = await enroll();
  const rotated = newToken();

  expect(await post("/v1/rotate", { new_token_hash: hashOf(rotated) }, token)).toEqual({
    status: 200,
    body: {},
  });
  expect(await authenticating(rotated)).toBe(AUTHENTICATED);
  expect(await authenticating(token)).toBe(AUTHENTICATED);

  // A client that never saw the response above retries the same rotation under the token it still
  // believes in; the record must not chain a second window around a token already superseded.
  expect(await post("/v1/rotate", { new_token_hash: hashOf(rotated) }, token)).toEqual({
    status: 200,
    body: {},
  });
  expect(await storedTokens(installationId)).toEqual({
    current: hashOf(rotated),
    previous: hashOf(token),
  });

  await db.pool.query(
    "UPDATE installations SET previous_token_expires_at = now() - interval '1 second' WHERE installation_id = $1",
    [installationId],
  );
  expect(await authenticating(token)).toBe(UNAUTHENTICATED);
  expect(await authenticating(rotated)).toBe(AUTHENTICATED);
});

test("a hash two installations both match authenticates as neither", async () => {
  const rotating = await enroll();
  await post("/v1/rotate", { new_token_hash: hashOf(newToken()) }, rotating.token);

  // Nothing stops the superseded hash from being enrolled as another installation's credential:
  // the unique index covers current hashes only. Both rows now match that one bearer token.
  const holder = { installationId: randomUUID(), token: rotating.token };
  expect(
    await post("/v1/enroll", {
      installation_id: holder.installationId,
      channel: "dev",
      token_hash: hashOf(holder.token),
    }),
  ).toEqual({ status: 201, body: {} });

  const consent = { share_metrics: true, share_history: false, expected_rev: 0 };
  expect(await post("/v1/consent", consent, holder.token)).toEqual({
    status: 401,
    body: { error: "unauthenticated" },
  });
  expect(await consentRevisions(holder.installationId, rotating.installationId)).toEqual({
    [holder.installationId]: 0,
    [rotating.installationId]: 0,
  });

  // With the grace window closed only one row matches, and the hash is the holder's alone again.
  await db.pool.query(
    "UPDATE installations SET previous_token_expires_at = now() - interval '1 second' WHERE installation_id = $1",
    [rotating.installationId],
  );
  expect(await post("/v1/consent", consent, holder.token)).toEqual({
    status: 200,
    body: { consent_rev: 1 },
  });
});

test("rotating into a credential another installation holds is refused, not a server error", async () => {
  const held = await enroll();
  const rotating = await enroll();

  expect(await post("/v1/rotate", { new_token_hash: hashOf(held.token) }, rotating.token)).toEqual({
    status: 409,
    body: { error: "token_in_use" },
  });
});

test("a stale consent revision is refused and answered with the state that stands", async () => {
  const { token } = await enroll();

  expect(
    await post("/v1/consent", { share_metrics: true, share_history: false, expected_rev: 0 }, token),
  ).toEqual({ status: 200, body: { consent_rev: 1 } });

  expect(
    await post("/v1/consent", { share_metrics: false, share_history: true, expected_rev: 0 }, token),
  ).toEqual({ status: 409, body: { current_rev: 1, share_metrics: true, share_history: false } });

  // The refused call left the revision alone, so the retry it prompts is the one that applies.
  expect(
    await post("/v1/consent", { share_metrics: false, share_history: true, expected_rev: 1 }, token),
  ).toEqual({ status: 200, body: { consent_rev: 2 } });
});

test("self-revocation is idempotent and never replaces an administrative revocation", async () => {
  const mine = await enroll();
  expect(await post("/v1/revoke", {}, mine.token)).toEqual({ status: 200, body: {} });
  const own = await revocation(mine.installationId);
  expect(own.revoked_reason).toBe("self");

  expect(await post("/v1/revoke", {}, mine.token)).toEqual({ status: 200, body: {} });
  expect(await revocation(mine.installationId)).toEqual(own);

  const theirs = await enroll();
  await revokeAsAdmin(theirs.installationId);
  const administrative = await revocation(theirs.installationId);
  expect(await post("/v1/revoke", {}, theirs.token)).toEqual({ status: 200, body: {} });
  expect(await revocation(theirs.installationId)).toEqual(administrative);

  // Revoking takes no fields, but a body that is present and not JSON is a malformed request, not
  // an absent one: whitespace must not be read as the empty object that would revoke.
  const untouched = await enroll();
  expect(await postRaw("/v1/revoke", "   ", untouched.token)).toEqual({
    status: 422,
    body: { error: "invalid_body" },
  });
  expect((await revocation(untouched.installationId)).revoked_at).toBeNull();
});

test("an authenticated call from a revoked installation reports the reason that is stored", async () => {
  const mine = await enroll();
  await post("/v1/revoke", {}, mine.token);
  const theirs = await enroll();
  await revokeAsAdmin(theirs.installationId);

  for (const [reason, revoked] of [
    ["self", mine],
    ["admin", theirs],
  ] as const) {
    expect(await post("/v1/rotate", { new_token_hash: hashOf(newToken()) }, revoked.token)).toEqual({
      status: 401,
      body: { error: "revoked", reason },
    });
    expect(
      await post(
        "/v1/consent",
        { share_metrics: true, share_history: false, expected_rev: 0 },
        revoked.token,
      ),
    ).toEqual({ status: 401, body: { error: "revoked", reason } });
  }
});
