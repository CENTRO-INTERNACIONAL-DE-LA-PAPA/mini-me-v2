import type { Pool, PoolClient } from "pg";
import { z } from "zod";
import type { Queryable } from "./db.ts";
import type { Channel } from "./installations.ts";
import { isIntegrityViolation, sqlState } from "./pg-errors.ts";
import { RETENTION_WINDOW } from "./retention.ts";

// A batch is read into memory and applied in one transaction, so its size is bounded twice: by the
// bytes `readBody` refuses to read at all, and by how many operations one transaction may hold.
const MAX_ENTRIES = 500;

// Echoed back in the acknowledgement exactly as it arrived and never used as a key, so it keeps
// whatever spelling the client chose.
const operationId = z.uuid();

// Every other id is folded to the one spelling Postgres stores and hands back, so a conversation
// named in uppercase takes the same advisory lock and meets the same tombstone as its lowercase
// self.
const uuid = z.uuid().toLowerCase();

const timestamp = z.iso.datetime({ offset: true });

// `title` and `content` are `.optional()`, never nullable: a client that may not share them omits
// the field entirely (design/api-contract.md). Every other nullable field is a value that exists
// and is empty — a reply that had no error, an invocation that was not streamed — so it is sent.
// `share_content` is the client's decision for this conversation, taken once when it was created.
const conversationEntry = z
  .object({
    operation_id: operationId,
    id: uuid,
    project_id: uuid,
    created_at: timestamp,
    last_activity_at: timestamp,
    sync_rev: z.int().min(0),
    share_content: z.boolean(),
    title: z.string().optional(),
  })
  .strict();

const messageEntry = z
  .object({
    operation_id: operationId,
    id: uuid,
    conversation_id: uuid,
    author_kind: z.enum(["user", "mini_me", "system"]),
    author_id: z.string(),
    status: z.enum(["complete", "failed", "cancelled"]),
    reply_to: uuid.nullable(),
    sequence_number: z.int().positive(),
    content: z.string().optional(),
    created_at: timestamp,
  })
  .strict();

const responseMetricEntry = z
  .object({
    operation_id: operationId,
    message_id: uuid,
    conversation_id: uuid,
    latency_ms: z.int().min(0),
    active_duration_ms: z.int().min(0),
    ttft_ms: z.int().min(0).nullable(),
    error_code: z.string().nullable(),
    completed_at: timestamp,
  })
  .strict();

// `cost_usd` crosses the wire as a decimal string: the column is NUMERIC(20, 10), and a JSON
// number would round it through a double on the way.
const modelCallEntry = z
  .object({
    operation_id: operationId,
    id: uuid,
    conversation_id: uuid,
    message_id: uuid,
    call_id: uuid,
    run_id: uuid,
    step_id: z.string().nullable(),
    trait_id: z.string().nullable(),
    provider: z.string(),
    model: z.string(),
    status: z.enum(["success", "failed", "cancelled"]),
    error_code: z.string().nullable(),
    tokens_in: z.int().min(0).nullable(),
    tokens_out: z.int().min(0).nullable(),
    duration_ms: z.int().min(0).nullable(),
    ttft_ms: z.int().min(0).nullable(),
    cost_usd: z.string().regex(/^\d+(\.\d+)?$/).nullable(),
    cost_source: z.enum(["reported", "estimated"]).nullable(),
    started_at: timestamp,
    completed_at: timestamp,
  })
  .strict();

const deleteEntry = z.object({ operation_id: operationId, conversation_id: uuid }).strict();

function entries<Schema extends z.ZodType>(schema: Schema) {
  return z.array(schema).max(MAX_ENTRIES).default([]);
}

// An absent array means "none of this kind in this batch", never an error.
export const ingestBody = z
  .object({
    conversations: entries(conversationEntry),
    messages: entries(messageEntry),
    response_metrics: entries(responseMetricEntry),
    model_calls: entries(modelCallEntry),
    deletes: entries(deleteEntry),
  })
  .strict();

export type Batch = z.output<typeof ingestBody>;

// Both are safe no-ops the client dequeues exactly like an applied operation; neither is a failure.
type SkipReason = "tombstoned" | "stale_sync_rev";

export type Acknowledgement = {
  applied: string[];
  skipped: { operation_id: string; reason: SkipReason }[];
};

// A batch the stored data refuses for what it contains. It is a permanent client error — the next
// attempt at the same bytes is as wrong as this one — so the route answers it with a `422` the
// drainer can isolate operation by operation, never a retryable `5xx`.
export class InvalidBatch extends Error {}

