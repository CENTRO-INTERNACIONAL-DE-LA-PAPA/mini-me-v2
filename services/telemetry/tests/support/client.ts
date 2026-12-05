import { createHash, randomBytes, randomUUID } from "node:crypto";
import type { Hono } from "hono";
import { expect } from "vitest";
import type { AppEnv } from "../../src/context.ts";

export type Json = Record<string, unknown>;
export type Result = { status: number; body: Json };
export type Enrolled = { installationId: string; token: string };

export function newToken(): string {
  return randomBytes(32).toString("base64url");
}

export function hashOf(token: string): string {
  return createHash("sha256").update(token, "utf8").digest("base64url");
}

// Every request from one client claims one source address, from the range reserved for
// documentation. Without it a whole test file would share the limiter's "unknown" scope with
// every other, and whichever ran second would start part-way through a window it never filled.
export function testClient(app: Hono<AppEnv>) {
  const address = `203.0.113.${1 + Math.floor(Math.random() * 254)}`;

  async function postRaw(path: string, body: string, token?: string): Promise<Result> {
    const headers: Record<string, string> = {
      "content-type": "application/json",
      "x-forwarded-for": address,
    };
    if (token !== undefined) headers.authorization = `Bearer ${token}`;
    const response = await app.request(path, { method: "POST", headers, body });
    return { status: response.status, body: (await response.json()) as Json };
  }

  function post(path: string, body: Json, token?: string): Promise<Result> {
    return postRaw(path, JSON.stringify(body), token);
  }

  async function enroll(): Promise<Enrolled> {
    const enrolled = { installationId: randomUUID(), token: newToken() };
    const created = await post("/v1/enroll", {
      installation_id: enrolled.installationId,
      channel: "dev",
      token_hash: hashOf(enrolled.token),
    });
    expect(created).toEqual({ status: 201, body: {} });
    return enrolled;
  }

  return { post, postRaw, enroll };
}
