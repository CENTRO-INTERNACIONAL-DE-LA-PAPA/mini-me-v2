## ADDED Requirements

### Requirement: Traits are listed by name
Every list of Traits in the Workflow editor SHALL be sorted by name, A to Z, ignoring case and
with numbers in natural order.

#### Scenario: Natural order
- **WHEN** the library holds Traits named "Trait 10", "beta", "Trait 2" and "Alpha", and the user
  drops a Trait step on a connector
- **THEN** the picker lists Alpha, beta, Trait 2, Trait 10, and the Step inspector's Trait
  dropdown lists them in the same order
