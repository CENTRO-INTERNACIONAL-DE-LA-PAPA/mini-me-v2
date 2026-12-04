import { defineConfig } from "@neon/config/v1";

// Deployed to the `mini-me-telemetry` Neon project (blue-band-19101509, aws-us-east-2). The slug
// is the function's permanent identity: it appears in the invocation URL and cannot be changed
// after the first deploy.
export default defineConfig({
  functions: {
    telemetry: {
      name: "mini-me telemetry",
      source: "src/index.ts",
    },
  },
});