// A stored row with this id sits under another conversation, so the entry names a parent it does
// not have: an entity never moves between conversations, and writing it here would reach data the
// incoming `conversation_id` says nothing about — a conversation already deleted, for instance.
function wrongConversation(): InvalidBatch {
  return new InvalidBatch("an entry names a conversation its stored row does not belong to");
}

// Keyed on the pair, not on a row, so it is held whether or not the conversation exists yet. Two
// requests touching the same conversation are serialized by this lock for the whole of the
// transaction that takes it.
export async function lockConversation(
  db: Queryable,
  installationId: string,
  conversationId: string,
): Promise<void> {
  await db.query("SELECT pg_advisory_xact_lock(hashtextextended($1::text || ':' || $2::text, 0))", [
    installationId,
    conversationId,
  ]);
}

// Every conversation the batch touches, in one order that does not depend on how the batch happens
// to be arranged. Two concurrent batches sharing conversations take their locks in the same order,
// so neither can end up holding one the other is waiting for.
function lockOrder(batch: Batch): string[] {
  const ids = new Set<string>();
  for (const entry of batch.conversations) ids.add(entry.id);
  for (const entry of batch.messages) ids.add(entry.conversation_id);
  for (const entry of batch.response_metrics) ids.add(entry.conversation_id);
  for (const entry of batch.model_calls) ids.add(entry.conversation_id);
  for (const entry of batch.deletes) ids.add(entry.conversation_id);
  return [...ids].sort();
}

// Which of these conversations share their text, as stored — never as the request claims. Read
// after the batch's own conversation upserts, so a conversation this batch creates is covered.
async function sharingContent(
  client: PoolClient,
  installationId: string,
  conversationIds: string[],
): Promise<Set<string>> {
  const { rows } = await client.query<{ id: string }>(
    `SELECT id FROM conversations
      WHERE installation_id = $1 AND id = ANY($2::uuid[]) AND share_content`,
    [installationId, conversationIds],
  );
  return new Set(rows.map((row) => row.id));
}

async function tombstones(
  client: PoolClient,
  installationId: string,
  conversationIds: string[],
): Promise<Set<string>> {
  const { rows } = await client.query<{ conversation_id: string }>(
    `SELECT conversation_id FROM deleted_conversations
      WHERE installation_id = $1 AND conversation_id = ANY($2::uuid[])`,
    [installationId, conversationIds],
  );
  return new Set(rows.map((row) => row.conversation_id));
}

// A soft delete: the tombstone is permanent, while the conversation and everything under it stay
// physically present until the purge. The `deleted_at IS NULL` guard is what keeps a repeated
// delete from pushing the retention window further out each time one arrives.
async function softDelete(
  client: PoolClient,
  installationId: string,
  conversationId: string,
): Promise<void> {
  await client.query(
    `INSERT INTO deleted_conversations (installation_id, conversation_id) VALUES ($1, $2)
       ON CONFLICT (installation_id, conversation_id) DO NOTHING`,
    [installationId, conversationId],
  );
  await client.query(
    `UPDATE conversations SET deleted_at = now(), purge_after = now() + $3::interval
      WHERE installation_id = $1 AND id = $2 AND deleted_at IS NULL`,
    [installationId, conversationId, RETENTION_WINDOW],
  );
}

// Matching no row means the stored `sync_rev` is at least the incoming one: the update is a
// delayed retry of something already superseded, including a title-only change that arrived late.
// `share_content` is written once and never updated: the first value the service saw stands, and
// a title is stored only while it is true. A later upsert without a title leaves whatever is
// stored alone rather than erasing it.
async function upsertConversation(
  client: PoolClient,
  installationId: string,
  channel: Channel,
  entry: Batch["conversations"][number],
): Promise<boolean> {
  const { rowCount } = await client.query(
    `INSERT INTO conversations
       (installation_id, id, project_id, channel, created_at, last_activity_at, sync_rev,
        share_content, title)
     VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)
     ON CONFLICT (installation_id, id) DO UPDATE
        SET project_id = EXCLUDED.project_id,
            created_at = EXCLUDED.created_at,
            last_activity_at = EXCLUDED.last_activity_at,
            sync_rev = EXCLUDED.sync_rev,
            title = CASE WHEN conversations.share_content
                         THEN COALESCE(EXCLUDED.title, conversations.title)
                         ELSE NULL END
      WHERE EXCLUDED.sync_rev > conversations.sync_rev`,
    [
      installationId,
      entry.id,
      entry.project_id,
      channel,
      entry.created_at,
      entry.last_activity_at,
      entry.sync_rev,
      entry.share_content,
      entry.share_content ? (entry.title ?? null) : null,
    ],
  );
  return rowCount === 1;
}

