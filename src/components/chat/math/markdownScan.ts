interface FenceInfo {
  char: "`" | "~";
  length: number;
  quoteDepth: number;
  nextLineStart: number;
}

const TRAILING_HORIZONTAL_SPACE = /^[ \t\r]*$/;

function countPrecedingBackslashes(source: string, index: number): number {
  let count = 0;
  let pos = index - 1;
  while (pos >= 0 && source[pos] === "\\") {
    count += 1;
    pos -= 1;
  }
  return count;
}

export function isEscaped(source: string, index: number): boolean {
  return countPrecedingBackslashes(source, index) % 2 === 1;
}

export function countRun(source: string, start: number, ch: string): number {
  let pos = start;
  while (pos < source.length && source[pos] === ch) {
    pos += 1;
  }
  return pos - start;
}

export function isBlankLineAfter(source: string, newlineIndex: number): boolean {
  let pos = newlineIndex + 1;
  while (
    pos < source.length &&
    (source[pos] === " " || source[pos] === "\t" || source[pos] === "\r")
  ) {
    pos += 1;
  }
  return pos < source.length && source[pos] === "\n";
}

function skipUpToThreeSpaces(source: string, start: number, limit = source.length): number {
  let pos = start;
  while (pos < limit && pos - start < 3 && source[pos] === " ") {
    pos += 1;
  }
  return pos;
}

function consumeBlockquotePrefixes(
  source: string,
  start: number,
  maxDepth = Infinity,
  limit = source.length,
): { depth: number; end: number } {
  let pos = start;
  let depth = 0;
  while (depth < maxDepth) {
    const afterSpaces = skipUpToThreeSpaces(source, pos, limit);
    if (afterSpaces >= limit || source[afterSpaces] !== ">") {
      break;
    }
    pos = afterSpaces + 1;
    if (pos < limit && (source[pos] === " " || source[pos] === "\t")) {
      pos += 1;
    }
    depth += 1;
  }
  return { depth, end: pos };
}

function matchOpeningFence(source: string, lineStart: number): FenceInfo | null {
  const { depth: quoteDepth, end } = consumeBlockquotePrefixes(source, lineStart);
  const pos = skipUpToThreeSpaces(source, end);
  const char = source[pos];
  if (char !== "`" && char !== "~") {
    return null;
  }
  const length = countRun(source, pos, char);
  if (length < 3) {
    return null;
  }
  const lineEndIndex = source.indexOf("\n", pos + length);
  const lineEnd = lineEndIndex === -1 ? source.length : lineEndIndex;
  // Backtick info strings cannot contain backticks; otherwise the line holds an inline code span.
  if (char === "`" && source.slice(pos + length, lineEnd).includes("`")) {
    return null;
  }
  const nextLineStart = lineEnd < source.length ? lineEnd + 1 : source.length;
  return { char, length, quoteDepth, nextLineStart };
}

/** Returns the index past a fenced code block starting at `lineStart`, or `-1` if none starts
 * there. */
export function skipFencedCodeBlock(source: string, lineStart: number): number {
  const fence = matchOpeningFence(source, lineStart);
  if (!fence) {
    return -1;
  }
  let cur = fence.nextLineStart;
  while (cur < source.length) {
    const lineEndIndex = source.indexOf("\n", cur);
    const lineEnd = lineEndIndex === -1 ? source.length : lineEndIndex;
    const nextLine = lineEnd < source.length ? lineEnd + 1 : source.length;
    let pos = cur;
    if (fence.quoteDepth > 0) {
      const { depth, end } = consumeBlockquotePrefixes(source, cur, fence.quoteDepth);
      if (depth < fence.quoteDepth) {
        return cur;
      }
      pos = end;
    }
    pos = skipUpToThreeSpaces(source, pos);
    const closeLength = countRun(source, pos, fence.char);
    if (
      closeLength >= fence.length &&
      TRAILING_HORIZONTAL_SPACE.test(source.slice(pos + closeLength, lineEnd))
    ) {
      return nextLine;
    }
    cur = nextLine;
  }
  return source.length;
}

/** Returns the index past a closed inline code span starting at `start`, or `-1` if unclosed. */
export function skipInlineCodeSpan(source: string, start: number): number {
  const runLength = countRun(source, start, "`");
  let pos = start + runLength;
  while (pos < source.length) {
    if (source[pos] === "\n" && isBlankLineAfter(source, pos)) {
      return -1;
    }
    if (source[pos] === "`") {
      const closeLength = countRun(source, pos, "`");
      if (closeLength === runLength) {
        return pos + closeLength;
      }
      pos += closeLength;
      continue;
    }
    pos += 1;
  }
  return -1;
}

/** Strips leading blockquote `>` markers from continuation lines when a multi-line formula begins
 * inside a blockquote. */
export function stripBlockquoteContinuations(
  source: string,
  openerPos: number,
  body: string,
): string {
  if (!body.includes("\n")) {
    return body;
  }
  const lineStart = openerPos === 0 ? 0 : source.lastIndexOf("\n", openerPos - 1) + 1;
  const { depth } = consumeBlockquotePrefixes(source, lineStart, Infinity, openerPos);
  if (depth === 0) {
    return body;
  }
  const lines = body.split("\n");
  for (let i = 1; i < lines.length; i += 1) {
    const { end } = consumeBlockquotePrefixes(lines[i], 0, depth);
    lines[i] = lines[i].slice(end);
  }
  return lines.join("\n");
}
