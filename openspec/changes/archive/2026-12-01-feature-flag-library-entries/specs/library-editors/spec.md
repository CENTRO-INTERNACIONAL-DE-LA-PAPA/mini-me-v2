# library-editors Delta

## MODIFIED Requirements

### Requirement: The Library view lists Mini-Mes and Traits
The sidebar SHALL offer a "Mini-Mes & Traits" entry that opens the Library view. The Library
view SHALL have two sections, Mini-Mes and Traits, picked from a vertical list beside them.
The Mini-Mes section SHALL list every Mini-Me not hidden by a feature flag, and the Traits
section every Trait except the placeholder Traits and those hidden by a feature flag. Each
entry SHALL show its name and description and SHALL be marked as built-in or user-made.
Picking an entry SHALL open its editor.

#### Scenario: Opening the Library
- **WHEN** the user picks "Mini-Mes & Traits" in the sidebar
- **THEN** the Mini-Mes section lists Scribe, Skeptic and Profiler, each marked as built-in

#### Scenario: Traits section
- **WHEN** the user picks Traits in the Library view
- **THEN** *Refute* and *Plot* are listed, each marked as built-in

#### Scenario: Placeholders are not listed
- **WHEN** the Traits section is open
- **THEN** *Document* and the other placeholder Traits are not listed

#### Scenario: Flagged entries are hidden
- **WHEN** the experimental-traits flag is off and the user opens the Library view
- **THEN** the Mini-Mes section lists no Exploratory Data Analysis and no Diagnostic
  Analytics, and the Traits section lists none of *Describe Variables*, *Find
  Correlations*, *Detect Outliers*, *Find Clusters*, *Compare Groups*, *Find Drivers*,
  *Check Confounders* or *Analyze Trends*
