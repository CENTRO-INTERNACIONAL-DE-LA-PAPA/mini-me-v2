import * as approval from "./approval";
import * as chart from "./chart";
import * as codeOutput from "./code-output";
import * as codeRun from "./code-run";
import * as datasetResults from "./dataset-results";
import * as document from "./document";
import * as handOff from "./hand-off";
import * as image from "./image";
import * as libraryDocuments from "./library-documents";
import * as paperSources from "./paper-sources";
import * as table from "./table";
import * as theories from "./theories";
import type { Renderer, Renderers } from "./types";

/** Every kind this app can draw. A new kind is one file next to this one and one line here. */
const catalogue = new Map<string, Renderers>([
  ["paper-sources", paperSources.renderers],
  ["theories", theories.renderers],
  ["table", table.renderers],
  ["approval", approval.renderers],
  ["chart", chart.renderers],
  ["document", document.renderers],
  ["hand-off", handOff.renderers],
  ["dataset-results", datasetResults.renderers],
  ["code-run", codeRun.renderers],
  ["code-output", codeOutput.renderers],
  ["image", image.renderers],
  ["library-documents", libraryDocuments.renderers],
]);

/** The renderer for a kind and version, or null when this version of the app has none. */
export function rendererFor(kind: string, version: number): Renderer | null {
  return catalogue.get(kind)?.[version] ?? null;
}
