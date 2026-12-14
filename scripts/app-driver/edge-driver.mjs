// Edge's WebDriver (msedgedriver) for the installed WebView2 Runtime. tauri-driver works only with
// the driver whose version equals WebView2's exactly, so each version gets its own folder.

import { execFileSync } from "node:child_process";
import { existsSync, mkdirSync, rmSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";

const TOOLS = fileURLToPath(new URL("../../.tools/", import.meta.url));

// WebView2 Runtime's update client ID; a per-machine install registers under WOW6432Node, a
// per-user install under HKCU.
const WEBVIEW2_KEYS = [
  "HKLM\\SOFTWARE\\WOW6432Node\\Microsoft\\EdgeUpdate\\Clients\\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}",
  "HKCU\\Software\\Microsoft\\EdgeUpdate\\Clients\\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}",
];

/** The installed WebView2 Runtime's version, such as "158.0.4370.45", or null. */
export function webview2Version() {
  for (const key of WEBVIEW2_KEYS) {
    try {
      const out = execFileSync("reg", ["query", key, "/v", "pv"], {
        encoding: "utf8",
        stdio: "pipe",
      });
      const version = out.match(/pv\s+REG_SZ\s+(\S+)/)?.[1];
      if (version && version !== "0.0.0.0") return version;
    } catch {
      // The key is missing for this kind of install; try the next.
    }
  }
  return null;
}

export function driverPath(version) {
  return join(TOOLS, "msedgedriver", version, "msedgedriver.exe");
}

/** Makes sure the driver for the installed WebView2 is in `.tools/`; returns its version. */
export async function setupDriver() {
  const version = webview2Version();
  if (!version) {
    throw new Error(
      "The WebView2 Runtime is not installed. Install it from Microsoft, then run setup again.",
    );
  }
  if (existsSync(driverPath(version))) {
    console.log(`msedgedriver ${version} is already set up.`);
    return version;
  }
  const folder = join(TOOLS, "msedgedriver", version);
  const zip = join(folder, "edgedriver_win64.zip");
  const url = `https://msedgedriver.microsoft.com/${version}/edgedriver_win64.zip`;
  const response = await fetch(url);
  if (!response.ok) {
    throw new Error(
      `Could not download msedgedriver ${version} from ${url} (HTTP ${response.status}). ` +
        "Check the network or VPN, then run setup again.",
    );
  }
  mkdirSync(folder, { recursive: true });
  writeFileSync(zip, Buffer.from(await response.arrayBuffer()));
  // The paths go through the environment: `-Command` does not pass extra arguments as `$args`.
  execFileSync(
    "powershell",
    [
      "-NoProfile",
      "-Command",
      "Expand-Archive -LiteralPath $env:DRIVER_ZIP -DestinationPath $env:DRIVER_DIR -Force",
    ],
    { stdio: "pipe", env: { ...process.env, DRIVER_ZIP: zip, DRIVER_DIR: folder } },
  );
  rmSync(zip);
  console.log(`msedgedriver ${version} is set up.`);
  return version;
}
