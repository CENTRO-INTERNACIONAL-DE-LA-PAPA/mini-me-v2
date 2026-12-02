# feature-flags Specification

## Purpose
Lets a release carry experimental features that stay off until a tester enters the feature's ID,
so chosen testers try them in the same build everyone else has.

## Requirements

### Requirement: Feature flag list
The app SHALL carry a fixed list of feature flags, each with an ID, a name and a one-line
description. A release MAY carry no flags. This release SHALL carry the flag with
the ID `experimental-traits`.

#### Scenario: Flag with its ID
- **WHEN** a developer adds a flag with the ID "dark-theme"
- **THEN** entering "dark-theme" in the Feature flags section turns "dark-theme" on

#### Scenario: No flags
- **WHEN** a release carries no feature flags
- **THEN** the Feature flags section shows the ID field and says no feature flags are active

#### Scenario: The release's flag
- **WHEN** the tester opens the Feature flags section
- **THEN** it lists "Experimental Traits" with its description, and entering its ID turns
  the flag on

### Requirement: Turning a flag on with its ID
Entering an ID SHALL turn on the one flag whose ID it is, ignoring spaces before and
after it. An ID that matches no flag SHALL turn nothing on and SHALL say the ID is not
valid. Entering the ID of a flag that is already on SHALL change nothing.

#### Scenario: Right ID
- **WHEN** the tester enters the ID of the flag "Dark theme"
- **THEN** "Dark theme" is on and listed among the active flags, and no other flag changes

#### Scenario: Wrong ID
- **WHEN** the tester enters an ID that matches no flag
- **THEN** no flag turns on and the section says "This ID doesn't match any feature flag."

### Requirement: Turning a flag off
Each active flag SHALL be listed with its name and description and a way to turn it off. Turning a
flag off SHALL remove it from the list, and turning it on again SHALL need its ID.

#### Scenario: Turned off
- **WHEN** the tester turns off an active flag
- **THEN** the flag is off, it leaves the list, and only entering its ID turns it on again

### Requirement: Flags persist
Which flags are on SHALL be stored in the app's own settings and SHALL stay the same after a
restart and after an update. A flag stays on while Developer mode is off. A stored flag that a
later version no longer carries SHALL be ignored.

#### Scenario: Restart
- **WHEN** the tester turns a flag on and restarts the app
- **THEN** the flag is still on

#### Scenario: Developer mode turned off
- **WHEN** a flag is on and the tester turns Developer mode off
- **THEN** the flag stays on, and the Feature flags section is hidden with the Developer page

### Requirement: Defaults in Mini-Me and Mini-Me Canary
In Mini-Me every flag SHALL be off until its ID is entered. In Mini-Me Canary every flag SHALL be
on until it is turned off, and a flag turned off there SHALL need its ID to turn on again. A flag
added in a later version SHALL start on in Mini-Me Canary.

#### Scenario: First launch
- **WHEN** Mini-Me and Mini-Me Canary are opened for the first time
- **THEN** no flag is on in Mini-Me and every flag is on in Mini-Me Canary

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
- **WHEN** a built-in Mini-Me definition names the flag "experimental-traits" and the flag is
  off
- **THEN** the Mini-Me is not in the `@` list, not in the Library view, and not offered to
  routing

#### Scenario: Flag on
- **WHEN** the tester enters "experimental-traits" and the flag turns on
- **THEN** the entry is in the `@` list, the Library view and routing, without a restart

#### Scenario: Unknown flag ID
- **WHEN** a built-in definition names a flag ID the release does not carry
- **THEN** the library reports it as a problem, naming the entry and the ID
