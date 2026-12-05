import { Hono } from "hono";
import { HTTPException } from "hono/http-exception";
import type { Pool } from "pg";
import type { AppEnv } from "./context.ts";
import { sqlState } from "./pg-errors.ts";
import { identityRoutes } from "./routes/identity.ts";
import { ingestRoutes } from "./routes/ingest.ts";

// Takes the pool rather than opening one, so a test can run the whole app against a throwaway
// database without the module-scope pool the deployed function needs.
export function createApp(pool: Pool): Hono<AppEnv> {
  const app = new Hono<AppEnv>().basePath("/v1");

  app.use("*", async (c, next) => {
    c.set("db", pool);
    await next();
  });

  // Route, outcome and caller, and nothing else: the bearer token, the request body and a
  // database error's own detail all quote values that must never reach a log.
  app.use("*", async (c, next) => {
    await next();
    console.log(
      `${c.req.method} ${c.req.path} ${c.res.status} ${c.get("installation")?.installation_id ?? "-"}`,
    );
  });

  app.onError((error, c) => {
    if (error instanceof HTTPException) return error.getResponse();
    // A database error's own message and detail quote the values that produced it, so only its
    // class and its SQLSTATE are safe to record.
    const state = sqlState(error);
    console.error(
      `${c.req.method} ${c.req.path}: ${error.name}${state === null ? "" : ` SQLSTATE ${state}`}`,
    );
    return c.json({ error: "internal" }, 500);
  });

  app.route("/", identityRoutes);
  app.route("/", ingestRoutes);
  return app;
}
