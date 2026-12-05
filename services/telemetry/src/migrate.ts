import { readdir, readFile } from "node:fs/promises";
import path from "node:path";
import { fileURLToPath } from "node:url";
import type { ClientBase } from "pg";
import { sqlState } from "./pg-errors.ts";

const MIGRATIONS_DIR = fileURLToPath(new URL("../migrations", import.meta.url));

// Any two runners that agree on this value serialize against each other; the number itself is
// arbitrary and only has to stay fixed.
const MIGRATION_LOCK_KEY = 2026120301;

type Migration = { version: string; sql: string };

async function readMigrations(): Promise<Migration[]> {
  const files = (await readdir(MIGRATIONS_DIR)).filter((name) => name.endsWith(".sql")).sort();
  return Promise.all(
    files.map(async (file) => ({
      version: path.basename(file, ".sql"),
      sql: await readFile(path.join(MIGRATIONS_DIR, file), "utf8"),
    })),
  );
}

async function appliedVersions(client: ClientBase): Promise<Set<string>> {
  // The first migration creates schema_migrations itself, so on an empty database the table is
  // not there yet and querying it directly would be a syntax-level failure, not an empty result.
  const probe = await client.query<{ present: boolean }>(
    "SELECT to_regclass('schema_migrations') IS NOT NULL AS present",
  );
  if (!probe.rows[0]?.present) return new Set();
  const { rows } = await client.query<{ version: string }>("SELECT version FROM schema_migrations");
  return new Set(rows.map((row) => row.version));
}

// Postgres rolls DDL back with the transaction, so a migration that fails part-way leaves the
// schema exactly as it was rather than half-applied.
async function applyMigration(client: ClientBase, migration: Migration): Promise<void> {
  await client.query("BEGIN");
  try {
    await client.query(migration.sql);
    // A migration file may record its own version (0001_init does); this covers one that does not.
    await client.query(
      "INSERT INTO schema_migrations (version) VALUES ($1) ON CONFLICT (version) DO NOTHING",
      [migration.version],
    );
    await client.query("COMMIT");
  } catch (error) {
    await client.query("ROLLBACK");
    // Only the version and the SQLSTATE escape: the driver's own error quotes the statement and
    // the values that failed, and this runner's output is a log like any other.
    throw new Error(`Migration ${migration.version} failed (SQLSTATE ${sqlState(error) ?? "unknown"})`);
  }
}

// Applies every migration `schema_migrations` does not already record, in filename order, and
// returns the versions it applied. Takes one checked-out connection rather than a pool: the
// advisory lock that serializes concurrent runners is session-scoped.
export async function runMigrations(client: ClientBase): Promise<string[]> {
  const migrations = await readMigrations();
  await client.query("SELECT pg_advisory_lock($1)", [MIGRATION_LOCK_KEY]);
  try {
    const applied = await appliedVersions(client);
    const pending = migrations.filter((migration) => !applied.has(migration.version));
    for (const migration of pending) {
      await applyMigration(client, migration);
    }
    return pending.map((migration) => migration.version);
  } finally {
    await client.query("SELECT pg_advisory_unlock($1)", [MIGRATION_LOCK_KEY]);
  }
}
