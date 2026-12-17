# Design

## Context

See `proposal.md` for motivation and scope.

- `src/components/chat/Markdown.tsx` renders every Mini-Me reply (`MessageItem.tsx`), opened
  Trait Step output (`MessageItem.tsx`, `SidePanels.tsx`), and release notes
  (`WhatsNewView.tsx`) using `react-markdown` with `remark-gfm`, a local `htmlAsText` remark
  plugin, and `remark-breaks`. User messages, system messages, and Interactive Components do
  not use `Markdown`.
- `src/protocol/references.ts` (`markdownSource`) rewrites each Text Component span into
  `[escapedLabel](ref:N)` before `Markdown` parses it. Interactive Component Text Components
  carry labels starting with `$` (for example `$trial`).
- `DESIGN.md` §4 limits the UI to two bundled font families (Source Serif 4 / Plantin and
  Schibsted Grotesk) and forbids CDN font loads. `src/main.tsx` imports third-party stylesheets
  before `./index.css`.
- The UI runs in WebView2 (Windows), WebKit (macOS), and WebKitGTK (Linux).

## Goals / Non-Goals

**Goals:**
- Render inline (`$…$`, `\(…\)`) and display (`$$…$$`, `\[…\]`) LaTeX math offline inside
  `Markdown` with bundled fonts and zero network access.
- Prevent currency expressions (`"$5 and $10"`, `"$5-$10"`, `"$5 and $x^2$"`) and `$`-prefixed
  Text Components (`$trial`) from being parsed as math.
- Preserve Markdown special characters inside math (`_`, `*`, `\\`, `<y>`) so CommonMark never
  corrupts formulas.
- Fall back to the exact original source text (including delimiters) in neutral text colour
  when KaTeX fails to parse a formula, with zero `dangerouslySetInnerHTML`.

**Non-Goals:**
- Any Rust core or Python sidecar changes (this is strictly UI presentation).
- Math rendering in user messages, system messages, Interactive Components, or Quarto `.qmd`
  documents (Quarto already compiles LaTeX math through Pandoc and Typst).
- Custom LaTeX macro definitions shared across messages or untrusted LaTeX commands (`\href`,
  `\url`, `\includegraphics`, HTML injection).

## Decisions

### 1. UI-only ownership

Math formatting is pure presentation of reply and Step output text, so the React UI (`src/`)
owns all of it. Neither the Rust core nor the Python sidecar changes, and no durable state or
protocol events are affected.

### 2. Render with KaTeX and bundled local fonts

Add `katex` (MIT, which ships its own TypeScript declarations) and `hast-util-from-html-isomorphic`
(MIT). `katex/dist/katex.min.css` is imported in `src/main.tsx` before `./index.css`, so Vite
bundles KaTeX's stylesheet and font files directly into the app assets with no CDN requests.
KaTeX renders synchronously to HTML+MathML and works identically across WebView2, WebKit, and
WebKitGTK without native code or system prerequisites.

- **Why KaTeX over MathJax:** KaTeX is much smaller and faster during streaming re-renders,
  keeps selectable/accessible HTML+MathML output, and is already anticipated by #16 and the
  original Markdown design. MathJax SVG would avoid extra font files but is heavier and slower
  to re-render while tokens stream.
- **DESIGN.md font exception:** `DESIGN.md` §4 records KaTeX's bundled math font families as an
  explicit exception to the two-family rule, restricted to rendered mathematical formulas.
- **Safety options:** KaTeX is always called with `throwOnError: true`, `trust: false`,
  `strict: "ignore"`, and `maxExpand: 1000`. `trust: false` blocks `\href`, `\url`,
  `\includegraphics`, and raw HTML commands so math can never trigger network requests or
  inject links/HTML.
- **No `dangerouslySetInnerHTML`:** KaTeX's rendered HTML string is parsed into HAST nodes via
  `hast-util-from-html-isomorphic` inside a rehype plugin, preserving `Markdown.tsx`'s guarantee
  that everything renders as React elements.

### 3. Pre-pass math extraction with Pandoc single-dollar rules

Instead of using `remark-math` + `rehype-katex`, a dedicated pure folder
`src/components/chat/math/` (`markdownScan.ts`, `extract.ts`, `rehype.ts` with one-way
dependencies) handles extraction and rehype rendering:

- **Why not `remark-math` + `rehype-katex`:**
  1. `remark-math` does not support `\(…\)` or `\[…\]`.
  2. `remark-math` with `singleDollarTextMath: true` misparses `"$5 and $10"` and `"$5 and $x^2$"`
     as math because it lacks Pandoc's flanking rules.
  3. `rehype-katex` strips delimiters on error and renders `.katex-error` in `#cc0000` red rather
     than preserving the original source text in neutral colour.
