import { afterAll, beforeAll, expect, test } from "vitest";
import { applyMigrations, startPostgres, type TestPostgres } from "./support/postgres.ts";

const EXPECTED_TABLES = [
  "conversations",
  "deleted_conversations",
  "installations",
  "messages",
  "model_calls",
  "rate_limit_counters",
  "response_metrics",
  "schema_migrations",
];

let db: TestPostgres;

beforeAll(async () => {
  db = await startPostgres();
});

afterAll(async () => {
  await db?.stop();
});

async function publicTables(): Promise<string[]> {
  const { rows } = await db.pool.query<{ table_name: string }>(
    "SELECT table_name FROM information_schema.tables WHERE table_schema = 'public' ORDER BY table_name",
  );
  return rows.map((row) => row.table_name);
}

test("applies every migration to a fresh database and never reapplies one", async () => {
  // Every statement in a file runs in one transaction, so arriving here at all means none of
  // them was rejected; the assertions below are about what the run left behind.
  expect(await applyMigrations(db.pool)).toEqual(["0001_init", "0002_share_content"]);
  expect(await publicTables()).toEqual(EXPECTED_TABLES);

  const first = await db.pool.query<{ version: string; applied_at: Date }>(
    "SELECT version, applied_at FROM schema_migrations ORDER BY version",
  );
  expect(first.rows).toEqual([
    { version: "0001_init", applied_at: expect.any(Date) },
    { version: "0002_share_content", applied_at: expect.any(Date) },
  ]);

  // Neither file is re-runnable (CREATE TABLE without IF NOT EXISTS, ADD COLUMN of a column that
  // exists), so re-executing one would fail outright: an unchanged applied_at is what shows the
  // runner skipped it rather than retried and swallowed it.
  expect(await applyMigrations(db.pool)).toEqual([]);
  const second = await db.pool.query(
    "SELECT version, applied_at FROM schema_migrations ORDER BY version",
  );
  expect(second.rows).toEqual(first.rows);
  expect(await publicTables()).toEqual(EXPECTED_TABLES);
});
