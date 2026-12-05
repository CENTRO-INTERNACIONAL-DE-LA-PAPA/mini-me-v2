// A Postgres error's message and `detail` can quote the values that failed, so nothing but its
// SQLSTATE is ever safe to log or to put in a thrown message.
export function sqlState(error: unknown): string | null {
  if (error instanceof Error && "code" in error && typeof error.code === "string") return error.code;
  return null;
}

export function isUniqueViolation(error: unknown): boolean {
  return sqlState(error) === "23505";
}

// SQLSTATE class 23, integrity_constraint_violation: a foreign key with no parent, a duplicate
// key, a failed CHECK. Every column these statements write that is not taken from the
// authenticated row comes from the request, so a constraint broken here is broken by the request.
export function isIntegrityViolation(error: unknown): boolean {
  return sqlState(error)?.startsWith("23") ?? false;
}
