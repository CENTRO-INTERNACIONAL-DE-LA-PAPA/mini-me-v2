import { PostgreSqlContainer, type StartedPostgreSqlContainer } from "@testcontainers/postgresql";
import pg from "pg";
import { afterAll, beforeAll, expect, test } from "vitest";
import { runMigrations } from "../src/migrate.ts";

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

let container: StartedPostgreSqlContainer;
let client: pg.Client;

beforeAll(async () => {
  container = await new PostgreSqlContainer("postgres:17-alpine").start();
  client = new pg.Client({ connectionString: container.getConnectionUri() });
  await client.connect();
});

afterAll(async () => {
  await client?.end();
  await container?.stop();
});

async function publicTables(): Promise<string[]> {
  const { rows } = await client.query<{ table_name: string }>(
    "SELECT table_name FROM information_schema.tables WHERE table_schema = 'public' ORDER BY table_name",
  );
  return rows.map((row) => row.table_name);
}

test("applies 0001_init to a fresh database and never reapplies it", async () => {
  // Every statement in the file runs in one transaction, so arriving here at all means none of
  // them was rejected; the assertions below are about what the run left behind.
  expect(await runMigrations(client)).toEqual(["0001_init"]);
  expect(await publicTables()).toEqual(EXPECTED_TABLES);

  const first = await client.query<{ version: string; applied_at: Date }>(
    "SELECT version, applied_at FROM schema_migrations",
  );
  expect(first.rows).toEqual([{ version: "0001_init", applied_at: expect.any(Date) }]);

  // 0001_init's CREATE TABLEs carry no IF NOT EXISTS, so re-executing it would fail outright: an
  // unchanged applied_at is what shows the runner skipped it rather than retried and swallowed it.
  expect(await runMigrations(client)).toEqual([]);
  const second = await client.query("SELECT version, applied_at FROM schema_migrations");
  expect(second.rows).toEqual(first.rows);
  expect(await publicTables()).toEqual(EXPECTED_TABLES);
});
