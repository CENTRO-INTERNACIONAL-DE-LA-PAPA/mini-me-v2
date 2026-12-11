# Proposal: Tint Mini-Me-produced files and outputs in the Outline

## Why

In a Conversation with several Mini-Mes, the Outline panel lets users jump straight to any file, table, or chart, but every row under **Files** and **Tables and charts** renders identically in neutral grey. Users cannot tell at a glance which files they uploaded versus which Assets, tables, and charts each Mini-Me produced (issue #281).

## What changes

- **Capabilities affected:** `conversation-outline`, `message-formatting`
- Color **Files** rows created by a Mini-Me and **Tables and charts** rows produced by a Mini-Me with that Mini-Me's soft `tint` fill and `ink` accents (keeping user-uploaded Assets neutral).
- Color `#file` reference chips (in the composer, `#` picker, and messages) and message attachment chips for Mini-Me-created Assets with the producer Mini-Me's soft `tint` fill and 1px `edge` outline so they match the Outline while remaining distinct from borderless `@Mini-Me` pills.
- Add a leading table or chart icon in the producer Mini-Me's `ink` on **Tables and charts** rows, tint the leading `#` on Mini-Me-produced **Files** rows, and include the Mini-Me's name in parentheses in the row's hover tooltip.
- Attribute **Files** using the Project's stored `added_by` metadata (with immediate fallback to the replying Mini-Me for newly attached files), so Mini-Me-produced Assets stay attributed even when `#`-referenced in a later Conversation while user-uploaded Assets remain neutral even when a Mini-Me cites them.

## Out of scope

- Any protocol, Rust core, SQLite schema, or sidecar changes.
- Re-coloring the **Mini-Mes** group in the Outline (already identified by each Mini-Me's avatar).
- Changing how clicking an Outline entry scrolls or cycles through messages.
- Multi-Step Workflow layout in the main chat (#282) or comparing answers after `"Change"` (#283).

## External services, credentials, and cost

None.
