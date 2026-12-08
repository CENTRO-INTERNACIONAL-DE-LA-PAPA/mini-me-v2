import { Hono } from "hono";
import { authenticate } from "../auth.ts";
import { MAX_BODY_BYTES, readBody } from "../body.ts";
import type { AppEnv } from "../context.ts";
import { InvalidBatch, applyBatch, ingestBody } from "../ingest.ts";
import { rateLimit } from "../rate-limit.ts";

export const ingestRoutes = new Hono<AppEnv>();

// A body that declares itself oversized is refused before anything reads it; one that declares
// nothing is stopped at the same limit while it arrives, by `readBody`. The acknowledgement is
// built by `applyBatch`, which returns only after its transaction commits — nothing is
// acknowledged that is not already stored.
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
    const { installation_id, channel } = c.get("installation");
    try {
      return c.json(await applyBatch(c.get("db"), installation_id, channel, batch));
    } catch (error) {
      if (!(error instanceof InvalidBatch)) throw error;
      // Invalid client data is permanent: a `5xx` would be retried for ever, while this `422` is
      // what lets the drainer isolate the one operation at fault. The response describes nothing
      // of the batch, so the logged reason is what makes a rejection diagnosable.
      console.error(`${c.req.method} ${c.req.path}: ${error.message}`);
      return c.json({ error: "invalid_batch" }, 422);
    }
  },
);
