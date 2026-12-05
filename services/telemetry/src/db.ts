import type { ClientBase, Pool } from "pg";

// Anything a statement can be sent to: the pool itself, or one connection checked out of it for a
// transaction or a session-scoped lock.
export type Queryable = Pool | ClientBase;
