import { randomUUID } from "node:crypto";
import type { Hono } from "hono";
import { afterAll, beforeAll, expect, test, vi } from "vitest";
import { createApp } from "../src/app.ts";
import { MAX_BODY_BYTES } from "../src/body.ts";
import type { AppEnv } from "../src/context.ts";
import { lockConversation } from "../src/ingest.ts";
import { LIMITS } from "../src/rate-limit.ts";
import { purgeExpired } from "../src/retention.ts";
import { testClient, type Enrolled, type Result } from "./support/client.ts";
import { applyMigrations, startPostgres, type TestPostgres } from "./support/postgres.ts";

let db: TestPostgres;
let app: Hono<AppEnv>;
let post: (path: string, body: Record<string, unknown>, token?: string) => Promise<Result>;
let postRaw: (path: string, body: string, token?: string) => Promise<Result>;
let enroll: () => Promise<Enrolled>;

beforeAll(async () => {
  db = await startPostgres();
  await applyMigrations(db.pool);
  app = createApp(db.pool);
  ({ post, postRaw, enroll } = testClient(app));
});

afterAll(async () => {
  await db?.stop();
});

const AT = new Date("2026-12-05T10:00:00.000Z").toISOString();

type Entry = { operation_id: string } & Record<string, unknown>;
type Batch = Record<string, Entry[]>;

function conversation(id: string, syncRev: number, title?: string): Entry {
  return {
    operation_id: randomUUID(),
    id,
    project_id: randomUUID(),
    created_at: AT,
    last_activity_at: AT,
    sync_rev: syncRev,
    ...(title === undefined ? {} : { title }),
  };
}

function message(conversationId: string, id: string, content?: string): Entry {
  return {
    operation_id: randomUUID(),
    id,
    conversation_id: conversationId,
    author_kind: "mini_me",
    author_id: "mini-me-under-test",
    status: "complete",
    reply_to: null,
    sequence_number: 1,
    created_at: AT,
    ...(content === undefined ? {} : { content }),
  };
}

function responseMetric(conversationId: string, messageId: string): Entry {
  return {
    operation_id: randomUUID(),
    message_id: messageId,
    conversation_id: conversationId,
    latency_ms: 1200,
    active_duration_ms: 1100,
    ttft_ms: 300,
    error_code: null,
    completed_at: AT,
  };
}

function modelCall(conversationId: string, messageId: string): Entry {
  return {
    operation_id: randomUUID(),
    id: randomUUID(),
    conversation_id: conversationId,
    message_id: messageId,
    call_id: randomUUID(),
    run_id: randomUUID(),
    step_id: null,
    trait_id: "answer",
    provider: "anthropic",
    model: "a-model",
    status: "success",
    error_code: null,
    tokens_in: 400,
    tokens_out: 60,
    duration_ms: 900,
    ttft_ms: 250,
    cost_usd: null,
    cost_source: null,
    started_at: AT,
    completed_at: AT,
  };
}

// One of each kind, so every table the ingest handler writes is exercised by one batch.
function wholeReply(conversationId: string, title: string, content: string): Batch {
  const messageId = randomUUID();
  return {
    conversations: [conversation(conversationId, 1, title)],
    messages: [message(conversationId, messageId, content)],
    response_metrics: [responseMetric(conversationId, messageId)],
    model_calls: [modelCall(conversationId, messageId)],
  };
}

function operationIds(batch: Batch): string[] {
  return Object.values(batch)
    .flat()
    .map((entry) => entry.operation_id)
    .sort();
}

type Acknowledged = {
  status: number;
  applied: string[];
  skipped: { operation_id: string; reason: string }[];
};

async function ingest(batch: Batch, token: string): Promise<Acknowledged> {
  const result = await post("/v1/ingest", batch, token);
  return {
    status: result.status,
    applied: ((result.body.applied as string[] | undefined) ?? []).sort(),
    skipped: (result.body.skipped as Acknowledged["skipped"] | undefined) ?? [],
  };
}

// Consent starts off for both tiers, so every installation that is to share anything says so
// first — the server reads its own record, not the request.
async function sharing(metrics = true, history = true): Promise<Enrolled> {
  const enrolled = await enroll();
  expect(
    await post(
      "/v1/consent",
      { share_metrics: metrics, share_history: history, expected_rev: 0 },
      enrolled.token,
    ),
  ).toEqual({ status: 200, body: { consent_rev: 1 } });
  return enrolled;
}

type Counts = {
  conversations: number;
  messages: number;
  response_metrics: number;
  model_calls: number;
};

