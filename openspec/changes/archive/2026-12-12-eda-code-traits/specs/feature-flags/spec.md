# Spec Delta

## MODIFIED Requirements

### Requirement: Feature flag list
The app SHALL carry a fixed list of feature flags, each with an ID, a name and a one-line
description. A release MAY carry no flags. This release SHALL carry the flags with
the IDs `data-personas` and `harness-files`, which reserve those IDs and change nothing yet.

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
- **THEN** Mini-Me Canary lists "Data personas" and "Harness files" with their descriptions,
  and in Mini-Me entering either ID lists that flag

### Requirement: A flag can gate a library entry
A built-in Mini-Me or Trait definition MAY name a feature flag by its ID. While the flag is
off, the entry is hidden everywhere: it is not in the `@` list, not in the Library view, and
not offered to routing. While the flag is on, the entry is listed and offered as any other
entry, at once and without a restart. A built-in definition whose `feature_flag` names a flag
the release does not carry SHALL be reported as a library problem, naming the entry.

#### Scenario: Flag off
- **WHEN** a built-in Mini-Me definition names the flag "dark-theme" and the flag is off
- **THEN** the Mini-Me is not in the `@` list, not in the Library view, and not offered to
  routing

#### Scenario: Flag on
- **WHEN** the tester switches "dark-theme" on
- **THEN** the entry is in the `@` list, the Library view and routing, without a restart

#### Scenario: Unknown flag ID
- **WHEN** a built-in definition names a flag ID the release does not carry
- **THEN** the library reports it as a problem, naming the entry and the ID
