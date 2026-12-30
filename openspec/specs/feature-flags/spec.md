# feature-flags Specification

## Purpose
Lets a release carry experimental features that stay off until a tester enters the feature's ID,
so chosen testers try them in the same build everyone else has.

## Requirements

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

### Requirement: Turning a flag on with its ID
In Mini-Me, entering an ID SHALL add the one flag whose ID it is to the list and switch it on,
ignoring spaces before and after it. Entering the ID of a listed flag SHALL switch it on. An ID
that matches no flag SHALL add nothing and SHALL say the ID is not valid. Mini-Me Canary SHALL
NOT show the ID field.

#### Scenario: Right ID
- **WHEN** the tester enters the ID of the flag "Dark theme" in Mini-Me
- **THEN** "Dark theme" is listed and on, and no other flag changes

#### Scenario: ID of a listed flag that is off
- **WHEN** "Dark theme" is listed and off, and the tester enters its ID
- **THEN** "Dark theme" is on and listed once

#### Scenario: Wrong ID
- **WHEN** the tester enters an ID that matches no flag
- **THEN** no flag is added or changed and the section says "This ID doesn't match any feature
  flag."

#### Scenario: Mini-Me Canary
- **WHEN** the tester opens the Feature flags section in Mini-Me Canary
- **THEN** it has no ID field

### Requirement: Turning a flag off
Each listed flag SHALL be shown with its name, its description and a switch that turns it on and
off. Switching a flag off SHALL keep it listed, and switching it on again SHALL NOT need its ID.

#### Scenario: Turned off
- **WHEN** the tester switches off a listed flag, then switches it on
- **THEN** the flag is off and still listed after the first switch, and on after the second,
  without its ID being entered

### Requirement: Flags persist
Which flags are listed, and whether each is on, SHALL be stored in the app's own settings and
SHALL stay the same after a restart and after an update. A flag keeps its switch while Developer
mode is off. A stored flag that a later version no longer carries SHALL be ignored.

#### Scenario: Restart
- **WHEN** the tester adds a flag, switches another listed flag off, and restarts the app
- **THEN** both are still listed, the first on and the second off

#### Scenario: Developer mode turned off
- **WHEN** a flag is on and the tester turns Developer mode off
- **THEN** the flag stays on, and the Feature flags section is hidden with the Developer page

### Requirement: Defaults in Mini-Me and Mini-Me Canary
In Mini-Me no flag SHALL be listed until its ID is entered. In Mini-Me Canary every flag the
release carries SHALL be listed and SHALL start off, including a flag added in a later version.
Flags stored by earlier versions of the app SHALL NOT be carried over.

#### Scenario: First launch
- **WHEN** Mini-Me and Mini-Me Canary are opened for the first time
- **THEN** no flag is listed in Mini-Me, and every flag is listed and off in Mini-Me Canary

#### Scenario: Flag added in a later version
- **WHEN** Mini-Me Canary updates to a version that carries a new flag
- **THEN** the new flag is listed and off

### Requirement: Asking whether a flag is on
The core SHALL be the only owner of which flags are on. The UI SHALL ask the core, and the
change SHALL show at once wherever the UI asks. During a Trait call, the sidecar SHALL be able to
send `core.request` with method `features.active` and empty params; the core SHALL answer with
`{ features }`, the IDs of the flags that are on.

#### Scenario: Sidecar asks
- **WHEN** a Trait asks during a call whether "dark-theme" is on, and it is
- **THEN** the core answers `{ "features": ["dark-theme"] }`

#### Scenario: UI updates
- **WHEN** the tester turns a flag on in Settings
- **THEN** every part of the UI that checks that flag shows it on without a restart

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