async function physicalCounts(installationId: string): Promise<Counts> {
  const { rows } = await db.pool.query<Counts>(
    `SELECT (SELECT count(*) FROM conversations WHERE installation_id = $1)::int AS conversations,
            (SELECT count(*) FROM messages WHERE installation_id = $1)::int AS messages,
            (SELECT count(*) FROM response_metrics WHERE installation_id = $1)::int AS response_metrics,
            (SELECT count(*) FROM model_calls WHERE installation_id = $1)::int AS model_calls`,
    [installationId],
  );
  return rows[0]!;
}

// What an ordinary analytical query sees: everything is reached through its conversation, and a
// deleted conversation is excluded.
async function visibleCounts(installationId: string): Promise<Counts> {
  const { rows } = await db.pool.query<Counts>(
    `WITH live AS (
       SELECT id FROM conversations WHERE installation_id = $1 AND deleted_at IS NULL
     )
     SELECT (SELECT count(*) FROM live)::int AS conversations,
            (SELECT count(*) FROM messages m JOIN live ON live.id = m.conversation_id
              WHERE m.installation_id = $1)::int AS messages,
            (SELECT count(*) FROM response_metrics r JOIN live ON live.id = r.conversation_id
              WHERE r.installation_id = $1)::int AS response_metrics,
            (SELECT count(*) FROM model_calls c JOIN live ON live.id = c.conversation_id
              WHERE c.installation_id = $1)::int AS model_calls`,
    [installationId],
  );
  return rows[0]!;
}

async function storedConversation(
  installationId: string,
  id: string,
): Promise<{ sync_rev: string; title: string | null; purge_after: Date | null } | null> {
  const { rows } = await db.pool.query<{ sync_rev: string; title: string | null; purge_after: Date | null }>(
    "SELECT sync_rev, title, purge_after FROM conversations WHERE installation_id = $1 AND id = $2",
    [installationId, id],
  );
  return rows[0] ?? null;
}

async function storedMessage(
  installationId: string,
  id: string,
): Promise<{ conversation_id: string; content: string | null } | null> {
  const { rows } = await db.pool.query<{ conversation_id: string; content: string | null }>(
    "SELECT conversation_id, content FROM messages WHERE installation_id = $1 AND id = $2",
    [installationId, id],
  );
  return rows[0] ?? null;
}

async function tombstoneCount(installationId: string): Promise<number> {
  const { rows } = await db.pool.query<{ count: number }>(
    "SELECT count(*)::int AS count FROM deleted_conversations WHERE installation_id = $1",
    [installationId],
  );
  return rows[0]!.count;
}

test("a resent batch is stored once and acknowledged the same way again", async () => {
  const { installationId, token } = await sharing();
  const batch = wholeReply(randomUUID(), "Potato trial notes", "How did the trial go?");

  const first = await ingest(batch, token);
  expect(first).toEqual({ status: 200, applied: operationIds(batch), skipped: [] });

  // Every operation is acknowledged again, so none of them stays queued. The conversation comes
  // back skipped rather than applied: its `sync_rev` is no longer greater than what is stored, so
  // the second copy of it is a no-op in exactly the way a delayed retry of an older update is.
  const resent = await ingest(batch, token);
  expect([...resent.applied, ...resent.skipped.map((entry) => entry.operation_id)].sort()).toEqual(
    operationIds(batch),
  );
  expect(resent.skipped).toEqual([
    { operation_id: batch.conversations![0]!.operation_id, reason: "stale_sync_rev" },
  ]);

  expect(await physicalCounts(installationId)).toEqual({
    conversations: 1,
    messages: 1,
    response_metrics: 1,
    model_calls: 1,
  });
});

test("a conversation update carrying an older sync_rev is skipped, not applied", async () => {
  const { installationId, token } = await sharing();
  const id = randomUUID();

  const newer = conversation(id, 5, "Newer");
  expect((await ingest({ conversations: [newer] }, token)).applied).toEqual([newer.operation_id]);

  const older = conversation(id, 3, "Older");
  expect(await ingest({ conversations: [older] }, token)).toEqual({
    status: 200,
    applied: [],
    skipped: [{ operation_id: older.operation_id, reason: "stale_sync_rev" }],
  });
  expect(await storedConversation(installationId, id)).toMatchObject({
    sync_rev: "5",
    title: "Newer",
  });
});

