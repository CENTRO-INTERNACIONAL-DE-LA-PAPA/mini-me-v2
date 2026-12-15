import * as Plot from "@observablehq/plot";
import { type ChartData, type ChartState, legendOf, seriesColour } from "./chart-model";
import { chartSpec } from "./chart-plot";
import { readColours } from "./chart-figure";

const SVG = "http://www.w3.org/2000/svg";
const PAGE_WIDTH = 640;
const FONT = "12px sans-serif";
const SWATCH = 10;
const GAP = 6;
const ROW = 20;

function svgElement(name: string, attributes: Record<string, string | number>): SVGElement {
  const element = document.createElementNS(SVG, name);
  for (const [key, value] of Object.entries(attributes)) element.setAttribute(key, String(value));
  return element;
}

function legendRows(chart: ChartData, state: ChartState, first: string, palette: string[]) {
  const legend = legendOf(chart);
  if (!legend) return { group: svgElement("g", {}), height: 0 };
  const measure = document.createElement("canvas").getContext("2d");
  if (measure) measure.font = FONT;
  const group = svgElement("g", { "font-family": "sans-serif", "font-size": 12 });
  let x = 0;
  let y = 0;
  legend.values.forEach((value, index) => {
    if (state.hidden.includes(value)) return;
    const width = SWATCH + GAP + (measure?.measureText(value).width ?? value.length * 7) + 2 * GAP;
    if (x > 0 && x + width > PAGE_WIDTH) {
      x = 0;
      y += ROW;
    }
    const colour = seriesColour(index, first, palette);
    group.append(
      svgElement("circle", { cx: x + SWATCH / 2, cy: y + ROW / 2, r: SWATCH / 2, fill: colour }),
    );
    const label = svgElement("text", { x: x + SWATCH + GAP, y: y + ROW / 2, dy: "0.35em" });
    label.textContent = value;
    group.append(label);
    x += width;
  });
  return { group, height: y + ROW + GAP };
}

export function chartImage(chart: ChartData, state: ChartState, color?: string): string {
  const colours = readColours(document.documentElement, color);
  const drawn = Plot.plot(chartSpec(chart, state.hidden, colours, PAGE_WIDTH).options);
  const plot = drawn instanceof SVGSVGElement ? drawn : drawn.querySelector("svg");
  if (!plot) throw new Error("The chart could not be drawn.");
  const first = chart.description.colour ?? colours.first;
  const legend = legendRows(chart, state, first, colours.palette);
  const height = legend.height + Number(plot.getAttribute("height") ?? 0);
  const image = svgElement("svg", {
    xmlns: SVG,
    width: PAGE_WIDTH,
    height,
    viewBox: `0 0 ${PAGE_WIDTH} ${height}`,
  });
  image.append(svgElement("rect", { width: PAGE_WIDTH, height, fill: colours.card }));
  image.append(legend.group);
  plot.setAttribute("y", String(legend.height));
  image.append(plot);
  return new XMLSerializer().serializeToString(image);
}
