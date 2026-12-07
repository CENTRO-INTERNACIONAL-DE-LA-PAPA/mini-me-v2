## ADDED Requirements

### Requirement: Table and sheet logic in data Traits
Every data Trait SHALL emit plain-language `"action"` logic entries naming each table file
(and Excel sheet) it reads with its row and column counts, confined to the Project folder via
`asset.read`. It SHALL emit deterministic `"assumption"` entries (with editable `correction`
drafts) when a multi-sheet Excel workbook defaults to its first sheet, when a table is chosen
without `#` or an attachment, or when extra referenced tables are ignored.

#### Scenario: Multi-sheet Excel fallback in Profiler
- **WHEN** the user sends "@Profiler #harvest.xlsx" for a workbook with sheets `"2024"` and
  `"2025"` without naming a sheet
- **THEN** Profiler records an `"action"` reading sheet `"2024"` of `harvest.xlsx` with row
  and column counts and an `"assumption"` noting sheet `"2024"` was chosen as the first sheet,
  both linked to the profile `table` component

#### Scenario: Fallback table without a file reference
- **WHEN** the user sends "@Plotter plot yield by variety" without `#` or an attachment and
  Plotter uses `harvest.csv` as the newest table of the Conversation
- **THEN** Plotter records an `"assumption"` stating it used `harvest.csv` as the newest table
  of the Conversation

### Requirement: Core data Traits record logic and assumptions
*Profile Data*, *Validate Data*, *Clean Data*, *Join Data* and *Plot* SHALL emit plain-language
`"action"` entries for what they computed and saved (column/duplicate counts, checks
passed/failed, cleaning changes and held-back actions, join counts and unmatched keys, drawn
charts), and `"assumption"` entries for defaults: default `left` join, shared key without a
model, key type coercion, default `mean` aggregate, omitted missing rows, 2 MiB sampling, and
dropped log scales.

#### Scenario: Default left join in Linker
- **WHEN** the user sends "@Linker join #harvest.csv and #plots.csv on plot_id" without naming
  a join type
- **THEN** Linker records reading both files, an `"assumption"` that a `left` join was used,
  and the joined row and unmatched counts, all linked to the joined preview `table` component

#### Scenario: Default aggregate and omitted missing rows in Plotter
- **WHEN** Plotter draws a bar chart of `yield` by `variety` from `field_trial.csv` without an
  aggregate named, and 7 rows are missing `yield`
- **THEN** Plotter records reading `field_trial.csv`, building the bar chart, an `"assumption"`
  that the `mean` of `yield` was used, and an `"assumption"` that 7 missing-value rows were
  left out, all linked to that `chart` component

### Requirement: Exploratory Data Analysis Traits record logic and assumptions
*Describe Variables*, *Find Correlations*, *Detect Outliers* and *Find Clusters* SHALL emit
plain-language `"action"` entries for what they computed and saved, and deterministic
`"assumption"` entries for defaults: using all fitting columns when none were named, default
Pearson correlation, default 1.5 IQR multiple, default `k-means` (or `k-means` fallback above
20,000 rows), `k` chosen automatically by silhouette score (2 to 8), and omitted incomplete
rows.

#### Scenario: Automatic cluster count in Find Clusters
- **WHEN** *Find Clusters* runs on `field_trial.csv` without a requested cluster count and
  picks 3 clusters by silhouette score while omitting 4 incomplete rows
- **THEN** it records `"assumption"` entries for choosing 3 clusters by silhouette score and
  leaving out 4 incomplete rows, linked to the clusters `table` and PCA `chart` components

### Requirement: Diagnostic Analytics Traits record logic and assumptions
*Compare Groups*, *Find Drivers*, *Check Confounders* and *Analyze Trends* SHALL emit
plain-language `"action"` entries for the groups, drivers, controls or trends analyzed, and
deterministic `"assumption"` entries when the reference group defaults to the largest group or
when incomplete rows or small groups/subgroups (under 2 rows for *Compare Groups*, under 10
for *Check Confounders* and *Analyze Trends*) are omitted.

#### Scenario: Default reference group in Compare Groups
- **WHEN** *Compare Groups* compares `yield` across Huancayo (84 rows), Cusco (52 rows) and
  La Molina (40 rows) without a named reference group
- **THEN** it records an `"assumption"` stating Huancayo was used as the reference group as
  the largest group, linked to the comparison `table` and both `chart` components

### Requirement: Component linking and fallback for data Trait logic
Shared logic entries of a data Trait call SHALL list all `table` and `chart` components they
produced in `component_ids`; per-component entries SHALL list only their own component ID.
When a call ends without adding a component or fails after reading a table, its read and
fallback entries SHALL still be emitted with `component_ids` `[]`.

#### Scenario: Text-only outcome still records the table read
- **WHEN** *Find Correlations* reads `single_col.csv` and replies that correlations need at
  least two number columns without adding a component
- **THEN** the reply still records reading `single_col.csv` with `component_ids` `[]`
