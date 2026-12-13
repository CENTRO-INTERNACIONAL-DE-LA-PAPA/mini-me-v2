# Design

## Context

This design builds on the architecture verified across all three processes on `dev`:

- **Event protocol & persistence:** `src-tauri/src/protocol.rs` defines `ENVELOPE_VERSION = 1`,
  `EventKind`, `Message` and `MessageView` (mirrored in `src/protocol/types.ts` and
  `src/protocol/eventStore.ts`). `src-tauri/src/projects/db.rs` is at `SCHEMA_VERSION = 15`
  with `PRAGMA foreign_keys = true`. `src-tauri/src/projects/store.rs` projects events into
  tables in `apply_projection` and loads `MessageView` lists in `message_views` (loading child
  tables like `reactions`, `components` and `message_steps` per Conversation).
  `src-tauri/src/conversations.rs` deletes child tables explicitly in `delete_rows` before
  deleting from `messages`, and resolves `step_index` via `state.latest_step_index(message_id,
  step_id)`. Shared fixtures (`src-tauri/fixtures/events.json`, `replay.json`,
  `sidecar-frames.json`) keep Rust, the UI and the sidecar in sync.
- **Sidecar link & runs:** `SIDECAR_PROTOCOL = 24` (`src-tauri/src/sidecar/link.rs` and
  `sidecar/src/mini_me_sidecar/link.py`). `Runs::handle` in `src-tauri/src/sidecar/runs.rs`
  processes fire-and-forget frames (`run.delta`, `run.progress`, `run.debug`, `step.started`,
  `step.completed`) inline on the reader thread, while `core.request` (`component.add`,
  `asset.write`, etc.) runs on a worker thread and sends `core.response` once committed.
  `run.calls` maps each active `call_id` to `(step_id, CallKind)` from `step.started` until
  `step.completed`.
- **Sidecar adapters & Tools:**
  - All thirteen data Traits live under `sidecar/src/mini_me_sidecar/adapters/data/` and share
    table loading (`tables.py`) and reply/component helpers (`replies.py`). `ctx.component`,
    `tools/tables.py:show_frame`, `tools/components.py:show_chart` and `show_results` already
    return `component_id: str` once `component.add` commits.
  - Both the `prompt` adapter (`adapters/prompt.py`) and the `code` adapter (`adapters/code.py`)
    execute every model-chosen Tool through `adapters/model_chat.py:run_tool`, where each Tool
    returns a structured Python `dict` before JSON serialization.
  - Asta (`adapters/asta.py`) and Dataverse (`adapters/dataverse.py`) run their lookups directly
    through `CallContext`.
- **React UI:**
  - `ComponentCard` (`src/components/interactive/ComponentCard.tsx`) renders a white bordered
    card with optional `title`, `actions`, hairline-separated body and `footer`. `TableView`
    (`table.tsx`) and `ChartView` (`chart.tsx`) pass header actions (`FeatureButton`, `ItemMenu`)
    to `ComponentCard`.
  - `FeaturingProvider` (`src/components/interactive/featuring.tsx`) supplies Conversation-wide
    behaviour to Interactive Components via React context so non-Conversation callers (such as
    the Project Overview) degrade cleanly without expanding `RendererProps` for every kind.
  - `MessageItem` (`src/components/chat/MessageItem.tsx`) wraps each reply in `<MiniMeSurface>`
    and renders `[DEBUG] AI` (`ReplyDebugBlock`) outside it. `StepsPanel`
    (`src/components/chat/SidePanels.tsx`) renders `<StepComponents>` inside the Workflow
    timeline tool sheet.
  - `Composer` (`src/components/chat/Composer.tsx`) is a TipTap editor with `ReferenceNode`
    (inserting `@<Mini-Me>` via `miniMeTarget(miniMe)` from `src/protocol/references.ts`),
    `UndoRedo`, and `ComposerHandle` exposed to `ChatView` via `ref`.

## Goals / Non-Goals

**Goals:**
- Give scientists an immediate, plain-language explanation of how any `table`, `chart` or reply
  was produced, without enabling Developer mode or reading raw prompts or JSON.
- Surface deterministic defaults and fallbacks as visible assumptions with a one-click
  `"Change"` path into a pre-filled follow-up message.
- Keep one event protocol everywhere, durable state solely in the Rust core's `project.sqlite`,
  and provider specifics behind the sidecar's Trait adapter interface.
