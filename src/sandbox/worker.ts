import { loadPyodide } from "pyodide";

export type WorkerResult = { printed: string; error: string | null; seconds: number };

async function run(code: string): Promise<WorkerResult> {
  const started = performance.now();
  let printed = "";
  try {
    const pyodide = await loadPyodide({ indexURL: new URL("/pyodide/", location.origin).href });
    pyodide.setStdout({ batched: (line) => (printed += `${line}\n`) });
    pyodide.setStderr({ batched: (line) => (printed += `${line}\n`) });
    await pyodide.loadPackagesFromImports(code);
    await pyodide.runPythonAsync(code);
    return { printed, error: null, seconds: (performance.now() - started) / 1000 };
  } catch (error) {
    return { printed, error: String(error), seconds: (performance.now() - started) / 1000 };
  }
}

onmessage = (event: MessageEvent<string>) => {
  run(event.data).then((result) => postMessage(result));
};
postMessage("ready");
