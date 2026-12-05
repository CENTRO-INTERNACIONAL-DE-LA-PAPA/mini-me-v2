import { createHash } from "node:crypto";
import type { Context } from "hono";
import { createMiddleware } from "hono/factory";
import type { AppEnv } from "./context.ts";
import type { Queryable } from "./db.ts";

const MINUTE = 60;
const DAY = 24 * 60 * 60;

type Scope = "installation" | "ip" | "global";
type Limit = { scope: Scope; windowSeconds: number; allowance: number };

// Fixed windows, counted in Postgres rather than per isolate: a function that scales out would
// otherwise multiply every limit by however many isolates happen to be running.
//
// The per-IP allowances are far above the per-installation ones on purpose. A research institute
// puts every machine on its campus behind one address, so a per-IP limit tight enough to bound one
// abusive client would lock out a whole site; it is a ceiling on a single source, not a per-user
// quota. The aggregate scope is what bounds the service as a whole.
export const LIMITS = {
  enroll: [
    { scope: "ip", windowSeconds: MINUTE, allowance: 60 },
    { scope: "global", windowSeconds: MINUTE, allowance: 600 },
  ],
  ingest: [
    { scope: "installation", windowSeconds: MINUTE, allowance: 60 },
    { scope: "installation", windowSeconds: DAY, allowance: 10_000 },
    { scope: "ip", windowSeconds: MINUTE, allowance: 600 },
    { scope: "global", windowSeconds: MINUTE, allowance: 6_000 },
  ],
} satisfies Record<string, Limit[]>;

export type Route = keyof typeof LIMITS;

const LONGEST_WINDOW_SECONDS = Math.max(
  ...Object.values(LIMITS).flatMap((limits) => limits.map((limit) => limit.windowSeconds)),
);

// `rate_limit_counters.installation_id` is a UUID column, so the scopes that are not an
// installation need UUIDs of their own. All-zeros is the aggregate sentinel the schema names.
const GLOBAL_SCOPE = "00000000-0000-0000-0000-000000000000";

// A version-8 (RFC 9562) UUID derived from the address under a fixed prefix: deterministic, so the
// same source always lands on the same counter, and not an address anyone can read back out of the
// counters table. The prefix is what keeps it from colliding with an enrolled installation's id.
function addressScope(address: string): string {
  const digest = createHash("sha256").update(`telemetry-rate-limit-ip:${address}`, "utf8").digest();
  const value = digest.subarray(0, 16);
  value[6] = (value[6] & 0x0f) | 0x80;
  value[8] = (value[8] & 0x3f) | 0x80;
  const hex = value.toString("hex");
  return `${hex.slice(0, 8)}-${hex.slice(8, 12)}-${hex.slice(12, 16)}-${hex.slice(16, 20)}-${hex.slice(20)}`;
}

// The proxy in front of the function appends the peer; the leftmost entry is the client as that
// proxy saw it. A request that arrives with neither header is counted under one shared "unknown"
// scope rather than going uncounted.
function clientAddress(c: Context): string {
  const forwarded = c.req.header("x-forwarded-for");
  if (forwarded !== undefined) return forwarded.split(",")[0].trim();
  return c.req.header("x-real-ip") ?? "unknown";
}

// One statement: every counter the route declares is incremented together, and the result says
// whether any of them is now over its allowance and how long the longest exceeded window still has
// to run. Nothing is rolled back for an over-limit request — the attempt itself is what the window
// counts — but the request is refused before its handler runs, so nothing it asked for is applied.
const CONSUME = `
  WITH scopes AS (
    SELECT * FROM unnest($1::uuid[], $2::text[], $3::int[], $4::int[])
      AS s(installation_id, route, window_seconds, allowance)
  ), windows AS (
    SELECT installation_id, route, window_seconds, allowance,
           to_timestamp(floor(extract(epoch FROM now()) / window_seconds) * window_seconds) AS window_start
      FROM scopes
  ), bumped AS (
    INSERT INTO rate_limit_counters (installation_id, route, window_start)
    SELECT installation_id, route, window_start FROM windows
    ON CONFLICT (installation_id, route, window_start)
      DO UPDATE SET count = rate_limit_counters.count + 1
    RETURNING installation_id, route, window_start, count
  )
  SELECT ceil(max(extract(epoch FROM
           w.window_start + make_interval(secs => w.window_seconds) - now())))::int AS retry_after
    FROM bumped b
    JOIN windows w ON w.installation_id = b.installation_id
                  AND w.route = b.route
                  AND w.window_start = b.window_start
   WHERE b.count > w.allowance`;

// Returns the seconds to wait before retrying, or null when the request is within every limit.
async function consume(
  db: Queryable,
  route: Route,
  limits: Limit[],
  scopeId: (scope: Scope) => string,
): Promise<number | null> {
  const { rows } = await db.query<{ retry_after: number | null }>(CONSUME, [
    limits.map((limit) => scopeId(limit.scope)),
    // The window length is part of the counter's key: two windows of the same route under the same
    // id would otherwise share a row whenever their boundaries coincide, as a daily and a
    // per-minute window do at midnight.
    limits.map((limit) => `${route}:${limit.windowSeconds}`),
    limits.map((limit) => limit.windowSeconds),
    limits.map((limit) => limit.allowance),
  ]);
  return rows[0]?.retry_after ?? null;
}

export function rateLimit(route: Route) {
  return createMiddleware<AppEnv>(async (c, next) => {
    const retryAfter = await consume(c.get("db"), route, LIMITS[route], (scope) => {
      if (scope === "installation") return c.get("installation").installation_id;
      if (scope === "ip") return addressScope(clientAddress(c));
      return GLOBAL_SCOPE;
    });
    if (retryAfter !== null) {
      return c.json({ error: "rate_limited" }, 429, { "retry-after": String(retryAfter) });
    }
    await next();
  });
}

// Counters are only ever read inside their own window, so one whose window closed longer ago than
// the longest window lasts can never be read again. Run hourly from `maintenance.ts`.
export async function sweepRateLimitCounters(db: Queryable): Promise<number> {
  const { rowCount } = await db.query(
    "DELETE FROM rate_limit_counters WHERE window_start < now() - make_interval(secs => $1)",
    [LONGEST_WINDOW_SECONDS * 2],
  );
  return rowCount ?? 0;
}