- Keep `MessageItem` memoization and replay parity intact, with zero new dependencies.

**Non-Goals:**
- Editing or mutating past logic entries or re-running a past reply in place.
- Asking AI models to self-report assumptions through a new LLM Tool.
- Replacing `[DEBUG] AI`, `[DEBUG] Jev`, `WorkflowProgress` or `"Show code"`.

## Decisions

### Settled with the user

1. **Branch:** develop on `feat/show-logic`, branched from `dev` (leaving other feature
   branches untouched).
2. **Persistence & protocol:** add a new typed event in the shared event protocol, a matching
   sidecar link frame, a SQLite schema migration (`SCHEMA_VERSION` 15 → 16), and full replay
   support, preserving "One event protocol everywhere".
3. **Coverage across Traits:**
   - **Data Traits** (*Profile Data*, *Validate Data*, *Clean Data*, *Join Data*, *Plot*,
     Exploratory Data Analysis Traits, Diagnostic Analytics Traits): emit deterministic
     plain-language logic entries from Python (files read, rows/columns, actions/changes/matches,
     omitted rows) and deterministic assumptions whenever applying defaults or fallbacks
     (default Excel sheet, fallback table without `#`, default `left` join, largest reference
     group, default `mean` aggregate, omitted missing rows, `k` chosen by silhouette score).
   - **Prompt and code Traits** (*Assist*, *Summarize*, *Run Python*, and any future `prompt` or
     `code` Trait): automatically record each Tool call (`read_file`, `read_component`,
     `save_file`, `show_table`, `show_image`, `write_document`, `suggest`, `hand_off`,
     `run_python`) as a short plain-language entry, never raw prompts or raw JSON.
   - **Asta and Dataverse Traits** (*Find Papers*, *Theorize*, *Search CIP Dataverse*): record
     their search or lookup entry and result count.
4. **`"Change"` action:** clicking `"Change"` on a stated assumption pre-fills and focuses the
   composer with `@<Mini-Me>` and an editable correction draft so the user can edit, attach or
   reference files, and send a follow-up message.
5. **Placement & default state:**
   - On `table` and `chart` cards (`ComponentCard` header actions): `"Show logic"` / `"Hide
     logic"` toggle showing `"How <Mini-Me> got here"` with only the numbered entries and
     assumption(s) that produced that component.
   - Under the reply (inside `MiniMeSurface`, distinct from `[DEBUG] AI`): `"Show logic"` /
     `"Hide logic"` toggle showing the full sequence of entries and assumptions for the reply,
     shown only when the reply recorded at least one entry.
   - Both panels start collapsed by default.
6. **Out of scope:** editing past entries; showing raw prompts or raw model output; a
   `state_assumption` LLM Tool.
7. **Deterministic correction drafts (1A):** `"assumption"` entries carry an optional
   `correction` string emitted deterministically by Python with zero LLM calls (falling back in
   the UI to `"Instead of \"<text>\", "` when absent).
