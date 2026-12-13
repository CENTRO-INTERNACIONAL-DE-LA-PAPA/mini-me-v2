## ADDED Requirements

### Requirement: Asta Traits record their search logic
*Find Papers* and *Theorize* SHALL each emit a plain-language `"action"` logic entry through
`run.logic` (with `component_ids` `[]`) recording the search query sent to Ai2 and the number
of results returned:
- *Find Papers* SHALL record the query and the count of papers found (including when zero
  papers match);
- *Theorize* SHALL record the query, the count of theories formed, and the count of papers
  cited.

No Ai2 access token or raw API response JSON SHALL appear in any logic entry.

#### Scenario: Find Papers records query and count
- **WHEN** Researcher runs *Find Papers* for `"late blight resistance genes in wild potato"`
  and finds 18 papers
- **THEN** the reply records an `"action"` logic entry naming Ai2 Paper Finder, the query and
  18 papers found

#### Scenario: Theorize records theories and papers
- **WHEN** Theorist runs *Theorize* for `"drought tolerance in native potato"` and forms 3
  theories citing 14 papers
- **THEN** the reply records an `"action"` logic entry naming Ai2 Theorizer, the query, 3
  theories and 14 papers
