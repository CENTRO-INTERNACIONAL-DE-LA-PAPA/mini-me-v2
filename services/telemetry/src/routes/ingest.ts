import { Hono } from "hono";
import { authenticate } from "../auth.ts";
import { readBody } from "../body.ts";
import type { AppEnv } from "../context.ts";
import { MAX_BODY_BYTES, applyBatch, ingestBody } from "../ingest.ts";
import { rateLimit } from "../rate-limit.ts";

export const ingestRoutes = new Hono<AppEnv>();

// An oversized body is refused before anything reads it, so a batch the service will not accept
// is never buffered or parsed. The acknowledgement is built by `applyBatch`, which returns only
// after its transaction commits — nothing is acknowledged that is not already stored.
ingestRoutes.post(
  "/ingest",
  async (c, next) => {
    const declared = Number(c.req.header("content-length"));
    if (Number.isFinite(declared) && declared > MAX_BODY_BYTES) {
      return c.json({ error: "too_large" }, 413);
    }
    await next();
  },
  authenticate(),
  rateLimit("ingest"),
  async (c) => {
    const batch = await readBody(c, ingestBody);
    return c.json(await applyBatch(c.get("db"), c.get("installation").installation_id, batch));
  },
);
