import {
  countRun,
  isBlankLineAfter,
  isEscaped,
  skipFencedCodeBlock,
  skipInlineCodeSpan,
  stripBlockquoteContinuations,
} from "./markdownScan";

export interface MathFormula {
  latex: string;
  raw: string;
  display: boolean;
}

export interface PlaceholderMarker {
  open: string;
  close: string;
}

interface DelimiterMatch {
  end: number;
  formula: MathFormula | null;
}

const DEFAULT_MARKER: PlaceholderMarker = { open: "\uE000", close: "\uE001" };
const PLACEHOLDER_TOKENS = new WeakMap<MathFormula[], PlaceholderMarker>();

function isInlineSpace(ch: string | undefined): boolean {
  return ch === " " || ch === "\t" || ch === "\n" || ch === "\r";
}

function isAsciiDigit(ch: string | undefined): boolean {
  return ch !== undefined && ch >= "0" && ch <= "9";
}

function findClosingDelimiter(
  source: string,
  start: number,
  closeFirst: string,
  closeSecond: string,
  allowBlankLines: boolean,
): number {
  for (let i = start; i < source.length - 1; i += 1) {
    if (!allowBlankLines && source[i] === "\n" && isBlankLineAfter(source, i)) {
      return -1;
    }
    if (source[i] === closeFirst && source[i + 1] === closeSecond && !isEscaped(source, i)) {
      return i;
    }
  }
  return -1;
}

function matchPairedDelimiter(
  source: string,
  start: number,
  closeFirst: string,
  closeSecond: string,
  display: boolean,
  allowBlankLines: boolean,
): DelimiterMatch | null {
  const closeIndex = findClosingDelimiter(
    source,
    start + 2,
    closeFirst,
    closeSecond,
    allowBlankLines,
  );
  if (closeIndex === -1) {
    return null;
  }
  const end = closeIndex + 2;
  const body = stripBlockquoteContinuations(source, start, source.slice(start + 2, closeIndex));
  const latex = body.trim();
  if (latex.length === 0) {
    return { end, formula: null };
  }
  return {
    end,
    formula: { latex, raw: source.slice(start, end), display },
  };
}

function matchInlineDollar(source: string, start: number): DelimiterMatch | null {
  if (start + 1 >= source.length || isInlineSpace(source[start + 1])) {
    return null;
  }
  for (let i = start + 1; i < source.length; i += 1) {
    const ch = source[i];
    if (ch === "\n" || ch === "\r") {
      return null;
    }
    if (ch === "`" && !isEscaped(source, i)) {
      if (skipInlineCodeSpan(source, i) !== -1) {
        return null;
      }
      i += countRun(source, i, "`") - 1;
      continue;
    }
    if (ch !== "$" || isEscaped(source, i)) {
      continue;
    }
    const after = source[i + 1];
    if (isInlineSpace(source[i - 1]) || isAsciiDigit(after) || after === "$") {
      return null;
    }
    const end = i + 1;
    const latex = source.slice(start + 1, i);
    return {
      end,
      formula: { latex, raw: source.slice(start, end), display: false },
    };
  }
  return null;
}

function pickPlaceholderMarker(source: string): PlaceholderMarker {
  if (!source.includes(DEFAULT_MARKER.open) && !source.includes(DEFAULT_MARKER.close)) {
    return DEFAULT_MARKER;
  }
  for (let code = 0xe002; code <= 0xe0fe; code += 2) {
    const open = String.fromCharCode(code);
    const close = String.fromCharCode(code + 1);
    if (!source.includes(open) && !source.includes(close)) {
      return { open, close };
    }
  }
  let repeat = 2;
  let open = DEFAULT_MARKER.open.repeat(repeat);
  let close = DEFAULT_MARKER.close.repeat(repeat);
  while (source.includes(open) || source.includes(close)) {
    repeat += 1;
    open = DEFAULT_MARKER.open.repeat(repeat);
    close = DEFAULT_MARKER.close.repeat(repeat);
  }
  return { open, close };
}

function applyMatch(
  source: string,
  start: number,
  match: DelimiterMatch,
  formulas: MathFormula[],
  marker: PlaceholderMarker,
): string {
  if (!match.formula) {
    return source.slice(start, match.end);
  }
  const index = formulas.length;
  formulas.push(match.formula);
  return `${marker.open}MATH${index}${marker.close}`;
}

export function placeholderMarkerFor(formulas: MathFormula[]): PlaceholderMarker {
  return PLACEHOLDER_TOKENS.get(formulas) ?? DEFAULT_MARKER;
}

/** Extracts closed LaTeX math spans into PUA placeholders before Markdown parsing so CommonMark
 * never alters characters inside formulas. */
export function extractMath(source: string): { source: string; formulas: MathFormula[] } {
  if (!source.includes("$") && !source.includes("\\")) {
    return { source, formulas: [] };
  }

  const marker = pickPlaceholderMarker(source);
  const formulas: MathFormula[] = [];
  let output = "";
  let pos = 0;

  while (pos < source.length) {
    if (pos === 0 || source[pos - 1] === "\n") {
      const fenceEnd = skipFencedCodeBlock(source, pos);
      if (fenceEnd !== -1) {
        output += source.slice(pos, fenceEnd);
        pos = fenceEnd;
        continue;
      }
    }

    const ch = source[pos];

    if (ch === "`" && !isEscaped(source, pos)) {
      const codeEnd = skipInlineCodeSpan(source, pos);
      const nextPos = codeEnd !== -1 ? codeEnd : pos + countRun(source, pos, "`");
      output += source.slice(pos, nextPos);
      pos = nextPos;
      continue;
    }

    if (ch === "$" && !isEscaped(source, pos)) {
      if (source[pos + 1] === "$") {
        const match = matchPairedDelimiter(source, pos, "$", "$", true, true);
        if (match) {
          output += applyMatch(source, pos, match, formulas, marker);
          pos = match.end;
          continue;
        }
        output += "$$";
        pos += 2;
        continue;
      }
      const match = matchInlineDollar(source, pos);
      if (match) {
        output += applyMatch(source, pos, match, formulas, marker);
        pos = match.end;
        continue;
      }
    }

    if (ch === "\\" && !isEscaped(source, pos)) {
      const next = source[pos + 1];
      if (next === "[" || next === "(") {
        const display = next === "[";
        const match = matchPairedDelimiter(
          source,
          pos,
          "\\",
          display ? "]" : ")",
          display,
          display,
        );
        if (match) {
          output += applyMatch(source, pos, match, formulas, marker);
          pos = match.end;
          continue;
        }
        output += source.slice(pos, pos + 2);
        pos += 2;
        continue;
      }
    }

    output += ch;
    pos += 1;
  }

  if (formulas.length === 0) {
    return { source, formulas };
  }
  if (marker !== DEFAULT_MARKER) {
    PLACEHOLDER_TOKENS.set(formulas, marker);
  }
  return { source: output, formulas };
}
