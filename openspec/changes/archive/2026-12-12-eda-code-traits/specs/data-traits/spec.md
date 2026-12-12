# Spec Delta

## MODIFIED Requirements

### Requirement: Component linking and fallback for data Trait logic
Shared logic entries of a data Trait call SHALL list all `table` and `chart` components they
produced in `component_ids`; per-component entries SHALL list only their own component ID.
When a call ends without adding a component or fails after reading a table, its read and
fallback entries SHALL still be emitted with `component_ids` `[]`.

#### Scenario: Text-only outcome still records the table read
- **WHEN** *Plot* reads `single_col.csv` and replies without adding a component
- **THEN** the reply still records reading `single_col.csv` with `component_ids` `[]`

## REMOVED Requirements

### Requirement: Exploring Traits choose columns and options
**Reason**: The fixed analysis Traits are replaced by code Traits of the same names, which write and run Python.
**Migration**: See `code-traits`: Analysis code Traits.

### Requirement: Exploring Traits draw from the chart templates
**Reason**: The fixed analysis Traits are replaced by code Traits of the same names, which write and run Python.
**Migration**: See `code-traits`: Analysis code Traits.

### Requirement: Describe Variables Trait
**Reason**: The fixed analysis Traits are replaced by code Traits of the same names, which write and run Python.
**Migration**: See `code-traits`: Analysis code Traits.

### Requirement: Describe Variables replies
**Reason**: The fixed analysis Traits are replaced by code Traits of the same names, which write and run Python.
**Migration**: See `code-traits`: Analysis code Traits.

### Requirement: Find Correlations Trait
**Reason**: The fixed analysis Traits are replaced by code Traits of the same names, which write and run Python.
**Migration**: See `code-traits`: Analysis code Traits.

### Requirement: Correlation results
**Reason**: The fixed analysis Traits are replaced by code Traits of the same names, which write and run Python.
**Migration**: See `code-traits`: Analysis code Traits.

### Requirement: Detect Outliers Trait
**Reason**: The fixed analysis Traits are replaced by code Traits of the same names, which write and run Python.
**Migration**: See `code-traits`: Analysis code Traits.

### Requirement: Outlier results
**Reason**: The fixed analysis Traits are replaced by code Traits of the same names, which write and run Python.
**Migration**: See `code-traits`: Analysis code Traits.

### Requirement: Find Clusters Trait
**Reason**: The fixed analysis Traits are replaced by code Traits of the same names, which write and run Python.
**Migration**: See `code-traits`: Analysis code Traits.

### Requirement: Cluster results
**Reason**: The fixed analysis Traits are replaced by code Traits of the same names, which write and run Python.
**Migration**: See `code-traits`: Analysis code Traits.

### Requirement: Diagnostic Traits choose the roles of columns
**Reason**: The fixed analysis Traits are replaced by code Traits of the same names, which write and run Python.
**Migration**: See `code-traits`: Analysis code Traits.

### Requirement: Diagnostic Traits speak of associations
**Reason**: The fixed analysis Traits are replaced by code Traits of the same names, which write and run Python.
**Migration**: See `code-traits`: Analysis code Traits.

### Requirement: Compare Groups Trait
**Reason**: The fixed analysis Traits are replaced by code Traits of the same names, which write and run Python.
**Migration**: See `code-traits`: Analysis code Traits.

### Requirement: Compare Groups replies
**Reason**: The fixed analysis Traits are replaced by code Traits of the same names, which write and run Python.
**Migration**: See `code-traits`: Analysis code Traits.

### Requirement: Find Drivers Trait
**Reason**: The fixed analysis Traits are replaced by code Traits of the same names, which write and run Python.
**Migration**: See `code-traits`: Analysis code Traits.

### Requirement: Find Drivers replies
**Reason**: The fixed analysis Traits are replaced by code Traits of the same names, which write and run Python.
**Migration**: See `code-traits`: Analysis code Traits.

### Requirement: Check Confounders Trait
**Reason**: The fixed analysis Traits are replaced by code Traits of the same names, which write and run Python.
**Migration**: See `code-traits`: Analysis code Traits.

### Requirement: Check Confounders replies
**Reason**: The fixed analysis Traits are replaced by code Traits of the same names, which write and run Python.
**Migration**: See `code-traits`: Analysis code Traits.

### Requirement: Analyze Trends Trait
**Reason**: The fixed analysis Traits are replaced by code Traits of the same names, which write and run Python.
**Migration**: See `code-traits`: Analysis code Traits.

### Requirement: Analyze Trends replies
**Reason**: The fixed analysis Traits are replaced by code Traits of the same names, which write and run Python.
**Migration**: See `code-traits`: Analysis code Traits.

### Requirement: Templates for the Traits' own charts
**Reason**: Only the fixed analysis Traits drew from the estimates template.
**Migration**: None; the analysis code Traits draw their own figures.

### Requirement: Exploratory Data Analysis Traits record logic and assumptions
**Reason**: The fixed analysis Traits are replaced by code Traits of the same names, which write and run Python.
**Migration**: See `code-traits`: Analysis code Traits.

### Requirement: Diagnostic Analytics Traits record logic and assumptions
**Reason**: The fixed analysis Traits are replaced by code Traits of the same names, which write and run Python.
**Migration**: See `code-traits`: Analysis code Traits.
