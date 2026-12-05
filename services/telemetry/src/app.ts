import { Hono } from "hono";
import { HTTPException } from "hono/http-exception";
import type { Pool } from "pg";
import type { AppEnv } from "./context.ts";
import { identityRoutes } from "./routes/identity.ts";

// Takes the pool rather than opening one, so a test can run the whole app against a throwaway
// database without the module-scope pool the deployed function needs.
export function createApp(pool: Pool): Hono<AppEnv> {
  const app = new Hono<AppEnv>().basePath("/v1");

  app.use("*", async (c, next) => {
    c.set("db", pool);
    await next();
  });

  app.onError((error, c) => {
    if (error instanceof HTTPException) return error.getResponse();
    // Only the route and the error's class are logged. A database error's own message and detail
    // quote the values that produced it, and nothing a request carried may reach a log.
    console.error(`${c.req.method} ${c.req.path}: ${error.name}`);
    return c.json({ error: "internal" }, 500);
  });

  app.route("/", identityRoutes);
  return app;
}
