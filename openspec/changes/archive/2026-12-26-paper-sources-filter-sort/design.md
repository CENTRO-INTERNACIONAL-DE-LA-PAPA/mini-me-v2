# Design

## Context

`paper-sources` currently exists only at version 1 (`{ papers }`), emitted by `FindPapers` in
`sidecar/src/mini_me_sidecar/adapters/asta.py` through `show_results` in
`sidecar/src/mini_me_sidecar/tools/components.py` and rendered by
`src/components/interactive/paper-sources.tsx`.

Inspection of the vendored `asta` package (`asta/literature/models.py`, `a2a_artifact.py`) and
Ai2's `asta-paper-finder` source (`libs/dcollection/ai2i/dcollection/interface/document.py`,
`agents/mabool/api/mabool/agents/common/computed_fields/relevance_types.py`) shows that Paper
Finder returns:
- Per-paper `relevance_score` / `relevanceScore` (`float`, typically `0.0`–`1.0`);
- Optional `relevance_judgement` / `relevanceJudgement` containing:
  - `relevance`: integer in `-1..3` (`3` Perfectly Relevant, `2` Highly Relevant, `1` Somewhat
    Relevant, `0` Not Relevant, `-1` unjudged);
  - `relevance_score` / `relevanceScore`: optional `float` (`0.0`–`1.0`);
  - `relevance_summary` / `relevanceSummary` / `summary`: optional short summary string;
  - `relevance_criteria_judgements` / `relevanceCriteriaJudgements` / `criteria`: optional list of
    `{ name, relevance }` judgements on the same `0..3` scale (or string labels). When a query has
    no extracted multi-criteria breakdown, Paper Finder may emit a single generic placeholder named
    `"Relevance Criterion"`.
- On simpler queries under `operation_mode="infer"`, Paper Finder may omit `relevance_judgement`
  altogether and return only `relevance_score` and `relevant_snippets`.

`src-tauri/src/projects/overview.rs` reads only `json_array_length(c.preview, '$.papers')` for
`paper-sources`, and `src-tauri/src/conversations/components.rs` accepts any positive integer
`version` without inspecting `preview`.

## Goals / Non-Goals

**Goals:**
- Preserve all Paper Finder relevance and per-criterion fields in `paper-sources` v2 and its hidden
  `papers.json` source Asset.
- Present criteria, sorting, and filtering inside a single calm, typographic banded
  `ComponentCard` that follows every `DESIGN.md` rule (no pill clutter inside paper rows, no extra
  wrapper card, no traffic-light colours, no drop shadows, no separator characters).
- Keep `paper-sources` v1 rendering identically for stored Projects, with zero Rust, protocol, or
  SQLite changes.

**Non-Goals:**
- Changing the Rust core, event protocol, or Project schema.
- Re-ranking papers locally with a user-configured LLM.
- Persisting UI sort/filter state across Conversation reloads.
- Changing *Theorize* or `ResultCard` (which remains used by `paper-sources` v1 and
  `dataset-results`).

## Process Ownership

- **Sidecar (`sidecar/src/mini_me_sidecar/`):** Owns all Asta Paper Finder specifics behind the
  `asta-paper-finder` adapter (`adapters/asta.py`): extracting `relevance`, `relevance_score`,
  per-paper `criteria`, and search-level `criteria` defensively across snake_case/camelCase wire
  keys, and passing `version=2` to `show_results` (`tools/components.py`).
- **UI (`src/components/interactive/paper-sources.tsx`):** Owns rendering `paper-sources` v1
  (unchanged) and v2 (single banded `ComponentCard`, sort/filter controls, criteria toggles,
  per-paper relevance and criteria display). Holds sort, relevance threshold, toggled criteria, and
  expanded/collapsed state locally in React.
- **Rust core (`src-tauri/src/`):** No code changes. Continues validating, persisting, replaying,
  and counting `$.papers` for Overview on `paper-sources` components of any version.

## Dependencies

No new dependencies in Rust, Python, or TypeScript. Works offline on Windows, macOS, and Linux
with existing bundled fonts, Lucide icons, and shadcn/ui Base UI components (`Select`, `Button`,
`Empty`, `MetaParts`, `ComponentCard`, `Hint`).

