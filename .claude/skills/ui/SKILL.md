---
name: ui
description: How Mini-Me's interface is built - DESIGN.md, Tailwind, shadcn/ui, theme tokens, Mini-Me colours, shared components, app icons, and the limits of a UI request. Load before changing anything under src/components, src/index.css, src-tauri/icons or DESIGN.md, and before building from a mockup or screenshot.
---

# UI

`DESIGN.md` is the design system. Stack: Tailwind CSS v4, shadcn/ui on Base UI (not Radix),
Observable Plot for charts (d3 only where Plot can't, such as zoom or brushing), plain React
tables.

## Rules

- Every visual choice follows a `DESIGN.md` rule, or is raised as a change to `DESIGN.md`. List
  each choice with its rule before building.
- A mockup or screenshot is inspiration, not a spec. Don't copy it or invent details from it. The
  app's names win over a design's names (the design's "Drive" is Files).
- Reuse a component before writing one: shadcn first, custom only when nothing fits.
- Reuse the value already used for the same role (height, padding, gap, radius, icon size).
  Propose aligning near-duplicates.
- Stock Tailwind classes only (`rounded-xl`, `gap-4`), no `px-[22px]`, no redefined scale. Named
  text roles (`text-meta`, `text-ui`, …) stay.
- Colours only from the tokens in `src/index.css`. A Mini-Me's or Trait's colour only where
  `DESIGN.md` allows. Light theme only.
- Never join details with a middle dot, bullet or slash; use `MetaParts`.
- Failure messages speak as the Mini-Me ("I couldn't …") and don't name the model unless the
  problem is that model's.
- Styles must work in WebView2 (Windows), WebKit (macOS) and WebKitGTK (Linux). Fonts are bundled.
- A UI request uses data the frontend already has. If it needs a new field, query or command, ask
  first and offer the frontend-only version.
- UI components get no tests.

## Where things are

| What | Where |
|---|---|
| Tokens (palette, roles) | top of `:root` in `src/index.css`. A new text token is also registered in `src/lib/utils.ts`, or `cn()` drops it |
| Mini-Me colours | `src/components/minime/miniMeColors.ts` derives `wash` and `edge`. `surfaceStyle(colors)` sets `--mm-*`; inside it use `bg-wash`, `bg-tint`, `border-edge`, `text-mm-ink` |
| shadcn components | `src/components/ui/`. Add with the shadcn CLI, then restyle to `DESIGN.md` |
| Shared pieces | `MiniMeSurface` (Mini-Me card), `AccountCard` (Settings card), `MiniMePill` (name tag), `ReferenceChip` (files, tables, charts), `MetaParts` (details apart by a gap), `shell/Sheet.tsx`, `shell/SectionPage.tsx`, `EditorHeader` in `library/LibraryParts.tsx` |
| Trait icons | `src/lib/traitIcons.ts` |
| Reference screens | Claude Design project: `Mini-Me Screens.dc.html` (Floating sheets, F01-F15), `Mini-Me Glyph.dc.html` (avatar), `Mini-Me Brand.dc.html` |

## App icons

`src-tauri/icons/app-icon.svg` (release, full bleed) and `app-icon-canary.svg` (Canary, artwork
inset to 824px on the 1024px canvas). Regenerate, keeping only the files the configs list:

```bash
npx tauri icon src-tauri/icons/app-icon.svg
npx tauri icon src-tauri/icons/app-icon-canary.svg --output src-tauri/icons/canary
```
