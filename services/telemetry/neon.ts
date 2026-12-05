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
    // Separate from the service above so the purge and the counter sweep are not one more path on
    // the v1 surface the API contract describes.
    maintenance: {
      name: "mini-me telemetry maintenance",
      source: "src/maintenance.ts",
    },
  },
  triggers: {
    hourly: { type: "schedule", function: "maintenance", cron: "0 * * * *" },
  },
});
