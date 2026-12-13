# Spec Delta

## MODIFIED Requirements

### Requirement: Feature flag list
The app SHALL carry a fixed list of feature flags, each with an ID, a name and a one-line
description. A release MAY carry no flags. This release SHALL carry the flag with
the ID `experimental-traits`.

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
- **THEN** Mini-Me Canary lists "Experimental Traits" with its description, and in Mini-Me
  entering its ID lists it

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
