# Proposal

## Why

When a Mini-Me produces a table, a chart or a reply from files or searches, the user cannot
quickly see which inputs it read, what operations it ran, or which defaults it assumed when
the request left something open (such as picking the first Excel sheet, choosing a left join,
picking the largest reference group, or dropping rows with missing values). Developer mode's
`[DEBUG] AI` block shows raw prompts, model parameters and raw tool JSON, which is meant for
debugging rather than for a scientist checking a result.

This change (GitHub issue #52) adds a plain-language **"Show logic"** view on `table` and
`chart` Interactive Components and under replies that ran tools or data/search actions,
surfacing both what the Mini-Me did and any assumption it made, with a **"Change"** action to
correct an assumption in a follow-up message.

## What Changes

- **Typed logic entries in the shared event protocol:** a new persisted event `logic.added`
  records plain-language actions and stated assumptions produced during a reply, preserving
  "One event protocol everywhere". Opening a Conversation from stored state and replaying its
  events from sequence 1 produce the same logic entries.
- **SQLite migration (`SCHEMA_VERSION` 15 → 16):** a new `message_logic` table stores each
  reply's logic entries in order inside `project.sqlite`, and deleting a Conversation removes
  its logic entries alongside its messages, events, components and Steps.
- **Sidecar link frame (`SIDECAR_PROTOCOL` 24 → 25):** a fire-and-forget `run.logic` frame lets
  any Trait adapter send logic entries during an active call, with the Rust core resolving the
  current Workflow Step index and validating linked component IDs.
- **Deterministic coverage across Traits:**
  - **Data Traits** (*Profile Data*, *Validate Data*, *Clean Data*, *Join Data*, *Plot*,
    *Describe Variables*, *Find Correlations*, *Detect Outliers*, *Find Clusters*, *Compare
    Groups*, *Find Drivers*, *Check Confounders* and *Analyze Trends*) emit deterministic
    plain-language action entries (files read, rows/columns, checks, cleaning changes, join
    matches, omitted rows, saved outputs) and deterministic assumption entries whenever a
    default or fallback is applied (default Excel sheet, fallback table without `#`, default
    `left` join, largest reference group, default `mean` aggregate, omitted missing rows,
    cluster count chosen by silhouette score, default Pearson correlation, default 1.5 IQR
    threshold, k-means fallback over 20,000 rows).
  - **Prompt and code Traits** (*Assist*, *Summarize*, *Run Python* and any other Trait on the
    `prompt` or `code` adapter, including future code Traits) automatically record each Tool
    call (`read_file`, `read_component`, `save_file`, `show_table`, `show_image`,
    `write_document`, `suggest`, `hand_off`, `run_python`) as a short plain-language entry,
    never raw prompts, raw code, raw JSON or secrets. Replies that invoke no Tools record no
    logic entries.
  - **Asta and Dataverse Traits** (*Find Papers*, *Theorize*, *Search CIP Dataverse*) record
    their search or lookup query and result count.
- **"Show logic" on `table` and `chart` cards:** collapsed by default, a `"Show logic"` /
  `"Hide logic"` toggle in the card header reveals `"How <Mini-Me> got here"` with only the
  entries and assumptions that produced that component.
- **"Show logic" under the reply:** collapsed by default, inside the reply's Mini-Me card
  (distinct from Developer mode's `[DEBUG] AI` outside the card), shown only when the reply
  recorded at least one entry, revealing the full sequence of entries and assumptions for the
  reply.
- **"Change" on stated assumptions:** clicking `"Change"` on an assumption pre-fills and
  focuses the Conversation's composer with `@<Mini-Me>` and an editable correction draft so
  the user can edit, reference or attach files, and send a follow-up message.

## Capabilities

### New Capabilities

- `reply-logic`: plain-language logic entries and stated assumptions recorded for a reply and
  its `table`/`chart` Interactive Components, the `logic.added` event, the `"Show logic"` /
  `"Hide logic"` panels, and the `"Change"` composer pre-fill action.

### Modified Capabilities

- `event-protocol`: opening a Conversation from stored state includes each message's logic
  entries alongside its Interactive Components, Steps and reactions.
- `conversations`: `MessageView` carries `logic` entries rebuilt from `logic.added`, `run.logic`
  maps to `logic.added`, and deleting a Conversation deletes its logic entries.
- `trait-execution`: `run.logic` sidecar frame and link protocol version 25.
- `interactive-components`: `table` and `chart` cards offer `"Show logic"` / `"Hide logic"` in
  their header when logic entries are linked to them.
- `data-traits`: deterministic plain-language action and assumption entries emitted by all
  thirteen data Traits and linked to the `table` and `chart` components they produce.
- `tool-use`: automatic plain-language recording of every Tool call made by `prompt` and `code`
  Traits, with `show_table` entries linked to their `table` component.
- `asta`: *Find Papers* and *Theorize* record their search/lookup entry and result counts.
- `dataverse`: *Search CIP Dataverse* records its search query, year filters and dataset count.

## Out of scope

- Editing or deleting past logic entries (events remain immutable; corrections go in a new
  message).
- Showing raw prompts, raw AI model output, raw Tool JSON, or Python source code inside
  `"Show logic"` (those stay in `[DEBUG] AI` and `"Show code"`).
- Adding a `state_assumption` LLM Tool (assumptions are recorded deterministically by Python
  adapters when applying concrete defaults or fallbacks, never invented by free-form model
  calls).
- Logic entries for routing decisions by Jev or Workflow condition/loop branching (Workflow
  progress already shows branch outcomes, and `[DEBUG] Jev` holds routing diagnostics).

## Impact

- **Rust core:** `protocol.rs`, `projects/db.rs` (migration 15 → 16), `projects/store.rs`,
  `conversations.rs`, `sidecar/link.rs` (`SIDECAR_PROTOCOL = 25`), `sidecar/runs.rs`, and the
  shared protocol fixtures (`events.json`, `replay.json`, `sidecar-frames.json`).
- **Sidecar:** `link.py` (`PROTOCOL = 25`), `context.py` (`CallContext.logic`),
  `adapters/data/` (deterministic action/assumption emission and component ID linking),
  `adapters/model_chat.py` and `tools/` (automatic Tool-call recording), `adapters/asta.py`,
  and `adapters/dataverse.py`.
- **UI:** `protocol/types.ts`, `protocol/eventStore.ts`, `Composer.tsx` (`prefill` on
  `ComposerHandle`), a shared logic panel and context providers, `table.tsx`, `chart.tsx`,
  `MessageItem.tsx`, `ChatView.tsx`, and `SidePanels.tsx`.
- **No new dependency:** uses only existing Rust, Python and React/shadcn/TipTap packages on
  Windows, macOS and Linux, with no system-level prerequisites.
- **No new external service, credential or cost:** every logic entry is produced
  deterministically from work the Trait already performs, with zero extra AI model calls and
  zero network traffic.
