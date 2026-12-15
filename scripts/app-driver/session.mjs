// The one WebDriver session the driver keeps open between commands: `start` opens Mini-Me Canary
// through tauri-driver and saves the session to `.tools/app-driver/session.json`; every later
// command attaches to it; `stop` closes the app and the driver processes.

import { execFileSync, spawn } from "node:child_process";
import { existsSync, mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { attach, remote } from "webdriverio";
import { driverPath, webview2Version } from "./edge-driver.mjs";

const REPO = fileURLToPath(new URL("../../", import.meta.url));
const APP = join(REPO, "src-tauri", "target", "debug", "mini-me.exe");
const TAURI_DRIVER = join(REPO, ".tools", "bin", "tauri-driver.exe");
const SESSION_FILE = join(REPO, ".tools", "app-driver", "session.json");
const VITE_URL = "http://localhost:1420";
const DRIVER_PORT = 4444;
const CANARY = "Mini-Me Canary";

function powershell(script) {
  return execFileSync("powershell", ["-NoProfile", "-Command", script], {
    encoding: "utf8",
    stdio: "pipe",
  }).trim();
}

/** Ids of running processes started from `APP`, the debug build in this checkout. */
function appProcesses() {
  const out = powershell(
    `Get-Process mini-me -ErrorAction SilentlyContinue | ` +
      `Where-Object { $_.Path -eq '${APP.replaceAll("'", "''")}' } | ForEach-Object { $_.Id }; ` +
      // No match is not a failure, though Get-Process reports one.
      "exit 0",
  );
  return out ? out.split(/\s+/).map(Number) : [];
}

async function answers(url) {
  try {
    await fetch(url, { signal: AbortSignal.timeout(3000) });
    return true;
  } catch {
    return false;
  }
}

/** Why the driver cannot start, or null when everything it needs is in place. */
async function missing() {
  if (!existsSync(TAURI_DRIVER)) {
    return "tauri-driver is not installed. Run: cargo install tauri-driver --locked --root .tools";
  }
  const version = webview2Version();
  if (!version || !existsSync(driverPath(version))) {
    return "No msedgedriver for the installed WebView2. Run: npm.cmd run drive -- setup";
  }
  if (!existsSync(APP)) {
    return "There is no debug build of Mini-Me Canary. Build it once with: npm.cmd run tauri:dev";
  }
  // A plain `cargo build` writes the same file as Mini-Me, which would open Mini-Me's own data.
  const product = powershell(
    `(Get-Item -LiteralPath '${APP.replaceAll("'", "''")}').VersionInfo.ProductName`,
  );
  if (product !== CANARY) {
    return `The debug build is "${product}", not ${CANARY}. Rebuild it with: npm.cmd run tauri:dev`;
  }
  if (appProcesses().length > 0) {
    return (
      `${CANARY} is already running from this checkout. Close it (or stop tauri:dev), ` +
      "keep only the UI server running with: npm.cmd run dev"
    );
  }
  if (!(await answers(VITE_URL))) {
    return `Nothing answers at ${VITE_URL}. Start the UI's development server with: npm.cmd run dev`;
  }
  return null;
}

async function waitFor(check, timeoutMs, what) {
  const until = Date.now() + timeoutMs;
  while (Date.now() < until) {
    if (await check()) return;
    await new Promise((resolve) => setTimeout(resolve, 250));
  }
  throw new Error(`Timed out waiting for ${what}.`);
}

function readSession() {
  return existsSync(SESSION_FILE) ? JSON.parse(readFileSync(SESSION_FILE, "utf8")) : null;
}

export async function startSession() {
  if (readSession()) {
    throw new Error("A session is already open. Run: npm.cmd run drive -- stop");
  }
  const problem = await missing();
  if (problem) throw new Error(problem);

  const driver = spawn(
    TAURI_DRIVER,
    ["--port", String(DRIVER_PORT), "--native-driver", driverPath(webview2Version())],
    { detached: true, stdio: "ignore", windowsHide: true },
  );
  driver.unref();
  await waitFor(() => answers(`http://127.0.0.1:${DRIVER_PORT}/status`), 15000, "tauri-driver");

  const browser = await remote({
    hostname: "127.0.0.1",
    port: DRIVER_PORT,
    logLevel: "error",
    capabilities: { "tauri:options": { application: APP } },
  });
  const [appPid] = appProcesses();
  mkdirSync(dirname(SESSION_FILE), { recursive: true });
  writeFileSync(
    SESSION_FILE,
    JSON.stringify({
      sessionId: browser.sessionId,
      capabilities: browser.capabilities,
      driverPid: driver.pid,
      appPid: appPid ?? null,
    }),
  );
  console.log(`${CANARY} is open; the session is ready.`);
}

/** The open session, attached for one command. */
export async function openSession() {
  const saved = readSession();
  if (!saved) throw new Error("No session is open. Run: npm.cmd run drive -- start");
  return attach({
    sessionId: saved.sessionId,
    capabilities: saved.capabilities,
    hostname: "127.0.0.1",
    port: DRIVER_PORT,
    logLevel: "error",
  });
}

function killTree(pid) {
  try {
    execFileSync("taskkill", ["/PID", String(pid), "/T", "/F"], { stdio: "pipe" });
  } catch {
    // Already gone.
  }
}

export async function stopSession() {
  const saved = readSession();
  if (!saved) {
    console.log("No session is open; there was nothing to stop.");
    return;
  }
  try {
    const browser = await openSession();
    await browser.deleteSession();
  } catch {
    // The driver or the app already stopped; what is left is killed below.
  }
  // The app's tree holds its sidecar; the driver's holds msedgedriver.
  for (const pid of [saved.appPid, ...appProcesses(), saved.driverPid]) {
    if (pid) killTree(pid);
  }
  rmSync(SESSION_FILE);
  console.log(`${CANARY}, its sidecar and the driver are stopped.`);
}