## Decisions

### D1. Version 2 preview shape and defensive extraction in the sidecar

`show_results` in `tools/components.py` gains an optional `version: int = 1` parameter (omitted by
`theories` and `dataset-results`, set to `2` by `FindPapers`) and forwards it to `add_component`.

`papers_data(papers)` in `adapters/asta.py` returns the v2 shape:

```json
{
  "criteria": ["Late blight resistance", "Wild potato species", "Field trials"],
  "papers": [
    {
      "title": "...",
      "authors": ["..."],
      "year": 2024,
      "venue": "...",
      "url": "https://...",
      "reason": "...",
      "relevance": 3,
      "relevance_score": 0.97,
      "criteria": [
        { "name": "Late blight resistance", "relevance": 3 },
        { "name": "Wild potato species", "relevance": 3 },
        { "name": "Field trials", "relevance": 3 }
      ]
    }
  ]
}
```

Extraction rules in `adapters/asta.py`:
- Accept both snake_case and camelCase keys (`relevance_judgement`/`relevanceJudgement`,
  `relevance_score`/`relevanceScore`, `relevance_criteria_judgements`/
  `relevanceCriteriaJudgements`/`criteria`) via the existing `_get` helper.
- Parse integer relevance levels `0..3` and also map Paper Finder's four string labels
  (`"Perfectly Relevant"` → 3, `"Highly Relevant"` → 2, `"Somewhat Relevant"` → 1,
  `"Not Relevant"` → 0) if ever returned as strings; treat `-1`, missing, or out-of-range values as
  `None`.
- Parse `relevance_score` as `float` (preferring `paper.relevance_score` / `relevanceScore`,
  falling back to `judgement.relevance_score` / `relevanceScore`).
- Collect top-level `criteria` in first-seen order across all kept papers (`<= MAX_SOURCES`). If
  the only criterion name across all papers is Paper Finder's generic fallback
  `"Relevance Criterion"`, omit it from top-level and per-paper `criteria` so the UI never displays
  a redundant `"Relevance Criterion"` row alongside overall relevance.
- Keep `papers` at the top level so `overview.rs`'s `json_array_length(c.preview, '$.papers')`
  keeps working with zero Rust changes.

### D2. Single banded `ComponentCard` layout for v2 (user decision: Option B)

Per user choice and `DESIGN.md` §7 ("Interactive Component card", matching `theories.tsx` and
`table.tsx`), `paper-sources` v2 renders inside a single white `ComponentCard` (`className="gap-0 p-0"`):