test("consent that is off drops the field or the entry and leaves the rest of the batch alone", async () => {
  const metricsOnly = await sharing(true, false);
  const withoutHistory = wholeReply(randomUUID(), "A title", "Some message text");
  expect(await ingest(withoutHistory, metricsOnly.token)).toEqual({
    status: 200,
    applied: operationIds(withoutHistory),
    skipped: [],
  });
  expect(await physicalCounts(metricsOnly.installationId)).toEqual({
    conversations: 1,
    messages: 1,
    response_metrics: 1,
    model_calls: 1,
  });
  const { rows } = await db.pool.query<{ title: string | null; content: string | null }>(
    `SELECT c.title, m.content FROM conversations c
       JOIN messages m ON m.installation_id = c.installation_id AND m.conversation_id = c.id
      WHERE c.installation_id = $1`,
    [metricsOnly.installationId],
  );
  expect(rows[0]).toEqual({ title: null, content: null });

  const historyOnly = await sharing(false, true);
  const withoutMetrics = wholeReply(randomUUID(), "A title", "Some message text");
  const acknowledged = await ingest(withoutMetrics, historyOnly.token);
  expect(acknowledged.status).toBe(200);
  expect(acknowledged.applied).toEqual(
    [...withoutMetrics.conversations!, ...withoutMetrics.messages!]
      .map((entry) => entry.operation_id)
      .sort(),
  );
  expect(acknowledged.skipped.map((entry) => entry.reason)).toEqual([
    "consent_metrics_off",
    "consent_metrics_off",
  ]);
  expect(await physicalCounts(historyOnly.installationId)).toEqual({
    conversations: 1,
    messages: 1,
    response_metrics: 0,
    model_calls: 0,
  });
});

test("a request waits for the conversation's lock, and a concurrent delete and upsert cannot interleave", async () => {
  const { installationId, token } = await sharing();
  const id = randomUUID();
  expect((await ingest({ conversations: [conversation(id, 1, "First")] }, token)).status).toBe(200);

  // Holding the handler's own lock from outside shows it is taken before anything is read or
  // written: the request cannot finish while this transaction holds it.
  const blocker = await db.pool.connect();
  let finished = false;
  const blocked = ingest({ conversations: [conversation(id, 2, "Second")] }, token).then((result) => {
    finished = true;
    return result;
  });
  try {
    await blocker.query("BEGIN");
    await lockConversation(blocker, installationId, id);
    await new Promise((resolve) => setTimeout(resolve, 500));
    expect(finished).toBe(false);
  } finally {
    await blocker.query("COMMIT");
    blocker.release();
  }
  expect((await blocked).status).toBe(200);

  const upsert = ingest({ conversations: [conversation(id, 3, "Third")] }, token);
  const deletion = ingest(
    { deletes: [{ operation_id: randomUUID(), conversation_id: id }] },
    token,
  );
  expect((await upsert).status).toBe(200);
  expect((await deletion).status).toBe(200);

  // Whichever of the two ran first, the conversation ends up deleted: the upsert either landed
  // before the delete or was skipped against its tombstone, never resurrected it.
  expect(await tombstoneCount(installationId)).toBe(1);
  expect(await visibleCounts(installationId)).toMatchObject({ conversations: 0 });
});

test("two batches touching the same conversations in opposite orders do not deadlock", async () => {
  const { token } = await sharing();
  const first = randomUUID();
  const second = randomUUID();

  // Both requests reach the lock at nearly the same moment; several rounds are run because the
  // window in which an unordered pair could deadlock is small, not because one round is unsound.
  for (let round = 1; round <= 10; round += 1) {
    const results = await Promise.all([
      ingest({ conversations: [conversation(first, round), conversation(second, round)] }, token),
      ingest({ conversations: [conversation(second, round), conversation(first, round)] }, token),
    ]);
    expect(results.map((result) => result.status)).toEqual([200, 200]);
  }
});

