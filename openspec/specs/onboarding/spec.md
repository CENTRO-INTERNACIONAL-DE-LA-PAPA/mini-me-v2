# onboarding Specification

## Purpose
Welcomes a new user once, asking for their name and showing whether usage data is shared with
CIP, so both choices are made before the user starts working.

## Requirements

### Requirement: The welcome panel opens until onboarding is done
Mini-Me and Mini-Me Canary SHALL open the welcome panel at launch, over the app, until the user
has pressed "Get started" or "Skip" in it once. That onboarding is done SHALL be stored in the
app's own settings and SHALL stay after a restart and an update.

#### Scenario: First launch
- **WHEN** the user opens Mini-Me for the first time
- **THEN** the welcome panel opens over the app

#### Scenario: Done once
- **WHEN** the user pressed "Skip" and later restarts the app
- **THEN** the welcome panel does not open

#### Scenario: Closed by quitting
- **WHEN** the user quits the app while the welcome panel is open, and opens it again
- **THEN** the welcome panel opens again

### Requirement: The welcome panel asks for the user's name
The welcome panel SHALL say what the name is used for and that it stays on the computer, and
SHALL hold a name field showing the saved name, if any. "Get started" SHALL save
the field's name with the rules of Settings' "Your name": trimmed, 1 to 100 characters, an empty
field saving no name. A name it refuses SHALL keep the panel open with the reason shown.

#### Scenario: Name given
- **WHEN** the user types "Ana Pérez" and presses "Get started"
- **THEN** the panel closes, and Settings → General → "Your name" shows "Ana Pérez"

#### Scenario: Name too long
- **WHEN** the user types a name of 101 characters and presses "Get started"
- **THEN** the panel stays open, shows why, and onboarding is not done

### Requirement: The welcome panel explains and offers the sharing switch
The welcome panel SHALL say why sharing usage data with CIP matters, that what is shared is
anonymous, and that conversations started while sharing is off are never sent. It SHALL offer a
"Share usage data with CIP" switch bound to the same setting as Settings → About. Changing it in
either place SHALL change that one setting.

#### Scenario: Turned off in the panel
- **WHEN** the user turns the switch off in the welcome panel and presses "Skip"
- **THEN** Settings → About shows the switch off

### Requirement: Only its buttons close the welcome panel
The welcome panel SHALL be modal: the app behind it SHALL NOT respond until it closes, and only
"Get started" and "Skip" SHALL close it. Escape and a click outside it SHALL do nothing.

#### Scenario: Escape pressed
- **WHEN** the welcome panel is open and the user presses Escape
- **THEN** the panel stays open

### Requirement: Skipping the welcome panel
"Skip" SHALL close the welcome panel and mark onboarding done without saving the name field.

#### Scenario: Skipped with a typed name
- **WHEN** the user types "Ana" and presses "Skip"
- **THEN** the panel closes, and no name is saved
