# Spec Delta

## ADDED Requirements

### Requirement: The sharing switch says what CIP keeps about where the computer is
Wherever the app describes the "Share usage data with CIP" switch, it SHALL say that CIP keeps the
IP address this computer registered from and its approximate location, and SHALL NOT describe
sharing as anonymous.

#### Scenario: A user reads the welcome dialog
- **WHEN** a user opens the app for the first time and reads the description of the sharing switch
- **THEN** it says that CIP keeps the IP address this computer registered from and its approximate
  location, and does not say that sharing is anonymous

#### Scenario: A user reads the switch in Settings
- **WHEN** a user looks at the "Share usage data with CIP" switch in Settings while it is
  connected
- **THEN** neither its description nor its status says that sharing is anonymous