// False when a message with this id is stored under another conversation: the `ON CONFLICT` guard
// is what keeps the update from reaching a conversation the entry never named. `shared` is the
// conversation's stored `share_content`, which alone decides whether `content` is kept.
async function upsertMessage(
  client: PoolClient,
  installationId: string,
  channel: Channel,
  shared: boolean,
  entry: Batch["messages"][number],
): Promise<boolean> {
  const { rowCount } = await client.query(
    `INSERT INTO messages
       (installation_id, id, channel, conversation_id, author_kind, author_id, status, reply_to,
        sequence_number, content, created_at)
     VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11)
     ON CONFLICT (installation_id, id) DO UPDATE
        SET status = EXCLUDED.status,
            content = COALESCE(EXCLUDED.content, messages.content)
      WHERE messages.conversation_id = EXCLUDED.conversation_id`,
    [
      installationId,
      entry.id,
      channel,
      entry.conversation_id,
      entry.author_kind,
      entry.author_id,
      entry.status,
      entry.reply_to,
      entry.sequence_number,
      shared ? (entry.content ?? null) : null,
      entry.created_at,
    ],
  );
  return rowCount === 1;
}

// False for a metric already stored under another conversation, for the same reason as a message.
async function upsertResponseMetric(
  client: PoolClient,
  installationId: string,
  channel: Channel,
  entry: Batch["response_metrics"][number],
): Promise<boolean> {
  const { rowCount } = await client.query(
    `INSERT INTO response_metrics
       (installation_id, message_id, channel, conversation_id, latency_ms, active_duration_ms,
        ttft_ms, error_code, completed_at)
     VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)
     ON CONFLICT (installation_id, message_id) DO UPDATE
        SET latency_ms = EXCLUDED.latency_ms,
            active_duration_ms = EXCLUDED.active_duration_ms,
            ttft_ms = EXCLUDED.ttft_ms,
            error_code = EXCLUDED.error_code,
            completed_at = EXCLUDED.completed_at
      WHERE response_metrics.conversation_id = EXCLUDED.conversation_id`,
    [
      installationId,
      entry.message_id,
      channel,
      entry.conversation_id,
      entry.latency_ms,
      entry.active_duration_ms,
      entry.ttft_ms,
      entry.error_code,
      entry.completed_at,
    ],
  );
  return rowCount === 1;
}

// False for a call already stored under another conversation, for the same reason as a message.
async function upsertModelCall(
  client: PoolClient,
  installationId: string,
  channel: Channel,
  entry: Batch["model_calls"][number],
): Promise<boolean> {
  const { rowCount } = await client.query(
    `INSERT INTO model_calls
       (installation_id, id, channel, conversation_id, message_id, call_id, run_id, step_id,
        trait_id, provider, model, status, error_code, tokens_in, tokens_out, duration_ms,
        ttft_ms, cost_usd, cost_source, started_at, completed_at)
     VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16, $17, $18,
             $19, $20, $21)
     ON CONFLICT (installation_id, id) DO UPDATE
        SET status = EXCLUDED.status,
            error_code = EXCLUDED.error_code,
            tokens_in = EXCLUDED.tokens_in,
            tokens_out = EXCLUDED.tokens_out,
            duration_ms = EXCLUDED.duration_ms,
            ttft_ms = EXCLUDED.ttft_ms,
            cost_usd = EXCLUDED.cost_usd,
            cost_source = EXCLUDED.cost_source,
            completed_at = EXCLUDED.completed_at
      WHERE model_calls.conversation_id = EXCLUDED.conversation_id`,
    [
      installationId,
      entry.id,
      channel,
      entry.conversation_id,
      entry.message_id,
      entry.call_id,
      entry.run_id,
      entry.step_id,
      entry.trait_id,
      entry.provider,
      entry.model,
      entry.status,
      entry.error_code,
      entry.tokens_in,
      entry.tokens_out,
      entry.duration_ms,
      entry.ttft_ms,
      entry.cost_usd,
      entry.cost_source,
      entry.started_at,
      entry.completed_at,
    ],
  );
  return rowCount === 1;
}

