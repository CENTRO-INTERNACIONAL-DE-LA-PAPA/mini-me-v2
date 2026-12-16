import { describe, expect, it } from "vitest";
import { markdownSource } from "../../../protocol/references";
import type { TextComponent } from "../../../protocol/types";
import { extractMath, type MathFormula } from "./extract";
import { rehypeMath } from "./rehype";

type MathRoot = Parameters<ReturnType<typeof rehypeMath>>[0];

interface HastNode {
  type: string;
  tagName?: string;
  properties?: { className?: string[] | string };
  value?: string;
  children?: HastNode[];
}

function paragraphTree(source: string, splitBreaks = false): MathRoot {
  const children: Array<
    | { type: "text"; value: string }
    | { type: "element"; tagName: "br"; properties: Record<string, never>; children: [] }
  > = [];
  if (splitBreaks) {
    source.split("\n").forEach((line, index) => {
      if (index > 0) {
        children.push({ type: "element", tagName: "br", properties: {}, children: [] });
      }
      if (line.length > 0) {
        children.push({ type: "text", value: line });
      }
    });
  } else {
    children.push({ type: "text", value: source });
  }
  return {
    type: "root",
    children: [{ type: "element", tagName: "p", properties: {}, children }],
  };
}

function render(input: string, splitBreaks = false): { tree: HastNode; formulas: MathFormula[] } {
  const { source, formulas } = extractMath(input);
  const tree = paragraphTree(source, splitBreaks);
  rehypeMath(formulas)(tree);
  return { tree: tree as unknown as HastNode, formulas };
}

function walk(node: HastNode, out: HastNode[] = []): HastNode[] {
  out.push(node);
  for (const child of node.children ?? []) {
    walk(child, out);
  }
  return out;
}

function hasClass(node: HastNode, name: string): boolean {
  if (node.type !== "element") return false;
  const classes = node.properties?.className;
  return Array.isArray(classes) ? classes.includes(name) : classes === name;
}

function findByClass(tree: HastNode, name: string): HastNode[] {
  return walk(tree).filter((node) => hasClass(node, name));
}

function findByTag(tree: HastNode, tagName: string): HastNode[] {
  return walk(tree).filter((node) => node.type === "element" && node.tagName === tagName);
}

function allText(node: HastNode): string {
  if (node.type === "text") return node.value ?? "";
  return (node.children ?? []).map(allText).join("");
}

function textOutsideKatex(node: HastNode): string {
  if (hasClass(node, "katex") || hasClass(node, "katex-display")) return "";
  if (node.type === "text") return node.value ?? "";
  return (node.children ?? []).map(textOutsideKatex).join("");
}

