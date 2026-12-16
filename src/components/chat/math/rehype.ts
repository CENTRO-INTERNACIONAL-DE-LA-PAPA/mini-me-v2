import { fromHtmlIsomorphic } from "hast-util-from-html-isomorphic";
import katex from "katex";
import { placeholderMarkerFor, type MathFormula, type PlaceholderMarker } from "./extract";

type Root = ReturnType<typeof fromHtmlIsomorphic>;
type RootContent = Root["children"][number];
type ElementContent = Extract<RootContent, { type: "element" }>["children"][number];

interface RenderedFormula {
  nodes: ElementContent[];
  isRenderedDisplay: boolean;
}

interface ExpandedEntry {
  node: RootContent;
  isDisplay: boolean;
}

const KATEX_OPTIONS = {
  throwOnError: true,
  trust: false,
  strict: "ignore",
  maxExpand: 1000,
} as const;

function parseHtmlNodes(html: string): ElementContent[] {
  return fromHtmlIsomorphic(html, { fragment: true }).children.filter(
    (child): child is ElementContent => child.type !== "doctype",
  );
}

function renderFormula(formula: MathFormula): RenderedFormula {
  try {
    const html = katex.renderToString(formula.latex, {
      ...KATEX_OPTIONS,
      displayMode: formula.display,
    });
    return { nodes: parseHtmlNodes(html), isRenderedDisplay: formula.display };
  } catch {
    return {
      nodes: [{ type: "text", value: formula.raw }],
      isRenderedDisplay: false,
    };
  }
}

function isBr(node: RootContent): boolean {
  return node.type === "element" && node.tagName === "br";
}

function isBlankText(node: RootContent): boolean {
  return node.type === "text" && node.value.trim() === "";
}

function trimAdjacentBreaks(entries: ExpandedEntry[]): RootContent[] {
  const drop = new Set<number>();

  for (let i = 0; i < entries.length; i += 1) {
    if (!entries[i].isDisplay) {
      continue;
    }
    if (i === 0 || !entries[i - 1].isDisplay) {
      let prev = i - 1;
      while (prev >= 0 && isBlankText(entries[prev].node)) {
        prev -= 1;
      }
      if (prev >= 0 && isBr(entries[prev].node)) {
        for (let k = prev; k < i; k += 1) {
          drop.add(k);
        }
      }
    }
    if (i === entries.length - 1 || !entries[i + 1].isDisplay) {
      let next = i + 1;
      while (next < entries.length && isBlankText(entries[next].node)) {
        next += 1;
      }
      if (next < entries.length && isBr(entries[next].node)) {
        for (let k = i + 1; k <= next; k += 1) {
          drop.add(k);
        }
        // `mdast-util-to-hast` pairs each `<br>` with a following `"\n"` text node.
        const trailing = entries[next + 1]?.node;
        if (trailing?.type === "text" && trailing.value === "\n") {
          drop.add(next + 1);
        }
      }
    }
  }

  const result: RootContent[] = [];
  for (let i = 0; i < entries.length; i += 1) {
    if (!drop.has(i)) {
      result.push(entries[i].node);
    }
  }
  return result;
}

function expandTextNode(
  value: string,
  formulas: MathFormula[],
  pattern: RegExp,
  inCode: boolean,
): ExpandedEntry[] {
  const entries: ExpandedEntry[] = [];
  let lastIndex = 0;

  for (const match of value.matchAll(pattern)) {
    const matchIndex = match.index;
    if (matchIndex > lastIndex) {
      entries.push({
        node: { type: "text", value: value.slice(lastIndex, matchIndex) },
        isDisplay: false,
      });
    }
    const formula = formulas[Number(match[1])];
    if (!formula) {
      entries.push({ node: { type: "text", value: match[0] }, isDisplay: false });
    } else if (inCode) {
      entries.push({ node: { type: "text", value: formula.raw }, isDisplay: false });
    } else {
      const rendered = renderFormula(formula);
      for (const node of rendered.nodes) {
        entries.push({ node, isDisplay: rendered.isRenderedDisplay });
      }
    }
    lastIndex = matchIndex + match[0].length;
  }

  if (lastIndex < value.length) {
    entries.push({ node: { type: "text", value: value.slice(lastIndex) }, isDisplay: false });
  }
  return entries;
}

function expandChildren(
  children: ElementContent[],
  formulas: MathFormula[],
  openMarker: string,
  pattern: RegExp,
  inCode: boolean,
): ElementContent[];
function expandChildren(
  children: RootContent[],
  formulas: MathFormula[],
  openMarker: string,
  pattern: RegExp,
  inCode: boolean,
): RootContent[];
function expandChildren(
  children: RootContent[],
  formulas: MathFormula[],
  openMarker: string,
  pattern: RegExp,
  inCode: boolean,
): RootContent[] {
  const entries: ExpandedEntry[] = [];
  let hasDisplay = false;

  for (const child of children) {
    if (child.type === "text" && child.value.includes(openMarker)) {
      const expanded = expandTextNode(child.value, formulas, pattern, inCode);
      for (const entry of expanded) {
        if (entry.isDisplay) {
          hasDisplay = true;
        }
        entries.push(entry);
      }
      continue;
    }
    if (child.type === "element") {
      const childInCode = inCode || child.tagName === "code" || child.tagName === "pre";
      child.children = expandChildren(child.children, formulas, openMarker, pattern, childInCode);
    }
    entries.push({ node: child, isDisplay: false });
  }

  return hasDisplay ? trimAdjacentBreaks(entries) : entries.map((entry) => entry.node);
}

function placeholderPattern(marker: PlaceholderMarker): RegExp {
  return new RegExp(`${marker.open}MATH(\\d+)${marker.close}`, "g");
}

/** Replaces `extractMath` placeholders in a HAST tree with rendered KaTeX nodes, falling back to
 * original source text when KaTeX fails to parse a formula. */
export function rehypeMath(formulas: MathFormula[]): (tree: Root) => void {
  if (formulas.length === 0) {
    return () => {};
  }
  const marker = placeholderMarkerFor(formulas);
  const pattern = placeholderPattern(marker);
  return (tree: Root) => {
    tree.children = expandChildren(tree.children, formulas, marker.open, pattern, false);
  };
}
