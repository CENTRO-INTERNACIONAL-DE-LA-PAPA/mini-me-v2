import type { Context } from "hono";
import { HTTPException } from "hono/http-exception";
import type { z } from "zod";

// Every request body is validated against a `.strict()` schema, so an unknown key is a rejection
// rather than something quietly ignored. A body that does not parse or does not match is a
// permanent client error: 422, never a retryable status, and the response names no field value.
export async function readBody<Schema extends z.ZodType>(
  c: Context,
  schema: Schema,
): Promise<z.output<Schema>> {
  const parsed = schema.safeParse(await readJson(c));
  if (!parsed.success) {
    throw new HTTPException(422, { res: c.json({ error: "invalid_body" }, 422) });
  }
  return parsed.data;
}

// Only a wholly absent body reads as `{}`, so an endpoint that takes no fields (`POST /v1/revoke`)
// needs no body at all while still rejecting one carrying unknown keys. A body that is present but
// not JSON — whitespace included — is a malformed request, not an empty one.
async function readJson(c: Context): Promise<unknown> {
  const text = await c.req.text();
  if (text === "") return {};
  try {
    return JSON.parse(text);
  } catch {
    return undefined;
  }
}