- **How `extractMath(source)` works:**
  1. Runs after `markdownSource(content, textComponents)`. `markdownSource` additionally escapes
     `$` as `\$` inside generated `[label](ref:N)` link labels (safe because `TextComponentChip`
     renders `reference.label`), preventing `$`-prefixed Text Components like `$trial` from
     ever colliding with inline math delimiters.
  2. Scans `source` linearly, skipping fenced code blocks (```` ``` ```` / `~~~`), inline code
     spans (matching backtick run length), and escaped delimiters (`\$`, `\\(`, `\\[`, counting
     preceding backslashes so `\\$` is an escaped backslash before a real `$`).
  3. Recognises four closed delimiter pairs:
     - Display `$$…$$` and `\[…\]` (single-line or multi-line; when inside a blockquote, leading
       `>` markers on continuation lines are stripped from the LaTeX payload while keeping the
       original raw slice for fallback).
     - Inline `\(…\)` (may include surrounding spaces; does not cross blank lines `\n\n`).
     - Inline `$…$` following Pandoc's `tex_math_dollars` rules: opening `$` not followed by
       whitespace (` `, `\t`, `\n`), closing `$` not preceded by whitespace and not followed by
       an ASCII digit (`0-9`), single-line only, and no unescaped `$` inside. When scanning
       from a candidate opening `$` hits another unescaped `$` that is not a valid closing
       delimiter (for example `$5 and $x^2$`), the first `$` is abandoned as literal text and
       scanning resumes from the second `$`, so `$5` stays text and `$x^2$` renders as math.
  4. Replaces each matched span with an internal Private Use Area placeholder token
     (`\uE000MATH<index>\uE001`, choosing a non-colliding marker if the input already contains
     `\uE000`) and stores `{ latex, raw, display }` in an array. Because the placeholder is
     ordinary text, CommonMark never mangles `_`, `*`, `\\`, or `<y>` inside the formula, and
     math works cleanly inside bold, headings, lists, blockquotes, tables, and links.
  5. Unclosed delimiters while streaming are not matched and stay untouched as typed.
- **How `rehypeMath(formulas)` works:**
  1. When `formulas` is empty, `Markdown.tsx` passes no rehype plugin at all (zero cost for
     non-math replies).
  2. Walks HAST text nodes, splitting on placeholders. For each formula, calls
     `katex.renderToString(latex, { displayMode: display, throwOnError: true, trust: false, strict: "ignore", maxExpand: 1000 })`.
  3. On success, parses the returned HTML with `hast-util-from-html-isomorphic` and splices the
     resulting HAST nodes in place. For display math adjacent to `<br>` nodes inserted by
     `remark-breaks` inside a paragraph, drops the directly adjacent `<br>` so display blocks
     do not get double vertical gaps.
  4. On any error (`ParseError` or otherwise), splices a plain HAST text node `{ type: "text",
     value: formula.raw }`, rendering the exact original source with its delimiters in the
     surrounding text colour.

### 4. Styling in `src/index.css`

Keep KaTeX's bundled CSS unmodified and add minimal layout rules in `src/index.css`:
- `.katex { overflow-wrap: normal; }` so `Markdown.tsx`'s `wrap-anywhere` utility does not
  split glyphs inside rendered formulas.
- `.katex-display { overflow-x: auto; overflow-y: hidden; margin: 0.75em 0; padding: 0.125em 0; }`
  so wide equations scroll horizontally inside reply cards and Step outputs without clipping
  tall operators.
- Colour is inherited from the surrounding container (`text-foreground` in replies, `text-ink-2`
  in side-panel Step outputs), staying strictly within `DESIGN.md`'s palette.

### 5. Unit tests

Per `.claude/skills/testing/SKILL.md` rule #3 (crashes or malformed model answers), add one
focused Vitest suite `src/components/chat/math/math.test.ts` testing the pure parsing and rendering
pipeline (no React DOM rendering):
- Valid inline (`$…$`, `\(…\)`) and display (`$$…$$`, `\[…\]`) formulas, including Markdown
  characters (`_`, `\\`, `<y>`) inside math and multi-line blocks (aligned with Quarto `.qmd`
  `$…$` / `$$…$$` conventions).
- Invalid LaTeX (inline and display) falling back cleanly to original source text with
  delimiters while valid math and surrounding text still render.
- Currency protection (`"$5 and $10"`, `"$5-$10"`, `"$5 and $x^2$"`, `"100$ and 200$"`), escaped
  `\$`, code spans/blocks, unfinished streaming delimiters, and `$`-prefixed Text Components
  via `markdownSource`.

## Risks / Trade-offs

- **Bundle size of KaTeX fonts** → `katex/dist/katex.min.css` references `.woff2`, `.woff`, and
  `.ttf` font files (~1.5 MB uncompressed total in `dist/assets/`). All three target webviews
  load `.woff2` (~260 KB) at runtime; keeping the upstream stylesheet avoids fragile manual
  `@font-face` maintenance across KaTeX upgrades. Can be trimmed later if installer size
  becomes a concern.
- **Indented (4-space) code blocks** → The pre-pass skips fenced code blocks and inline code
  spans, not 4-space indented code blocks. Mini-Me replies use fenced blocks; indented code
  containing `$…$` is rare and acceptable.
- **Single-dollar spacing (`$ x^2 $`)** → Under Pandoc's `tex_math_dollars` rule (which also
  matches Quarto `.qmd` behaviour), spaces immediately inside single `$…$` prevent it from
  being treated as math so currency patterns stay safe. Display `$$ … $$`, `\( … \)`, and
  `\[ … \]` allow surrounding spaces.
- **Third-party notices** → Both `katex` and `hast-util-from-html-isomorphic` are MIT-licensed
  production dependencies, so `scripts/third-party.mjs` will include them automatically on the
  next release build.
