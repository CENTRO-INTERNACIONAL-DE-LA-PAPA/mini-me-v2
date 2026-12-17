---
name: add-interactive-component
description: Rules and steps for adding or changing a kind of Interactive Component in Mini-Me (a rich element below a reply, such as a table, chart or source cards). Load when a task touches src/components/interactive or the data an adapter or tool shows there.
---

# Interactive Components

Each kind is hand-coded in the UI; Traits only send data, never UI code.

- `preview`: what the UI shows, at most 2 MiB.
- Source file (`source_asset_id`): the full data, which Traits read with `read_file`. Data that
  isn't the user's (papers, profiles) is saved hidden.
- `text`: plain-text fallback, shown when there's no renderer or it fails.
- Traits add tables, charts, images and documents through their tools (`show_table`, `show_chart`,
  `show_image`, `write_document`), and provider kinds through `show_results` from their own adapter.
- `approval`, `hand-off`, `code-run` and `code-output` are core-only (`CORE_KINDS` in
  `conversations/components.rs`); the core refuses them from Traits.

## Adding a kind

1. Write `src/components/interactive/<kind>.tsx` exporting `renderers` (`{ 1: MyKind }`) and each
   version's `preview` types.
2. Add it to `catalogue.ts`.
3. Build the same `preview` shape in Python where it is shown. The core doesn't check the shape;
   adapter and renderer must agree.
4. Save the source file first, then show the component once the preview is complete. Components
   are never updated after they're added.
5. Build it on `ComponentCard` and `DESIGN.md`; open links through `interactive/links.ts`
   (`http(s)` only).

No protocol or database change is needed.

## Changing a kind

Stored replies keep their version forever. If old data still fits, keep the version and treat new
fields as optional. Otherwise add a new version to `renderers` and keep the old ones.