// A reply's `reply_to` foreign key is satisfied by a message this same batch supplies, so every
// parent is written before the children naming it, however the batch happens to be arranged. A
// cycle keeps its input order: the foreign key is what refuses it.
function parentsFirst(entries: Batch["messages"]): Batch["messages"] {
  const byId = new Map<string, Batch["messages"]>();
  for (const entry of entries) {
    const sameId = byId.get(entry.id);
    if (sameId === undefined) byId.set(entry.id, [entry]);
    else sameId.push(entry);
  }

  const ordered: Batch["messages"] = [];
  const placed = new Set<string>();
  const placing = new Set<string>();
  const place = (id: string): void => {
    if (placed.has(id) || placing.has(id)) return;
    placing.add(id);
    const sameId = byId.get(id) ?? [];
    for (const entry of sameId) {
      if (entry.reply_to !== null) place(entry.reply_to);
    }
    placing.delete(id);
    placed.add(id);
    ordered.push(...sameId);
  };

  for (const entry of entries) place(entry.id);
  return ordered;
}

// Deletes first, then parents before children: a child's composite foreign key would otherwise
// fail against a parent row this same batch has not written yet.
async function applyEntries(
  client: PoolClient,
  installationId: string,
  channel: Channel,
  batch: Batch,
): Promise<Acknowledgement> {
  const conversationIds = lockOrder(batch);
  for (const conversationId of conversationIds) {
    await lockConversation(client, installationId, conversationId);
  }

  const deleted = await tombstones(client, installationId, conversationIds);
  const ack: Acknowledgement = { applied: [], skipped: [] };
  const skip = (id: string, reason: SkipReason) => ack.skipped.push({ operation_id: id, reason });

  for (const entry of batch.deletes) {
    await softDelete(client, installationId, entry.conversation_id);
    deleted.add(entry.conversation_id);
    ack.applied.push(entry.operation_id);
  }

  for (const entry of batch.conversations) {
    if (deleted.has(entry.id)) skip(entry.operation_id, "tombstoned");
    else if (await upsertConversation(client, installationId, channel, entry)) {
      ack.applied.push(entry.operation_id);
    } else skip(entry.operation_id, "stale_sync_rev");
  }

  const shared = await sharingContent(client, installationId, conversationIds);
  for (const entry of parentsFirst(batch.messages)) {
    if (deleted.has(entry.conversation_id)) skip(entry.operation_id, "tombstoned");
    else {
      const stored = await upsertMessage(
        client,
        installationId,
        channel,
        shared.has(entry.conversation_id),
        entry,
      );
      if (!stored) throw wrongConversation();
      ack.applied.push(entry.operation_id);
    }
  }

  for (const entry of batch.response_metrics) {
    if (deleted.has(entry.conversation_id)) skip(entry.operation_id, "tombstoned");
    else {
      if (!(await upsertResponseMetric(client, installationId, channel, entry))) {
        throw wrongConversation();
      }
      ack.applied.push(entry.operation_id);
    }
  }

  for (const entry of batch.model_calls) {
    if (deleted.has(entry.conversation_id)) skip(entry.operation_id, "tombstoned");
    else {
      if (!(await upsertModelCall(client, installationId, channel, entry))) {
        throw wrongConversation();
      }
      ack.applied.push(entry.operation_id);
    }
  }

  return ack;
}

// One transaction for the whole batch; the acknowledgement it returns is only ever sent after the
// commit it describes. `channel` is the authenticated installation's: the request never carries
// it, and every analytical row needs it.
export async function applyBatch(
  pool: Pool,
  installationId: string,
  channel: Channel,
  batch: Batch,
): Promise<Acknowledgement> {
  const client = await pool.connect();
  try {
    await client.query("BEGIN");
    try {
      const ack = await applyEntries(client, installationId, channel, batch);
      await client.query("COMMIT");
      return ack;
    } catch (error) {
      await client.query("ROLLBACK");
      if (!isIntegrityViolation(error)) throw error;
      // A constraint the batch's own values break — a parent that exists nowhere, a duplicate
      // sequence number, a duration longer than the latency containing it. Only the SQLSTATE is
      // carried out of here: a driver error's message and detail quote the values that failed.
      throw new InvalidBatch(`a constraint refused the batch, SQLSTATE ${sqlState(error)}`);
    }
  } finally {
    client.release();
  }
}
