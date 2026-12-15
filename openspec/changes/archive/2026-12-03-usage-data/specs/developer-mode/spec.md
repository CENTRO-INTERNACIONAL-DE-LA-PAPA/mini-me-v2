# Spec Delta

## MODIFIED Requirements

### Requirement: Jev's answers need Developer mode
Jev's answers and what Jev was asked SHALL be stored as a debug record of every message, whatever
Developer mode and the Jev switches say. The record SHALL be shown under the message in
"[DEBUG] Jev" only while Developer mode is on: its answers only while "Show Jev's answers" is on,
and what Jev was asked only while "Show what Jev was asked" is on.

#### Scenario: Developer mode turned off
- **WHEN** both Jev switches are on and the user turns Developer mode off
- **THEN** new messages still store their Jev record, and no message shows "[DEBUG] Jev"

#### Scenario: Only one switch on
- **WHEN** Developer mode and "Show what Jev was asked" are on, and "Show Jev's
  answers" is off
- **THEN** "[DEBUG] Jev" shows what Jev was asked and no answers

### Requirement: Reply debug details need Developer mode
"Show what the AI read", "Show model call details" and "Show tool calls" SHALL each be off until
the user turns it on. Model call details and tool calls SHALL be stored as a reply's debug records
for every reply, whatever the switches and Developer mode say. What the AI read SHALL be stored
only while both its switch and Developer mode are on, since it holds the whole prompt of every
step. Each part SHALL be shown under the reply in "[DEBUG] AI" only while both Developer mode and
its own switch are on.

#### Scenario: Developer mode turned off
- **WHEN** the three reply switches are on and the user turns Developer mode off
- **THEN** new replies still store their model call details and tool calls, but not what the AI
  read, and no reply shows "[DEBUG] AI"
