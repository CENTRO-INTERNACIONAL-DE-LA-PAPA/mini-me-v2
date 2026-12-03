# Spec Delta

## ADDED Requirements

### Requirement: A Custom model gets time to load
When the provider is Custom, "Test model", Project Overview summaries, Conversation titles and
document drafts SHALL wait for the model long enough for a local server to load it, about four
minutes, before they fail. With OpenAI, Anthropic, Google or OpenRouter they SHALL keep their
usual waits.

#### Scenario: Testing a model that is loading
- **WHEN** the provider is Custom, its server needs 230 seconds to load the model, and the user
  presses "Test model"
- **THEN** the test waits for the model and the popover says that the model works with Mini-Me

#### Scenario: First title after the model unloads
- **WHEN** the provider is Custom, its model is not loaded, and the user sends the first message
  of a new Conversation
- **THEN** the Conversation gets its title once the model has loaded and answered

#### Scenario: A cloud provider still fails quickly
- **WHEN** the provider is OpenAI, its API does not answer, and the user presses "Test model"
- **THEN** the test fails after its usual wait, without the time given to a Custom model to load

### Requirement: Testing a Custom model says it may be loading
While "Test model" runs with Custom chosen in the fields, the popover SHALL say that the model is
being tested and that a local server may take a few minutes to load it. With the other providers
it SHALL say "Testing the model…".

#### Scenario: Waiting on a local server
- **WHEN** the user chooses Custom and presses "Test model"
- **THEN** the popover says "Testing the model… A local server may take a few minutes to load
  it." until the test ends

#### Scenario: Cloud provider
- **WHEN** the user chooses Anthropic and presses "Test model"
- **THEN** the popover says "Testing the model…"
