# Tasks

## 1. Sidecar: emit `paper-sources` version 2

- [x] 1.1 Add an optional `version: int = 1` parameter to `show_results` in
      `sidecar/src/mini_me_sidecar/tools/components.py` and pass `version=2` when `FindPapers` adds
      `paper-sources` in `sidecar/src/mini_me_sidecar/adapters/asta.py`.
- [x] 1.2 Extract `relevance` (`0`–`3`), `relevance_score`, per-paper `criteria`, and ordered
      search-level `criteria` in `sidecar/src/mini_me_sidecar/adapters/asta.py` (defensively
      handling snake_case/camelCase keys, string level labels, unjudged `-1` values, and omitting a
      sole `"Relevance Criterion"` placeholder).
- [x] 1.3 Add `sidecar/tests/test_asta.py` guarding Case 3 (unexpected, malformed, and mixed
      snake_case/camelCase Paper Finder payloads).

## 2. UI: `paper-sources` version 2 renderer

- [x] 2.1 Add `paper-sources` version 2 types and pure sorting/filtering helpers in
      `src/components/interactive/paper-sources.tsx` (relevance level resolution from level or
      score, sort by relevance / newest / oldest / title with missing years last, minimum relevance
      filter, and criteria-met filter) while keeping version 1 untouched.
- [x] 2.2 Build the `paper-sources` version 2 single banded `ComponentCard` renderer in
      `src/components/interactive/paper-sources.tsx` (top band with Sort/Relevance `Select`s,
      filtered count and clickable `Criteria` toggle buttons; hairline-divided paper rows with
      clickable `http(s)` titles, typographic relevance + `MetaParts` byline, 3-line reason, and
      inline 14px criterion icons with `Hint` tooltips; empty state when filtered to zero; footer
      "Show all sources" / "Show fewer" button) and export `{ 1, 2 }` in `renderers`.

## 3. Verification

- [x] 3.1 Run sidecar and frontend checks (`npm run lint:py`, `npm run lint:shared`, TypeScript
      typecheck, ESLint/Prettier on touched UI files, `npm test`) and verify everything passes.
- [x] 3.2 Verify in Mini-Me Canary with a multi-criteria `@Researcher` search: check search criteria
      once above the list, per-paper relevance and criterion marks, sort (relevance, newest, oldest,
      title), minimum relevance and criteria filters, opening a link, and that an existing
      `paper-sources` version 1 reply still renders.
