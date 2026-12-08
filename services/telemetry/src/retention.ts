import type { Queryable } from "./db.ts";
import { retentionDays } from "./env.ts";

// How long a soft-deleted conversation's data is kept before the purge removes it, as a Postgres
// interval. Read once when the service starts; it only affects deletes from then on, since each
// one stores its own `purge_after`.
export const RETENTION_WINDOW = `${retentionDays()} days`;

// The only hard delete in normal operation, and the only caller of the schema's `ON DELETE
// CASCADE` chain apart from the administrative immediate-erasure path (README.md): the
// conversation's messages, model calls and response metrics go with it, while its tombstone in
// `deleted_conversations` survives, because that table deliberately holds no foreign key to
// `conversations`. Returns how many conversations were purged.
export async function purgeExpired(db: Queryable): Promise<number> {
  const { rowCount } = await db.query(
    "DELETE FROM conversations WHERE deleted_at IS NOT NULL AND purge_after <= now()",
  );
  return rowCount ?? 0;
}
