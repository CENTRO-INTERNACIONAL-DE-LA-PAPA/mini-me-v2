## MODIFIED Requirements

### Requirement: Find Papers adapter
The sidecar's `asta-paper-finder` adapter SHALL declare provider `ai2`. It SHALL send the
call's input text to Asta's Paper Finder, write one line saying how many papers it found (or
Paper Finder's summary), save up to 50 papers in relevance order as hidden `papers.json`, and
add a `paper-sources` version 2 component with that file as its source, including relevance and
per-criterion judgements when returned. On failure to save or add, it SHALL list up to 20 papers
as text.

#### Scenario: Search
- **WHEN** the user sends "@Researcher late blight resistance genes in wild potato"
- **THEN** Researcher replies with a line saying how many papers it found and a `paper-sources`
  version 2 component below it, each paper with its title, authors, year, link, relevance and
  reason, and no attachment

#### Scenario: Search with relevance judgements and criteria
- **WHEN** Paper Finder returns papers with relevance levels (`0`–`3`) and per-criterion judgements
- **THEN** the `paper-sources` version 2 preview and hidden `papers.json` include the ordered
  search criteria and each paper's relevance level, score and criterion judgements

#### Scenario: Search without relevance judgements
- **WHEN** Paper Finder returns papers with only `relevance_score` and no `relevance_judgement`
- **THEN** the `paper-sources` version 2 preview carries `criteria: []` and each paper's
  `relevance_score` without fabricated criterion judgements

#### Scenario: Nothing found
- **WHEN** Paper Finder returns no papers
- **THEN** the reply says no papers were found and suggests rephrasing, and has no
  component and saves no file

#### Scenario: Component rejected
- **WHEN** the core rejects the `paper-sources` component
- **THEN** the reply holds the papers as a numbered text list
