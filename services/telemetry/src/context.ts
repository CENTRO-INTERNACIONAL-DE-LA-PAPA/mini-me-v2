import type { Pool } from "pg";
import type { Installation } from "./installations.ts";

// `installation` is set only on routes behind `authenticate()`; Hono has no way to type that per
// route, so every handler that reads it must be one of those.
export type AppEnv = { Variables: { db: Pool; installation: Installation } };
