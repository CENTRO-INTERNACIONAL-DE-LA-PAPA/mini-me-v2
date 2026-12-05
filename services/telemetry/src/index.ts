import { attachDatabasePool } from "@neon/functions";
import pg from "pg";
import { createApp } from "./app.ts";
import { readEnv } from "./env.ts";

// One pool per isolate, at module scope so it is reused across requests. attachDatabasePool turns
// an idle server-side disconnect into a pool event instead of an uncaught exception that would
// take the isolate down.
const pool = new pg.Pool({ connectionString: readEnv().DATABASE_URL, max: 5 });
attachDatabasePool(pool);

export default createApp(pool);
