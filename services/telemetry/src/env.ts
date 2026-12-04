import process from "node:process";
import { z } from "zod";

// Neon injects both: DATABASE_URL is the pooled endpoint, DATABASE_URL_UNPOOLED the direct one.
// Migrations run on the direct endpoint, where a long DDL transaction is not sharing a pooled
// server-side session with anything else.
const schema = z.object({
  DATABASE_URL: z.url(),
  DATABASE_URL_UNPOOLED: z.url().optional(),
});

type Env = z.infer<typeof schema>;

export function readEnv(source: NodeJS.ProcessEnv = process.env): Env {
  const parsed = schema.safeParse(source);
  if (!parsed.success) {
    const problems = parsed.error.issues
      .map((issue) => `${issue.path.join(".")}: ${issue.message}`)
      .join("; ");
    throw new Error(`Invalid environment: ${problems}`);
  }
  return parsed.data;
}

export function migrationUrl(env: Env): string {
  return env.DATABASE_URL_UNPOOLED ?? env.DATABASE_URL;
}