describe("math", () => {
  it("renders inline and display math across all delimiter forms", () => {
    const inline = render("The sample variance is $s^2 = \\frac{1}{n-1}\\sum (x_i - \\bar{x})^2$.");
    expect(inline.formulas).toHaveLength(1);
    expect(inline.formulas[0].display).toBe(false);
    expect(findByClass(inline.tree, "katex")).toHaveLength(1);
    expect(findByClass(inline.tree, "katex-display")).toHaveLength(0);
    expect(findByClass(inline.tree, "katex-error")).toHaveLength(0);
    expect(allText(inline.tree)).not.toContain("$");
    expect(textOutsideKatex(inline.tree)).toBe("The sample variance is .");

    const parens = render("Mean \\(\\bar{x}\\) and variance \\( s^2 \\)");
    expect(parens.formulas).toHaveLength(2);
    expect(parens.formulas.every((formula) => !formula.display)).toBe(true);
    expect(findByClass(parens.tree, "katex")).toHaveLength(2);
    expect(findByClass(parens.tree, "katex-display")).toHaveLength(0);
    expect(allText(parens.tree)).not.toContain("\\(");
    expect(allText(parens.tree)).not.toContain("\\)");
    expect(textOutsideKatex(parens.tree)).toBe("Mean  and variance ");

    for (const input of [
      "$$\\frac{a}{b}$$",
      "\\[\\frac{a}{b}\\]",
      "$$\n\\begin{aligned}\na &= b + c \\\\\nd &= e\n\\end{aligned}\n$$",
    ]) {
      const display = render(input);
      expect(display.formulas).toHaveLength(1);
      expect(display.formulas[0].display).toBe(true);
      expect(findByClass(display.tree, "katex-display")).toHaveLength(1);
      expect(findByClass(display.tree, "katex-error")).toHaveLength(0);
      expect(allText(display.tree)).not.toContain("$");
      expect(allText(display.tree)).not.toContain("\\[");
    }
  });

  it("preserves Markdown chars, strips blockquote markers, and cleans adjacent breaks", () => {
    const extracted = extractMath("$a_1 * b_2 \\\\ <y>$");
    expect(extracted.formulas).toEqual([
      { latex: "a_1 * b_2 \\\\ <y>", raw: "$a_1 * b_2 \\\\ <y>$", display: false },
    ]);
    expect(extracted.source).not.toMatch(/[_*\\<>]/);

    const special = render("$a_1 * b_2 < y$");
    expect(findByClass(special.tree, "katex")).toHaveLength(1);
    expect(findByClass(special.tree, "katex-error")).toHaveLength(0);
    expect(allText(special.tree)).not.toContain("$");

    const quoted = render("> $$\n> \\frac{a}{b}\n> $$");
    expect(quoted.formulas).toHaveLength(1);
    expect(quoted.formulas[0].display).toBe(true);
    expect(quoted.formulas[0].latex.trim()).toBe("\\frac{a}{b}");
    expect(findByClass(quoted.tree, "katex-display")).toHaveLength(1);
    expect(findByClass(quoted.tree, "katex-error")).toHaveLength(0);

    const withBreaks = render("Line 1\nLine 2\n$$\\frac{a}{b}$$\nAfter", true);
    expect(findByClass(withBreaks.tree, "katex-display")).toHaveLength(1);
    expect(findByTag(withBreaks.tree, "br")).toHaveLength(1);
    expect(textOutsideKatex(withBreaks.tree)).toBe("Line 1Line 2After");
  });

  it("falls back to original source on invalid LaTeX and blocks untrusted commands", () => {
    const badInline = render("Before $\\frac{a}{$ after and $x^2$");
    expect(findByClass(badInline.tree, "katex-error")).toHaveLength(0);
    expect(findByClass(badInline.tree, "katex")).toHaveLength(1);
    expect(textOutsideKatex(badInline.tree)).toBe("Before $\\frac{a}{$ after and ");

    const badParens = render("Bad \\(\\frac{a}{\\) and \\(x^2\\)");
    expect(findByClass(badParens.tree, "katex-error")).toHaveLength(0);
    expect(findByClass(badParens.tree, "katex")).toHaveLength(1);
    expect(textOutsideKatex(badParens.tree)).toBe("Bad \\(\\frac{a}{\\) and ");

    const badDisplay = render("$$\\unknowncommand{$$\n\nNext paragraph.");
    expect(findByClass(badDisplay.tree, "katex-error")).toHaveLength(0);
    expect(findByClass(badDisplay.tree, "katex-display")).toHaveLength(0);
    expect(textOutsideKatex(badDisplay.tree)).toBe("$$\\unknowncommand{$$\n\nNext paragraph.");

    const badBrackets = render("\\[\\unknowncommand{\\]");
    expect(findByClass(badBrackets.tree, "katex-error")).toHaveLength(0);
    expect(findByClass(badBrackets.tree, "katex-display")).toHaveLength(0);
    expect(textOutsideKatex(badBrackets.tree)).toBe("\\[\\unknowncommand{\\]");

    const untrusted = render("$\\href{https://example.com}{click}$");
    expect(findByTag(untrusted.tree, "a")).toHaveLength(0);
    expect(findByClass(untrusted.tree, "katex-error")).toHaveLength(0);
  });

  it("ignores currency, spaced single dollars, escapes, code, and unclosed delimiters", () => {
    for (const plain of [
      "$5 and $10",
      "$5-$10",
      "100$ and 200$",
      "$ x^2 $",
      "$x^2$5",
      "Use \\$a\\$ as a placeholder",
      "Use `$x^2$` for a square",
      "```tex\n$x^2$\n$$\n\\frac{a}{b}\n$$\n```",
      "~~~\n$x^2$\n\\(y\\)\n~~~",
      "The formula is $x + ",
      "$$\n\\frac{a}{",
      "\\(x + ",
      "\\[\\frac{a}{",
    ]) {
      expect(extractMath(plain)).toEqual({ source: plain, formulas: [] });
    }

    const mixed = render("$5 and $x^2$");
    expect(mixed.formulas).toEqual([{ latex: "x^2", raw: "$x^2$", display: false }]);
    expect(findByClass(mixed.tree, "katex")).toHaveLength(1);
    expect(textOutsideKatex(mixed.tree)).toBe("$5 and ");

    const priceThenMath = render("A $5 plot yields $x^2$ tubers.");
    expect(priceThenMath.formulas).toEqual([{ latex: "x^2", raw: "$x^2$", display: false }]);
    expect(findByClass(priceThenMath.tree, "katex")).toHaveLength(1);
    expect(textOutsideKatex(priceThenMath.tree)).toBe("A $5 plot yields  tubers.");
  });

  it("keeps dollar-prefixed Text Components separate from inline math", () => {
    const content = "Check $trial with $x^2$";
    const trial: TextComponent = { kind: "asset", id: "c1", label: "$trial", start: 6, end: 12 };
    const md = markdownSource(content, [trial]);
    expect(md).toContain("[\\$trial](ref:0)");

    const { source, formulas } = extractMath(md);
    expect(formulas).toEqual([{ latex: "x^2", raw: "$x^2$", display: false }]);
    expect(source).toContain("[\\$trial](ref:0)");

    const twoRefs = "Compare $trial and $yield";
    const refs: TextComponent[] = [
      { kind: "asset", id: "c1", label: "$trial", start: 8, end: 14 },
      { kind: "asset", id: "c2", label: "$yield", start: 19, end: 25 },
    ];
    expect(extractMath(markdownSource(twoRefs, refs)).formulas).toEqual([]);
  });
});