test("a deleted conversation keeps its data physically, hidden from ordinary queries, until it is purged", async () => {
  const { installationId, token } = await sharing();
  const id = randomUUID();
  expect((await ingest(wholeReply(id, "To delete", "Please delete this"), token)).status).toBe(200);

  const deletion = { operation_id: randomUUID(), conversation_id: id };
  expect(await ingest({ deletes: [deletion] }, token)).toEqual({
    status: 200,
    applied: [deletion.operation_id],
    skipped: [],
  });

  const retained = { conversations: 1, messages: 1, response_metrics: 1, model_calls: 1 };
  expect(await physicalCounts(installationId)).toEqual(retained);
  expect(await visibleCounts(installationId)).toEqual({
    conversations: 0,
    messages: 0,
    response_metrics: 0,
    model_calls: 0,
  });

  // A repeat of the same delete must not push the retention window further out.
  const purgeAfter = (await storedConversation(installationId, id))!.purge_after;
  const again = { operation_id: randomUUID(), conversation_id: id };
  expect((await ingest({ deletes: [again] }, token)).applied).toEqual([again.operation_id]);
  expect((await storedConversation(installationId, id))!.purge_after).toEqual(purgeAfter);

  const beforePurge = conversation(id, 9, "Back again");
  expect((await ingest({ conversations: [beforePurge] }, token)).skipped).toEqual([
    { operation_id: beforePurge.operation_id, reason: "tombstoned" },
  ]);
  expect(await physicalCounts(installationId)).toEqual(retained);

  await db.pool.query(
    `UPDATE conversations SET deleted_at = now() - interval '31 days',
                              purge_after = now() - interval '1 second'
      WHERE installation_id = $1 AND id = $2`,
    [installationId, id],
  );
  expect(await purgeExpired(db.pool)).toBe(1);
  expect(await physicalCounts(installationId)).toEqual({
    conversations: 0,
    messages: 0,
    response_metrics: 0,
    model_calls: 0,
  });
  expect(await tombstoneCount(installationId)).toBe(1);

  const afterPurge = conversation(id, 10, "Back again");
  expect((await ingest({ conversations: [afterPurge] }, token)).skipped).toEqual([
    { operation_id: afterPurge.operation_id, reason: "tombstoned" },
  ]);
  expect(await physicalCounts(installationId)).toEqual({
    conversations: 0,
    messages: 0,
    response_metrics: 0,
    model_calls: 0,
  });
});

test("a conversation named in another case is the same conversation", async () => {
  const { installationId, token } = await sharing();
  const id = randomUUID();
  expect((await ingest({ conversations: [conversation(id, 1, "As stored")] }, token)).status).toBe(
    200,
  );
  const deletion = { operation_id: randomUUID(), conversation_id: id };
  expect((await ingest({ deletes: [deletion] }, token)).applied).toEqual([deletion.operation_id]);

  // Postgres hands every id back in lowercase, so an id spelled any other way must be folded to
  // that same spelling or it would take its own advisory lock and miss its own tombstone.
  const shouted = conversation(id.toUpperCase(), 9, "Back again");
  expect((await ingest({ conversations: [shouted] }, token)).skipped).toEqual([
    { operation_id: shouted.operation_id, reason: "tombstoned" },
  ]);
  expect(await storedConversation(installationId, id)).toMatchObject({ sync_rev: "1" });
});

test("an entity id cannot be written into a conversation it does not belong to", async () => {
  const { installationId, token } = await sharing();
  const deleted = randomUUID();
  const messageId = randomUUID();
  const original = "The message as it was";
  expect(
    (
      await ingest(
        {
          conversations: [conversation(deleted, 1, "Deleted next")],
          messages: [message(deleted, messageId, original)],
        },
        token,
      )
    ).status,
  ).toBe(200);
  const deletion = { operation_id: randomUUID(), conversation_id: deleted };
  expect((await ingest({ deletes: [deletion] }, token)).status).toBe(200);

  // A live conversation, carrying the id of a message retained under the deleted one: the
  // tombstone check sees only the conversation the batch names, so the stored row is what has to
  // refuse this.
  const live = randomUUID();
  const rejected = await post(
    "/v1/ingest",
    {
      conversations: [conversation(live, 1, "Live")],
      messages: [message(live, messageId, "Overwritten")],
    },
    token,
  );
  expect(rejected).toEqual({ status: 422, body: { error: "invalid_batch" } });
  expect(await storedMessage(installationId, messageId)).toEqual({
    conversation_id: deleted,
    content: original,
  });
});

test("a body that declares no size is still refused past the limit", async () => {
  const { installationId, token } = await sharing();

  // `app.request` builds a request carrying no `Content-Length` at all, which is exactly the one
  // the declared-size gate cannot see: the limit has to hold while the body arrives.
  const oversized = JSON.stringify({
    conversations: [conversation(randomUUID(), 1, "p".repeat(MAX_BODY_BYTES))],
  });
  expect(oversized.length).toBeGreaterThan(MAX_BODY_BYTES);
  expect(await postRaw("/v1/ingest", oversized, token)).toEqual({
    status: 413,
    body: { error: "too_large" },
  });
  expect((await physicalCounts(installationId)).conversations).toBe(0);
});

