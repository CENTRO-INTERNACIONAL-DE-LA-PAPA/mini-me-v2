// Drives the debug build of Mini-Me Canary on Windows through tauri-driver, for a developer or
// Claude to check a change in the running app. Developer-only: never run by CI or the test suites.
// See openspec/specs/app-driver/spec.md.
//
//   npm.cmd run drive -- <command> [arguments]

import { setupDriver } from "./edge-driver.mjs";
import { startSession, stopSession } from "./session.mjs";
import { windowCommands } from "./window.mjs";
import { flowCommand } from "./flows.mjs";

const commands = {
  setup: {
    summary: "Download the msedgedriver that matches the installed WebView2",
    run: setupDriver,
  },
  start: {
    summary: "Open Mini-Me Canary's debug build and keep the session",
    run: startSession,
  },
  ...windowCommands,
  ...flowCommand,
  stop: {
    summary: "Close Mini-Me Canary, its sidecar and the driver",
    run: stopSession,
  },
};

function printUsage() {
  console.log("Usage: npm.cmd run drive -- <command> [arguments]\n");
  console.log("Commands:");
  for (const [name, { usage, summary }] of Object.entries(commands)) {
    console.log(`  ${usage ?? name}`.padEnd(32) + summary);
  }
}

const [name, ...args] = process.argv.slice(2);
const command = commands[name];
if (!command) {
  if (name) console.error(`Unknown command: ${name}\n`);
  printUsage();
  process.exit(name ? 1 : 0);
}
try {
  await command.run(args);
} catch (error) {
  console.error(error.message);
  process.exit(1);
}
