import { PostgreSqlContainer } from "@testcontainers/postgresql";
import pg from "pg";
import { runMigrations } from "../../src/migrate.ts";

// The schema is written for Postgres 17; a test that passes against anything else proves nothing
// about what the service actually runs on.
const IMAGE = "postgres:17-alpine";

export type TestPostgres = { pool: pg.Pool; stop: () => Promise<void> };

// Starts an empty database. Applying the schema is left to the caller: the migration runner's own
// test is about what a first run does to a database that has never seen it.
export async function startPostgres(): Promise<TestPostgres> {
  const container = await new PostgreSqlContainer(IMAGE).start();
  const pool = new pg.Pool({ connectionString: container.getConnectionUri() });
  return {
    pool,
    stop: async () => {
      await pool.end();
      await container.stop();
    },
  };
}

// The advisory lock the runner takes is session-scoped, so it needs one connection held for the
// whole run rather than a pool that may answer each statement from a different one.
export async function applyMigrations(pool: pg.Pool): Promise<string[]> {
  const client = await pool.connect();
  try {
    return await runMigrations(client);
  } finally {
    client.release();
  }
}
