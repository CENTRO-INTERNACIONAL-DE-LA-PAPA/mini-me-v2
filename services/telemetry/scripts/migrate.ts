import pg from "pg";
import { migrationUrl, readEnv } from "../src/env.ts";
import { runMigrations } from "../src/migrate.ts";

const client = new pg.Client({ connectionString: migrationUrl(readEnv()) });
await client.connect();
try {
  const applied = await runMigrations(client);
  console.log(applied.length === 0 ? "No pending migrations." : `Applied ${applied.join(", ")}.`);
} finally {
  await client.end();
}
