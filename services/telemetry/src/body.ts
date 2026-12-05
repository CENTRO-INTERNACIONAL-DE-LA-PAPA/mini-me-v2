import type { Context } from "hono";
import { HTTPException } from "hono/http-exception";
import type { z } from "zod";

// What one request body may weigh. An ingest batch is bounded twice: by these bytes, and by how
// many operations one transaction may hold (`MAX_ENTRIES` in `ingest.ts`).
export const MAX_BODY_BYTES = 1_048_576;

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
  const text = await readText(c);
  if (text === "") return {};
  try {
    return JSON.parse(text);
  } catch {
    return undefined;
  }
}

// Counted while it arrives and abandoned at the limit, rather than buffered and measured
// afterwards: `Content-Length` is a claim a request need not make at all, and a chunked body is as
// long as its sender keeps writing.
async function readText(c: Context): Promise<string> {
  const body = c.req.raw.body;
  if (body === null) return "";
  const reader = body.getReader();
  const chunks: Uint8Array[] = [];
  let bytes = 0;
  for (;;) {
    const { done, value } = await reader.read();
    if (done) break;
    bytes += value.byteLength;
    if (bytes > MAX_BODY_BYTES) {
      await reader.cancel();
      throw new HTTPException(413, { res: c.json({ error: "too_large" }, 413) });
    }
    chunks.push(value);
  }
  return new TextDecoder().decode(Buffer.concat(chunks));
}
