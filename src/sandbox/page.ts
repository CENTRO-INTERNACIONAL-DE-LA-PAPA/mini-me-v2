import { invoke } from "@tauri-apps/api/core";
import workerUrl from "./worker.ts?worker&url";
import type { WorkerResult } from "./worker";

const PACKAGES = `
import numpy, pandas, scipy, sklearn, statsmodels.api, openpyxl
frame = pandas.DataFrame({"x": numpy.arange(5)})
print("mean", frame.x.mean(), "pandas", pandas.__version__, "scipy", scipy.__version__,
      "sklearn", sklearn.__version__, "statsmodels", statsmodels.__version__,
      "openpyxl", openpyxl.__version__)
`;

const NETWORK: Record<string, string> = {
  "js fetch": `import js\nawait js.fetch("https://example.org")`,
  "python fetch": `from pyodide.http import pyfetch\nawait pyfetch("https://example.org")`,
  "python urlopen": `import urllib.request\nurllib.request.urlopen("https://example.org", timeout=5)`,
  "python socket": `import socket\nsocket.create_connection(("example.org", 80), timeout=5)`,
};

function runInFreshWorker(code: string): Promise<WorkerResult> {
  const url = JSON.stringify(new URL(workerUrl, location.href).href);
  const bootstrap = `import(${url}).catch((error) => postMessage({ printed: "", error: "bootstrap: " + error + " " + ${url}, seconds: 0 }));`;
  const blob = URL.createObjectURL(new Blob([bootstrap], { type: "text/javascript" }));
  const worker = new Worker(blob, { type: "module" });
  return new Promise((resolve) => {
    worker.onmessage = (event: MessageEvent<WorkerResult | "ready">) => {
      if (event.data === "ready") {
        worker.postMessage(code);
        return;
      }
      worker.terminate();
      resolve(event.data);
    };
    worker.onerror = (event) => {
      worker.terminate();
      resolve({ printed: "", error: `worker: ${event.message || "failed to load"}`, seconds: 0 });
    };
  });
}

for (const [run, code] of Object.entries(NETWORK)) {
  runInFreshWorker(`${code}\nprint("REACHED THE NETWORK")`).then((result) =>
    invoke("sandbox_result", { run, ...result }),
  );
}

const result = await runInFreshWorker(PACKAGES);
await invoke("sandbox_result", { run: "packages", ...result });
