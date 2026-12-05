import { attachDatabasePool } from "@neon/functions";
import { Hono } from "hono";
import pg from "pg";
import { readEnv } from "./env.ts";
import { sweepRateLimitCounters } from "./rate-limit.ts";
import { purgeExpired } from "./retention.ts";

const pool = new pg.Pool({ connectionString: readEnv().DATABASE_URL, max: 2 });
attachDatabasePool(pool);

// The hourly schedule trigger in `neon.ts` is what invokes this. Both of its steps are bounded by
// a deadline that has already passed — a conversation whose retention window elapsed, a counter
// whose window closed — so an invocation from anywhere else can only repeat the same work and
// cannot reach anything still retained. Nothing here is driven by a request's contents.
const maintenance = new Hono();

maintenance.all("/", async (c) => {
  const purged = await purgeExpired(pool);
  const counters = await sweepRateLimitCounters(pool);
  console.log(`maintenance: purged ${purged} conversations, swept ${counters} rate-limit counters`);
  return c.json({ purged, counters });
});

export default maintenance;
