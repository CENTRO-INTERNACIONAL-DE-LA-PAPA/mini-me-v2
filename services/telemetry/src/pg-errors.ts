// A Postgres error's message and `detail` can quote the values that failed, so nothing but its
// SQLSTATE is ever safe to log or to put in a thrown message.
export function sqlState(error: unknown): string | null {
  if (error instanceof Error && "code" in error && typeof error.code === "string") return error.code;
  return null;
}

export function isUniqueViolation(error: unknown): boolean {
  return sqlState(error) === "23505";
}
