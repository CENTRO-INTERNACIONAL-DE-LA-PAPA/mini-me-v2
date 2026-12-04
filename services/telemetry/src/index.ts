import { attachDatabasePool } from "@neon/functions";
import { Hono } from "hono";
import pg from "pg";
import { readEnv } from "./env.ts";

export type AppEnv = { Variables: { db: pg.Pool } };

// One pool per isolate, at module scope so it is reused across requests. attachDatabasePool turns
// an idle server-side disconnect into a pool event instead of an uncaught exception that would
// take the isolate down.
const pool = new pg.Pool({ connectionString: readEnv().DATABASE_URL, max: 5 });
attachDatabasePool(pool);

const app = new Hono<AppEnv>().basePath("/v1");

app.use("*", async (c, next) => {
  c.set("db", pool);
  await next();
});

export default app;