- **Top control band** (`border-b border-border px-4 py-3`, `flex flex-col gap-2`):
  - **Sort & relevance row** (`flex flex-wrap items-center gap-2`):
    - Sort `Select` (`size="sm"`, `DESIGN.md` §7 "Inputs"): `Sort by relevance` (default),
      `Newest first`, `Oldest first`, `Title (A–Z)`. Uses `Intl.Collator(undefined, { numeric: true, sensitivity: "base" })`
      for title order (matching `table.tsx`), places missing years last in both year directions, and
      preserves Paper Finder's original rank on ties.
    - Relevance filter `Select` (`size="sm"`, shown when at least one paper has `relevance` or
      `relevance_score`): `All relevance` (default), `Somewhat relevant and up` (`>= 1`),
      `Highly relevant and up` (`>= 2`), `Perfectly relevant only` (`>= 3`). When a paper has no
      integer `relevance` but has a `0..1` `relevance_score`, derive its level with Paper Finder's
      own thresholds (`> 0.99` → 3, `> 0.67` → 2, `> 0.25` → 1, else 0) so score-only searches are
      still filterable.
    - Filtered count (`ml-auto text-meta text-muted-foreground tabular-nums`, e.g.
      `Showing 3 of 14`): shown only when at least one filter is active (`DESIGN.md` §2 "Only what
      the screen doesn't already say").
  - **Criteria row** (shown only when top-level `criteria.length > 0`):
    - `text-meta text-muted-foreground` label `"Criteria"`, followed by one toggle button per
      criterion (`Button variant="secondary" size="xs" aria-pressed={active}`, with
      `[--card-edge:var(--border)]` on the container so unpressed white toggles keep their 1px
      `--border` hairline on the white card even inside `MiniMeSurface`, while pressed toggles drop
      their border and fill with `bg-pressed` per `DESIGN.md` §1.5 & §7).
    - Toggling one or more criteria filters to papers whose judgement for every toggled criterion is
      met (`relevance >= 2`).
- **Paper list body:**
  - Empty filter result renders shadcn `Empty` + `EmptyDescription` (`"No papers match these
    filters."`, `DESIGN.md` §7 "Empty state").
  - Otherwise shows the first `SHOWN_SOURCES` (5) matching papers (or all when expanded), each as an
    `<article className="flex flex-col gap-1 border-b border-border px-4 py-3.5 last:border-b-0">`:
    - Clickable title (`text-ui font-semibold text-foreground line-clamp-2 text-left`, `http(s)`
      checked via `webUrl` and `openLink`, with `Hint` tooltip).
    - Meta line using `MetaParts` (`text-meta text-muted-foreground`, no separator characters,
      `DESIGN.md` §2): relevance label first (`Perfectly relevant` in `text-mm-ink font-medium`,
      `Highly relevant` in `text-ink-2 font-medium`, `Somewhat relevant` / `Not relevant` in
      `text-muted-foreground`, or `Relevance N%` in `tabular-nums` when only `relevance_score` is
      present), followed by `byline(paper)`.
    - `paper.reason` clamped to 3 lines (`line-clamp-3 text-meta text-ink-2`).
    - Per-paper criteria line (only when `paper.criteria` is non-empty): plain inline row
      (`flex flex-wrap items-center gap-x-3 gap-y-1 pt-1 text-meta`, zero pill capsules) with 14px
      Lucide icons (`CheckIcon` in `text-foreground` for `>= 2`, `MinusIcon` in
      `text-muted-foreground` for `1`, `XIcon` in `text-muted-foreground opacity-60` for `0`), each
      with a `Hint` explaining the status (`Meets criterion`, `Partially meets criterion`,
      `Does not meet criterion`).
- **Footer band** (`ComponentCard` `footer`, shown when `filtered.length > SHOWN_SOURCES`):
  - `Button variant="secondary" size="sm"` with `[--card-edge:var(--border)]`:
    `Show all sources (${filtered.length})` / `Show fewer`.

### D3. Version 1 compatibility

`paper-sources.tsx` exports `renderers = { 1: PaperSourcesV1, 2: PaperSourcesV2 }`. `PaperSourcesV1`
keeps the exact existing v1 rendering (`ResultCard` stack + `Show all sources`).

### D4. Keeping `operation_mode="infer"`

*Find Papers* stays on `operation_mode="infer"` so simple queries remain fast (~30s) instead of
always paying diligent search latency (~3 min). Both full-judgement searches (levels + criteria) and
fast searches (score only) are supported cleanly in v2.

### D5. Sidecar unit test for untrusted Paper Finder payloads (user decision)

Add `sidecar/tests/test_asta.py` guarding Case 3 (*crashes on input we don't control*): mixed
snake_case/camelCase keys, missing or malformed `relevance_judgement`, unjudged `-1` levels,
non-finite or boolean scores, string criterion labels, and omission of a sole `"Relevance
Criterion"` placeholder. UI components receive no tests per `.claude/skills/testing/SKILL.md`.

## Risks / Trade-offs

- **[Live Paper Finder headless payload varies from Pydantic models]** → Defensive snake_case and
  camelCase key parsing plus string-or-int level parsing in `asta.py`, verified against a real
  multi-criteria search in Mini-Me Canary before archiving.
- **[Score-only fast searches return scores outside `0..1`]** → If `relevance_score` is outside
  `[0, 1]`, display the raw rounded number (e.g. `Relevance 2.4`) instead of a misleading
  percentage, and preserve numeric sort order.
- **[No persisted filter/sort state]** → Intentional and consistent with `table` and `chart`;
  reopening a Conversation restores Paper Finder's default relevance ranking.

## Open Questions

None.
