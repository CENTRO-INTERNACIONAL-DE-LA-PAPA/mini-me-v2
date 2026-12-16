# Proposal

## Why

Research replies from Mini-Mes (statistical models, experimental designs, sample-size formulas) often include LaTeX math (`$x^2$`, `$$\frac{a}{b}$$`, `\(x^2\)`, `\[\frac{a}{b}\]`), which currently renders as raw source text in replies and opened Step outputs (#16). Rendering math cleanly offline makes scientific replies readable without sending anything over the network.

## What Changes

- **LaTeX math in replies and Step outputs.** Inline math (`$…$`, `\(…\)`) and display math (`$$…$$`, `\[…\]`) in Mini-Me replies and opened Trait Step outputs render as formatted math using KaTeX with bundled local fonts (no CDN requests).
- **Currency and plain-text safety.** Single-dollar inline math uses Pandoc-style flanking rules so currency expressions such as `"$5 and $10"` stay plain text rather than being parsed as math.
- **Graceful fallback for invalid LaTeX.** Any formula that KaTeX fails to parse is shown as its original source text (including its delimiters) in neutral text colour, without breaking the rest of the reply or crashing rendering.
- **Design guide update.** `DESIGN.md` §4 records KaTeX's bundled math font families as an explicit exception to the two-font limit, restricted to rendered mathematical formulas.

## Capabilities

### New Capabilities

(None.)

### Modified Capabilities

- `message-formatting`: Mini-Me replies and opened Trait Step outputs render inline and display LaTeX math offline, protect currency amounts like `"$5 and $10"` from being mistaken for math, and fall back to showing original source text when LaTeX fails to parse.

## Out of scope

- Math rendering in the user's own messages, system messages, and Interactive Components.
- Editing math or interactive math inputs.
- Changes to Quarto `.qmd` document rendering (Quarto already compiles LaTeX math via Pandoc and Typst).
- Closing unfinished math delimiters while a reply streams.
- Interactive LaTeX extensions that execute scripts or fetch remote resources (KaTeX `trust` remains disabled).

## Impact

- **UI:** `src/components/chat/Markdown.tsx` gains math parsing and KaTeX rendering (backed by a small pure helper module under `src/components/chat/` for delimiter handling, KaTeX rendering, and source-text fallback), plus KaTeX stylesheet/font bundling and minimal CSS layout rules in `src/index.css`.
- **Docs:** `DESIGN.md` §4 (Typography) records the bundled math font exception.
- **Tests:** Focused Vitest unit tests covering valid inline/display math rendering, invalid LaTeX source-text fallback, and currency/delimiter edge cases (guarding against malformed model output).
- **Dependencies:** `katex` (JavaScript + CSS + bundled `.woff2` math fonts, MIT-licensed, offline, works in WebView2, WebKit, and WebKitGTK) and `remark-math` (or unified/hast helpers as detailed in `design.md`). No Rust or Python sidecar changes.
- **No new external service, credential, or cost.**
- Closes #16.