test("a reply is stored when the message it answers is later in the same batch", async () => {
  const { installationId, token } = await sharing();
  const id = randomUUID();
  const answered = randomUUID();
  const batch = {
    conversations: [conversation(id, 1, "Threaded")],
    messages: [
      { ...message(id, randomUUID(), "The reply"), reply_to: answered, sequence_number: 2 },
      message(id, answered, "The question"),
    ],
  };

  expect(await ingest(batch, token)).toEqual({
    status: 200,
    applied: operationIds(batch),
    skipped: [],
  });
  expect((await physicalCounts(installationId)).messages).toBe(2);
});

test("data the schema refuses is a permanent client error, not a server one", async () => {
  const { installationId, token } = await sharing();
  const id = randomUUID();
  const messageId = randomUUID();
  const stored = {
    conversations: [conversation(id, 1, "Kept")],
    messages: [message(id, messageId, "Kept")],
  };
  expect((await ingest(stored, token)).status).toBe(200);

  // Each of these is a batch Postgres rejects for what it contains. A 5xx would be retried for
  // ever by a drainer that can only isolate a 4xx.
  const refused = { status: 422, body: { error: "invalid_batch" } };
  const longerThanItsLatency = {
    ...responseMetric(id, messageId),
    latency_ms: 100,
    active_duration_ms: 101,
  };
  expect(await post("/v1/ingest", { response_metrics: [longerThanItsLatency] }, token)).toEqual(
    refused,
  );

  const positionTaken = message(id, randomUUID(), "Second message at position 1");
  expect(await post("/v1/ingest", { messages: [positionTaken] }, token)).toEqual(refused);

  const answersNothing = {
    ...message(id, randomUUID(), "A reply to no message"),
    reply_to: randomUUID(),
    sequence_number: 2,
  };
  expect(await post("/v1/ingest", { messages: [answersNothing] }, token)).toEqual(refused);

  expect(await physicalCounts(installationId)).toEqual({
    conversations: 1,
    messages: 1,
    response_metrics: 0,
    model_calls: 0,
  });
});

test("a request over its rate limit is refused and nothing in it is stored", async () => {
  const { installationId, token } = await sharing();
  expect((await ingest(wholeReply(randomUUID(), "Counted", "Counted"), token)).status).toBe(200);

  const ceiling = Math.max(...LIMITS.ingest.map((limit) => limit.allowance));
  await db.pool.query("UPDATE rate_limit_counters SET count = $1 WHERE installation_id = $2", [
    ceiling,
    installationId,
  ]);

  const refused = await post("/v1/ingest", wholeReply(randomUUID(), "Refused", "Refused"), token);
  expect(refused).toEqual({ status: 429, body: { error: "rate_limited" } });
  expect(await physicalCounts(installationId)).toEqual({
    conversations: 1,
    messages: 1,
    response_metrics: 1,
    model_calls: 1,
  });
});

test("no log line carries a token, a request body, or a database error's own detail", async () => {
  const { installationId, token } = await sharing();
  const lines: string[] = [];
  const record = (...args: unknown[]) => void lines.push(args.join(" "));
  const log = vi.spyOn(console, "log").mockImplementation(record);
  const error = vi.spyOn(console, "error").mockImplementation(record);

  try {
    const title = "A confidential project title";
    const content = "A confidential message";
    expect((await ingest(wholeReply(randomUUID(), title, content), token)).status).toBe(200);

    const rejected = await postRaw(
      "/v1/ingest",
      JSON.stringify({ conversations: [{ ...conversation(randomUUID(), 1, title), secret: content }] }),
      token,
    );
    expect(rejected.status).toBe(422);

    // A message whose conversation exists nowhere breaks a foreign key, so the driver's own error
    // — which quotes the row that failed — reaches the handler, which answers for it.
    const orphan = await postRaw(
      "/v1/ingest",
      JSON.stringify({ messages: [message(randomUUID(), randomUUID(), content)] }),
      token,
    );
    expect(orphan.status).toBe(422);

    const ceiling = Math.max(...LIMITS.ingest.map((limit) => limit.allowance));
    await db.pool.query("UPDATE rate_limit_counters SET count = $1 WHERE installation_id = $2", [
      ceiling,
      installationId,
    ]);
    expect((await post("/v1/ingest", {}, token)).status).toBe(429);

    const logged = lines.join("\n");
    expect(logged).toContain("POST /v1/ingest 200");
    expect(logged).toContain("POST /v1/ingest 422");
    expect(logged).toContain("POST /v1/ingest 429");
    expect(logged).toContain("SQLSTATE 23503");
    for (const secret of [token, title, content]) {
      expect(logged).not.toContain(secret);
    }
  } finally {
    log.mockRestore();
    error.mockRestore();
  }
});
