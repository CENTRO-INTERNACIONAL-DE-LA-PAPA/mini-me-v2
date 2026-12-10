## ADDED Requirements

### Requirement: Search CIP Dataverse records its search logic
*Search CIP Dataverse* SHALL emit a plain-language `"action"` logic entry through `run.logic`
(with `component_ids` `[]`) recording the search query sent to CIP Dataverse, any year range
applied (`from_year` / `to_year`), and the total number of matching datasets (including when
zero datasets match). No CIP Dataverse token or raw API JSON SHALL appear in any logic entry.

#### Scenario: Dataverse search with year filter
- **WHEN** CIP's Archivist searches CIP Dataverse for `"late blight"` from 2020 with 18
  matching datasets
- **THEN** the reply records an `"action"` logic entry naming CIP Dataverse, `"late blight"`,
  the year filter from 2020 and 18 matching datasets

#### Scenario: Dataverse search with no matches
- **WHEN** CIP's Archivist searches CIP Dataverse for `"xyznonexistent"` and finds 0 datasets
- **THEN** the reply records an `"action"` logic entry naming CIP Dataverse, the query and 0
  matching datasets
