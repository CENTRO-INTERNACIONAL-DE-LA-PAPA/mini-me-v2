# Spec Delta

## RENAMED Requirements

- FROM: `### Requirement: The model knows whose research it serves`
- TO: `### Requirement: The model knows who it works for`

## MODIFIED Requirements

### Requirement: The model knows who it works for
The prompt adapter's system prompt SHALL say, before the Trait's instructions, that the model
works for the person using Mini-Me, who built the Mini-Me to work the way they do, and that
their work can be in any field, answered with that field's expertise. This holds for every Trait the adapter
runs, with or without a `mini_me_name`. The user's message SHALL NOT be changed to get past a
provider's safety filter.

#### Scenario: Experiment call
- **WHEN** Experimenter's *Experiment* Trait runs
- **THEN** its system prompt says it works for the person using Mini-Me, before
  *Experiment*'s instructions