8. **Assumptions layout (2A):** `"How <Mini-Me> got here"` lists numbered `"action"` entries
   first, followed by tinted `"assumption"` block(s) (using the Mini-Me's `tint` and `ink`)
   each with `"Assumed"` and a `"Change"` button.
9. **Multi-Step Workflow replies (3A):** in the reply-level `"Show logic"` view of a multi-Step
   Workflow, entries group by Step run (labelled with each Step's name) when viewing the whole
   reply and filter to the selected Step run when a Step is selected in Workflow progress.
10. **Project Overview featured cards (4A):** omit `"Show logic"` on the Project Overview's
    featured component card (matching `"Feature on Overview"`), since there is no composer on
    the Overview for `"Change"`.
11. **Prompt and code Tool-call linking (5A):** emit each Tool call's logic entry immediately
    as it finishes; `show_table` links its entry (and any defaulted Excel sheet assumption when
    showing an Excel Asset) to its `component_id`, while other Tools (`read_file`, `run_python`,
    etc.) stay reply-level.
12. **Event and storage placement (6A):** place `logic: Vec<LogicEntry>` on `MessageView`
    (mirroring `reactions`), persisted via event `logic.added`, sidecar frame `run.logic`, and
    SQLite table `message_logic`, keeping `message.created`, user messages and
    `RunContext.message` untouched.
13. **Expanded logic band placement in cards (7A):** place `"Show logic"` / `"Hide logic"` in
    `ComponentCard`'s header `actions` beside the pin and `"…"` menu, and render the expanded
    `"How <Mini-Me> got here"` band directly below the card header (above the table/chart body)
    with a hairline divider.

### Process ownership and architecture

14. **Who owns what:**
   - **Rust core:** owns the `logic.added` event schema, `message_logic` SQLite table and
     migration 15 → 16, validation of `run.logic` frames (active run, `step_index` resolution
     from `call_id`, checking that every `component_id` belongs to the reply's `message_id`,
     bounded text length), persistence before delivery, `open_conversation` loading, and
     deletion cleanup in `conversations::delete_rows`. Holds all durable state inside
     `project.sqlite` within the Project folder.
   - **Python sidecar:** holds no durable state. Exposes `ctx.logic(kind, text, *,
     component_ids=(), correction=None)` on `CallContext` to emit `run.logic` frames over the
     link. Each adapter owns its own plain-language wording behind the Trait adapter interface:
     data adapters emit deterministic actions/assumptions, `model_chat.py` auto-records Tool
     calls for all `prompt` and `code` Traits in one shared place, and Asta/Dataverse adapters
     record their searches. `secret.get` is never recorded.
   - **React UI:** owns event folding in `eventStore.ts`, collapsible toggle state (ephemeral
     UI state, never persisted), the shared `LogicPanel` and `LogicToggle` components styled
     strictly to `DESIGN.md`, `ReplyLogicContext` and `ComposerDraftContext`, and `prefill` on
     `ComposerHandle`.

15. **Event and frame shapes:**
   - **Event `logic.added`** in `src-tauri/src/protocol.rs` and `src/protocol/types.ts`:
     ```json
     {
       "message_id": "<uuid>",
       "entry": {
         "kind": "action" | "assumption",
         "text": "<plain-language text>",
         "correction": "<optional editable draft, omitted when absent>",
         "component_ids": ["<component-uuid>"],
         "step_index": 0
       }
     }
     ```
     `LogicEntry` uses `#[serde(default, skip_serializing_if = "Option::is_none")]` for both
     `correction` and `step_index` (matching `Component.step_index`). `LogicEntry` is placed on
     `MessageView` (`logic: Vec<LogicEntry>`, alongside `reactions`), not on `Message`, so
     `message.created`, user messages, `RunContext.message` and history payloads stay unchanged
     and lean.
   - **SQLite migration 16** in `src-tauri/src/projects/db.rs`:
     ```sql
     CREATE TABLE message_logic (
         message_id     TEXT NOT NULL REFERENCES messages(id),
         position       INTEGER NOT NULL,
         kind           TEXT NOT NULL,
         text           TEXT NOT NULL,
         correction     TEXT,
         component_ids  TEXT NOT NULL,
         step_index     INTEGER,
         PRIMARY KEY (message_id, position)
     );
     ```
     `component_ids` is stored as a JSON array of UUID strings (`"[]"` when empty). `position`
     starts at 0 per message and increases by 1 with each `logic.added` event.
     `conversations::delete_rows` adds `DELETE FROM message_logic WHERE message_id IN (...)`
     before deleting from `messages` so `PRAGMA foreign_keys = true` holds.
   - **Sidecar frame `run.logic`** (`SIDECAR_PROTOCOL = 25`):
     ```json
     {
       "type": "run.logic",
       "run_id": "<uuid>",
       "call_id": "<uuid or null>",
       "kind": "action" | "assumption",
       "text": "<plain-language text>",
       "correction": "<optional string, omitted when absent>",
       "component_ids": ["<component-uuid>"]
     }
     ```
     `SidecarFrame::RunLogic` marks `correction` with
     `#[serde(default, skip_serializing_if = "Option::is_none")]`, and Python omits `correction`
     when `None`; `src-tauri/fixtures/sidecar-frames.json` holds both an `"action"` frame
     (without `correction`) and an `"assumption"` frame (with `correction`) so Rust round-trip
     and Python `SentFrames` checks both pass. Why a frame rather than a `core.request`: recording logic needs no response, avoids
     spawning a thread per entry in `Runs::handle`, and executes inline on the link reader
     thread in strict FIFO order relative to `step.started`, `step.completed` and `run.done`.
     Because Python `await`s `component.add` (`core.request`) before receiving `component_id`,
     the component row is already committed in `project.sqlite` before any subsequent
     `run.logic` carrying that `component_id` reaches the reader thread.
   - **Core validation on `run.logic`:** ignores frames for runs that are not open, trims `text`
     and ignores empty entries (truncating or rejecting entries over 2,000 characters), drops
     any `component_id` that does not exist on the same `message_id` (preventing cross-message
     or cross-Project references), and resolves `step_index` via `run.calls.get(&call_id)` →
     `state.latest_step_index(message_id, step_id)` so looped and parallel Workflow Steps map
     to their exact Step run index (including across `run.paused` / `run.resume`).

16. **Linking data Trait logic entries to `component_id`s without duplication:**
   - Data Traits read tables and apply defaults before any Interactive Component exists, and a
     single Trait call often emits several components (*Clean Data*: 2 tables; *Plot*: N
     charts; *Compare Groups*: 1 table + 2 charts; *Find Correlations*: 1 table + 4 charts;
     *Profile Data* / *Validate Data*: 1 table per file).
   - Carrying `component_ids: list[str]` on each `LogicEntry` lets a shared entry (such as
     `"Read field_trial.csv (240 rows, 12 columns)"` or `"Used Huancayo as the reference group
     (largest group, 84 rows)"`) attach to every component it produced without repeating the
     entry in the reply-level logic view, while per-component entries (such as one chart's
     omitted missing rows or one file's read entry) link only to their own component ID.
   - `_show_chart` and `_draw` in `adapters/data/replies.py` are updated to return `str | None`
     (the created `component_id`, or `None` on text fallback), matching `show_frame`.
   - A small per-call helper collects shared/per-component logic entries while the data Trait
     runs and flushes them right after the Trait's components are added (with a `finally` flush
     with `component_ids=[]` if the Trait finishes without components or fails after reading a
     table, so the user still sees which file was read). Because the UI already hides a
     finished Step's components until `step.completed` / `run.done`, emitting right after
     `component.add` has zero streaming-UX delay.
   - `Table` in `adapters/data/tables.py` already stores `sheets: list[str]`; add
     `sheet_defaulted: bool = False` for multi-sheet Excel files when the message named no
     sheet, so the default-sheet assumption is deterministic and never inferred by string
     matching.

17. **Auto-recording Tool calls in `adapters/model_chat.py`:**
    - `run_tool` (shared by `prompt` and `code` adapters, including *Assist*, *Summarize*,
      *Run Python* and any future code Traits) inspects the tool name, arguments and returned
      `dict` (or `ToolError`) and emits one concise plain-language `"action"` entry via
      `ctx.logic(...)`.
    - Asset names for `suggest` and `run_python` inputs are resolved from the Conversation's
      results already fetched by `ctx.results()`.
    - `show_table` returns `component_id`, so its logic entry carries
      `component_ids=[component_id]` (and when `show_table` reads a multi-sheet Excel file
      without a named sheet, it also emits the default-sheet `"assumption"` linked to
      `[component_id]`).
    - When `read_file` reads a multi-sheet Excel file with its default first sheet, it also
      emits a reply-level default-sheet `"assumption"`.
    - Tool summaries follow `DESIGN.md §2` (sentence case, secondary details in parentheses, no
      separator glyphs, never raw JSON, raw code, raw prompts or secrets).

18. **UI composition and TipTap `"Change"` pre-fill:**
    - Mirror `FeaturingProvider` (`src/components/interactive/featuring.tsx`): put
      `ComposerDraftContext`, `ReplyLogicContext`, `LogicPanel`, `ComponentLogicToggle` and
      `ComponentLogicBand` in `src/components/interactive/logic.tsx` so `interactive/` never
      imports from `chat/`. Provide `ComposerDraftContext` from `ChatView.tsx` (memoized with
      `useCallback` forwarding to `composer.current?.prefill(...)`) and `ReplyLogicContext`
      inside `MessageItem.tsx` and `StepsPanel` (`SidePanels.tsx`), supplying `{ logic, miniMe,
      miniMeName }`.
    - `TableView` (`table.tsx`) and `ChartView` (`chart.tsx`) stay decoupled from `MessageView`
      by reading `ReplyLogicContext` via a shared `ComponentLogicToggle` + `ComponentLogicBand`
      pair. Outside a Conversation (e.g. unit tests or Overview), context is `null` and nothing
      extra renders.
    - `MessageItem.tsx` renders `ReplyLogicSection` inside `<MiniMeSurface>` (below components
      and attachments, above `notes`, clearly inside the reply card and separate from
      `<ReplyDebugBlock>` outside the card) only when `visibleLogic.length > 0`.
    - `ComposerHandle` (`Composer.tsx`) gains `prefill(miniMe: MiniMe | undefined, text:
      string)`. Implementation:
      - Ensures `text` is non-empty (TipTap/ProseMirror rejects empty `{ type: "text", text: ""
        }` nodes; when `miniMe` is present, prefixes a leading space before `text`).
      - Inserts `[{ type: "reference", attrs: miniMeTarget(miniMe) }, { type: "text", text: " "
        + text }]` when `miniMe` is defined, or `[{ type: "text", text }]` when the reply's
        Mini-Me was deleted from the library.
      - Uses `editor.chain().focus().selectAll().insertContent(nodes).run()` instead of raw
        `setContent` so TipTap's `UndoRedo` extension preserves any unsent draft (`Ctrl+Z` /
        `Cmd+Z` restores it).
      - Because `draftFromDoc` reads the inserted `reference` node automatically, the composer
        adopts the Mini-Me's `edge` border, `ink` send button, and `"Asking <MiniMePill>"`
        automatically.
      - In `src/components/documents/CommentsSheet.tsx`, provide `ComposerDraftContext` wired to
        the thread `<Composer>` ref when `!detached && !thread.resolved` (matching
        `specs/reply-logic/spec.md` — `"Change"` appears whenever the view has a composer, and
        is automatically omitted on detached or resolved threads).
    - Visual styling strictly follows `DESIGN.md`:
      - Heading `"How <Mini-Me> got here"` in `text-ui font-medium text-foreground` (`§4`, not
        serif inside a card).
      - Toggle button: secondary or ghost pill (`size="xs"`, `aria-pressed={open}`,
        `aria-expanded={open}`), pressed in when open (`--well-hover` on white cards, Mini-Me
        `tint` on `MiniMeSurface`), never ink fill, no box shadows.
      - Assumptions: subtle Mini-Me `tint` fill with `ink` text (`§3`: warnings inside a reply
        use the Mini-Me's `tint` and `ink`), `"Assumed"` label, assumption text, and secondary
        `size="xs"` `"Change"` button.

19. **No new dependencies:** everything uses existing Rust crates (`serde`, `rusqlite`, `uuid`),
    Python standard library + existing sidecar packages, and existing React / Tailwind /
    shadcn / TipTap / Lucide packages across Windows, macOS and Linux.

## Risks / Trade-offs

- **[Deleting a Conversation with `foreign_keys = true`]** Forgetting `message_logic` in
  `conversations::delete_rows` would fail Conversation deletion with a SQLite FK error. →
  Covered explicitly by a Rust test deleting a Conversation that holds `message_logic` rows.
- **[Streaming vs replay drift]** Any mismatch between `store.rs::message_views` and
  `src/protocol/eventStore.ts` breaks `open_conversation` / replay parity. → Covered by
  extending `src-tauri/fixtures/events.json` and `replay.json`, tested in both Rust and Vitest.
- **[Sidecar frame drift]** Any field mismatch in `run.logic` breaks `SentFrames` in pytest or
  deserialization in Rust. → Covered by adding `run.logic` to
  `src-tauri/fixtures/sidecar-frames.json`, tested by both Rust and Python suites.
- **[`MessageItem` re-render churn]** Passing unstable callbacks into `MessageItem` or
  contexts would defeat `React.memo` during streaming. → Keep `ComposerDraftContext` callback
  stable via `useCallback` and `ReplyLogicContext` memoized via `useMemo`, and append
  `message.logic` immutably in `eventStore.ts` only for the target message.
- **[Overwriting an unsent draft on `"Change"`]** Clicking `"Change"` replaces the composer's
  current text. → Using `selectAll().insertContent(...)` keeps the prior draft on TipTap's undo
  stack (`Ctrl+Z` / `Cmd+Z`).
- **[Noisy wording in `"Show logic"`]** Verbose or technical Tool entries would feel like a
  debug log. → Keep every entry to one plain-language sentence following `DESIGN.md §2` and
  omit raw arguments, code, prompts and JSON.

## Open Questions

None. All design choices above have been confirmed by the user.
