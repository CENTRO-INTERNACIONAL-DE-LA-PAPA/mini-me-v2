# Tasks

## 1. Dependencies, styles and design guide

- [x] 1.1 Add `katex` and `hast-util-from-html-isomorphic` in `package.json`, import `katex/dist/katex.min.css` in `src/main.tsx` before `./index.css`, and add the `.katex` / `.katex-display` layout rules in `src/index.css`. Verify with `npm install` and `npm run build` confirming local font files are bundled under `dist/assets/` with zero TypeScript errors.
- [x] 1.2 Record KaTeX's bundled math font families as an explicit exception for rendered math formulas in `DESIGN.md` §4 (Typography). Verify by reviewing `DESIGN.md` §4.

## 2. Math parsing and KaTeX rendering

- [x] 2.1 Escape `$` inside generated reference labels in `markdownSource` (`src/protocol/references.ts`) and create `src/components/chat/math/` (`markdownScan.ts`, `extract.ts`, `rehype.ts`) implementing `extractMath` (`$…$` with Pandoc flanking rules, `$$…$$`, `\(…\)`, `\[…\]`, skipping code blocks/spans and escaped delimiters) and `rehypeMath` (rendering via `katex.renderToString` with `throwOnError: true, trust: false` and `hast-util-from-html-isomorphic`, falling back to the exact original source text on error). Verify with `npm run build` and `npm run lint:ui`.
- [x] 2.2 Integrate `extractMath` and `rehypeMath` into `src/components/chat/Markdown.tsx` so Mini-Me replies and opened Trait Step outputs render LaTeX math with zero overhead when no math is present. Verify with `npm run build`, `npm run lint:ui`, and in the running app (inline/display math, invalid LaTeX fallback, `"$5 and $10"` prices, wide display math horizontal scroll, offline font rendering, user messages staying plain text).

## 3. Tests

- [x] 3.1 Add `src/components/chat/math/math.test.ts` covering valid inline and display rendering (`$…$`, `$$…$$`, `\(…\)`, `\[…\]`, Markdown characters inside math), invalid LaTeX source-text fallback, currency prices (`"$5 and $10"`, `"$5-$10"`, `"$5 and $x^2$"`), escaped `\$`, code blocks/spans, unfinished streaming delimiters, and `$`-prefixed Text Components. Verify with `npm test` and `npm run lint`.

## Workflow follow-up

- Add a plain-language line to `CHANGELOG.md` under "New" when finishing the change.
- Archive the change (`/openspec-archive-change`), syncing the `message-formatting` delta spec into `openspec/specs/message-formatting/spec.md`.
- Ask the user before committing, pushing, and opening a pull request from `feat/latex-math` into `dev` (`Closes #16`).
