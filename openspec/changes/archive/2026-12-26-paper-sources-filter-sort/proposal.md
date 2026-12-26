# Proposal

## Why

The `paper-sources` Interactive Component currently lists *Find Papers* results in a fixed
order with only a single `reason` line, dropping the relevance score, relevance level, and
per-criterion judgements that Ai2 Paper Finder returns. Researchers reviewing long result lists
cannot tell which search criteria each paper met or narrow and sort the list to focus on the
strongest matches (issue #33).

## What Changes

- Carry Paper Finder's overall relevance score, relevance level (`0`–`3`), search-level criteria
  names, and per-paper criterion judgements into a new `paper-sources` version 2 preview and its
  hidden `papers.json` source Asset.
- Add a version 2 renderer for `paper-sources` as a single banded white `ComponentCard` (like
  `theories` and `table`), showing the search criteria once above the list as clickable filter
  toggles, sorting by relevance, year (newest or oldest) or title, filtering by minimum
  relevance and criteria met, and showing each paper's relevance level/score and per-criterion
  results in plain typography with 14px line icons.
- Keep the `paper-sources` version 1 renderer intact so stored replies in existing Projects
  continue to render unchanged.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `interactive-components`: Add `paper-sources` version 2 alongside version 1, defining its
  preview shape (`{ papers, criteria }`), banded card layout, search-level criteria bar,
  per-paper relevance and criteria display, UI-only sorting and filtering, and continued version
  1 compatibility.
- `asta`: Update *Find Papers* (`asta-paper-finder`) to emit `paper-sources` version 2 carrying
  Paper Finder's relevance score, relevance level, and per-criterion judgements when returned.

## Out of Scope

- Re-ranking papers with Mini-Me's own AI model.
- Changing *Theorize*'s `theories` Interactive Component.
- Persisting sort or filter state across Conversation reloads (controls remain UI-only, like
  `table` and `chart`).
- Switching *Find Papers* away from Paper Finder's default `operation_mode="infer"` or adding
  a mode picker.

## External Services, Credentials, and Cost

No new external service, credential, or cost to the user. *Find Papers* continues to call Ai2's
Paper Finder using the existing `ai2` account configured in Settings.

## Impact

- **Sidecar:** `sidecar/src/mini_me_sidecar/tools/components.py` (`show_results` optional
  `version`), `sidecar/src/mini_me_sidecar/adapters/asta.py` (`papers_data`, `_paper`,
  `FindPapers.run`).
- **UI:** `src/components/interactive/paper-sources.tsx` (keep version 1 renderer, add version 2
  banded card renderer and sort/filter helpers).
- **Rust core, protocol, and database:** Unchanged (`overview.rs` continues counting
  `$.papers`, `components.rs` already accepts any positive integer version, no migration or
  protocol bump).
