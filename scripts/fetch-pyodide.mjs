// Fills `public/pyodide/` with the code sandbox's pinned Pyodide and package wheels. Run with `npm run fetch-pyodide`.

import { createHash } from "node:crypto";
import { copyFileSync, existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const ROOT = join(dirname(fileURLToPath(import.meta.url)), "..");
const PYODIDE = join(ROOT, "node_modules", "pyodide");
const OUT = join(ROOT, "public", "pyodide");

const RUNTIME = ["pyodide.asm.mjs", "pyodide.asm.wasm", "python_stdlib.zip"];
const PACKAGES = ["pandas", "numpy", "scipy", "scikit-learn", "statsmodels"];
const FROM_PYPI = [
  {
    name: "openpyxl",
    version: "3.1.5",
    imports: ["openpyxl"],
    depends: ["et-xmlfile"],
    file: "openpyxl-3.1.5-py2.py3-none-any.whl",
    url: "https://files.pythonhosted.org/packages/c0/da/977ded879c29cbd04de313843e76868e6e13408a94ed6b987245dc7c8506/openpyxl-3.1.5-py2.py3-none-any.whl",
    sha256: "5282c12b107bffeef825f4617dc029afaf41d0ea60823bbb665ef3079dc79de2",
  },
  {
    name: "et-xmlfile",
    version: "2.0.0",
    imports: ["et_xmlfile"],
    depends: [],
    file: "et_xmlfile-2.0.0-py3-none-any.whl",
    url: "https://files.pythonhosted.org/packages/c1/8b/5fe2cc11fee489817272089c4203e679c63b570a5aaeb18d852ae3cbba6a/et_xmlfile-2.0.0-py3-none-any.whl",
    sha256: "7a91720bc756843502c3b7504c77b8fe44217c85c537d85037f0f536151b2caa",
  },
];

const sha256 = (bytes) => createHash("sha256").update(bytes).digest("hex");

function wheelsWithDependencies(lock, version, names) {
  const found = new Map();
  const pending = [...names];
  while (pending.length > 0) {
    const name = pending.pop();
    if (found.has(name)) continue;
    const entry = lock.packages[name];
    if (!entry) throw new Error(`Pyodide ${version} does not ship ${name}`);
    found.set(name, entry);
    pending.push(...entry.depends);
  }
  return [...found.values()].map((entry) => ({
    file: entry.file_name,
    url: `https://cdn.jsdelivr.net/pyodide/v${version}/full/${entry.file_name}`,
    sha256: entry.sha256,
  }));
}

function withPypiWheels(lock) {
  const packages = { ...lock.packages };
  for (const { name, version, imports, depends, file, sha256 } of FROM_PYPI) {
    packages[name] = {
      name,
      version,
      file_name: file,
      install_dir: "site",
      sha256,
      package_type: "package",
      imports,
      depends,
      unvendored_tests: false,
    };
  }
  return { ...lock, packages };
}

async function download({ file, url, sha256: expected }) {
  const path = join(OUT, file);
  if (existsSync(path) && sha256(readFileSync(path)) === expected) return;
  const response = await fetch(url);
  if (!response.ok) throw new Error(`${url}: HTTP ${response.status}`);
  const bytes = Buffer.from(await response.arrayBuffer());
  const actual = sha256(bytes);
  if (actual !== expected) throw new Error(`${file}: SHA-256 ${actual}, expected ${expected}`);
  writeFileSync(path, bytes);
  console.log(`fetch-pyodide: ${file}`);
}

mkdirSync(OUT, { recursive: true });
for (const file of RUNTIME) copyFileSync(join(PYODIDE, file), join(OUT, file));
const readJson = (file) => JSON.parse(readFileSync(join(PYODIDE, file), "utf8"));
const { version } = readJson("package.json");
const lock = readJson("pyodide-lock.json");
writeFileSync(join(OUT, "pyodide-lock.json"), JSON.stringify(withPypiWheels(lock)));
for (const wheel of [...wheelsWithDependencies(lock, version, PACKAGES), ...FROM_PYPI]) await download(wheel);
