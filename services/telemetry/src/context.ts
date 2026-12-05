import type { Pool } from "pg";
import type { Installation } from "./installations.ts";
import type { Credential } from "./tokens.ts";

// `installation` and `credential` are set only on routes behind `authenticate()`; Hono has no way
// to type that per route, so every handler that reads either must be one of those.
export type AppEnv = {
  Variables: { db: Pool; installation: Installation; credential: Credential };
};
