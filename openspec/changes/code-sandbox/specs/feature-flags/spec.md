## MODIFIED Requirements

### Requirement: Feature flag list
The app SHALL carry a fixed list of feature flags, each with an ID, a name and a one-line
description. A release MAY carry no flags. This release SHALL carry the flags with
the IDs `experimental-traits` and `code-sandbox`.

#### Scenario: Flag with its ID
- **WHEN** a developer adds a flag with the ID "dark-theme"
- **THEN** entering "dark-theme" in the Feature flags section turns "dark-theme" on

#### Scenario: No flags
- **WHEN** a release carries no feature flags
- **THEN** the Feature flags section shows the ID field and says no feature flags are active

#### Scenario: The release's flag
- **WHEN** the tester opens the Feature flags section
- **THEN** it lists "Experimental Traits" and "Code Sandbox" with their descriptions, and
  entering either ID turns that flag on
