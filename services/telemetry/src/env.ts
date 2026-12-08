import process from "node:process";
import { z } from "zod";

// Neon injects both: DATABASE_URL is the pooled endpoint, DATABASE_URL_UNPOOLED the direct one.
// Optional here because the running function needs only the pooled one; `migrationUrl` insists.
const schema = z.object({
  DATABASE_URL: z.url(),
  DATABASE_URL_UNPOOLED: z.url().optional(),
});

// How long a deleted conversation's data is kept before the purge removes it. Read apart from
// the URLs so the module that needs it loads where no database is configured, such as a test
// against a throwaway one; a value that is not a whole number of days stops the service rather
// than silently becoming the default.
const retention = z.object({ RETENTION_DAYS: z.coerce.number().int().positive().default(30) });

type Env = z.infer<typeof schema>;

export function readEnv(source: NodeJS.ProcessEnv = process.env): Env {
  return parse(schema, source);
}

export function retentionDays(source: NodeJS.ProcessEnv = process.env): number {
  return parse(retention, source).RETENTION_DAYS;
}

function parse<Schema extends z.ZodType>(shape: Schema, source: NodeJS.ProcessEnv): z.output<Schema> {
  const parsed = shape.safeParse(source);
  if (!parsed.success) {
    const problems = parsed.error.issues
      .map((issue) => `${issue.path.join(".")}: ${issue.message}`)
      .join("; ");
    throw new Error(`Invalid environment: ${problems}`);
  }
  return parsed.data;
}

// Migrations hold a session-scoped advisory lock across several statements, which the pooled
// endpoint (PgBouncer in transaction mode) may spread over different server sessions — two runners
// would both pass the "already applied?" probe and the unlock would run on a session that never
// held the lock. Neon always injects the direct URL, so a missing one is a misconfiguration to
// stop on, not a case to fall back from.
export function migrationUrl(env: Env): string {
  if (env.DATABASE_URL_UNPOOLED === undefined) {
    throw new Error("DATABASE_URL_UNPOOLED is required: migrations must not run on the pooled endpoint");
  }
  return env.DATABASE_URL_UNPOOLED;
}
