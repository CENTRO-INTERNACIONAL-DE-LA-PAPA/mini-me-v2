# feature-flags Delta Specification

## MODIFIED Requirements

### Requirement: Feature flag list
The app SHALL carry a fixed list of feature flags, each with an ID, a name and a one-line
description. A release MAY carry no flags. This release SHALL carry the flags with
the IDs `data-personas`, `harness-files` and `pdf-librarian`. `data-personas` and `harness-files`
reserve those IDs and change nothing yet; `pdf-librarian` gates the **PDF Librarian** Mini-Me and
its *Index Sources* and *Search Library* Traits.

#### Scenario: Flag with its ID
- **WHEN** a developer adds a flag with the ID "dark-theme"
- **THEN** entering "dark-theme" in the Feature flags section of Mini-Me adds "dark-theme" to the
  list, switched on

#### Scenario: No flags
- **WHEN** a release carries no feature flags
- **THEN** the Feature flags section of Mini-Me shows the ID field and says no feature flags are
  added, and the section of Mini-Me Canary says the release carries no feature flags

#### Scenario: The release's flag
- **WHEN** the tester opens the Feature flags section
- **THEN** Mini-Me Canary lists "Data personas", "Harness files" and "PDF Librarian" with their
  descriptions, and in Mini-Me entering any of their IDs lists that flag
