import { defineConfig } from "vitest/config";

export default defineConfig({
  test: {
    include: ["tests/**/*.test.ts"],
    // The suite starts a real Postgres container; the first run on a machine also pulls its image.
    testTimeout: 180_000,
    hookTimeout: 180_000,
  },
});
