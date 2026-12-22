## ADDED Requirements

### Requirement: Listing a provider's models
The Rust core SHALL list the models of a provider from its models API, using the key stored for
it, as `{ id, name }` entries, and SHALL never send the key to the UI. OpenAI's list SHALL hold
only chat models: IDs containing `embedding`, `whisper`, `tts`, `dall-e`, `image`,
`moderation`, `audio`, `realtime`, `transcribe` or `search` are left out. Google's list SHALL
hold only models that support `generateContent`, with IDs without the `models/` prefix.

#### Scenario: Google models
- **WHEN** Google's API lists `models/gemini-3-flash` (with `generateContent`) and
  `models/text-embedding-005` (without it)
- **THEN** the list holds only `gemini-3-flash`

#### Scenario: OpenAI models
- **WHEN** OpenAI's API lists `gpt-6`, `text-embedding-3-large` and `gpt-4o-mini-tts`
- **THEN** the list holds only `gpt-6`

### Requirement: Listing a Custom endpoint's models
For Custom, the core SHALL request `<endpoint>/models` when the API format is OpenAI-compatible,
and `<endpoint>/v1/models` with Anthropic's headers when it is Anthropic-compatible, sending the
Custom key only when one is stored.

#### Scenario: Local Ollama
- **WHEN** Custom is set to OpenAI-compatible with the endpoint `http://localhost:11434/v1`
- **THEN** the list comes from `http://localhost:11434/v1/models`

### Requirement: Picking the model from the list
The model field SHALL load the chosen provider's list when Models & keys opens and again when the
provider, the Custom endpoint or format, or the provider's key changes, and typing SHALL filter
it by ID and display name. For OpenAI, Anthropic, Google and OpenRouter the model SHALL be picked
from the list only; a saved model that the list does not hold SHALL still be shown as chosen. For
Custom, the list SHALL only suggest, and typed text SHALL be kept as the model ID.

#### Scenario: Filtering
- **WHEN** the provider is Anthropic and the user types "haiku"
- **THEN** the list shows only the models whose ID or name contains "haiku"

#### Scenario: Custom keeps typed text
- **WHEN** the provider is Custom and the user types `my-fine-tune`, which the server does not
  list, and leaves the field
- **THEN** the field still holds `my-fine-tune`

#### Scenario: Changing provider
- **WHEN** the user switches the provider from Anthropic to OpenAI
- **THEN** the list is loaded again with OpenAI's models, and the model field is empty until
  the user picks one, or shows the saved model again on switching back to the saved provider

### Requirement: The list can't be loaded
When the list can't be loaded (no key, no network, an endpoint that does not answer), the row
SHALL say the models couldn't be loaded and why. The saved model SHALL stay, and for Custom a
typed model ID SHALL still be saved.

#### Scenario: No key
- **WHEN** the provider is OpenAI and no OpenAI key is stored
- **THEN** the row says the models couldn't be loaded because there is no key

#### Scenario: Custom server down
- **WHEN** the provider is Custom, its server does not answer, and the user types and saves a
  model ID
- **THEN** the row says the models couldn't be loaded, and the model ID is saved

### Requirement: A model the Custom server does not list
For Custom, saving a model ID that is not in the loaded list SHALL save it, and the row SHALL say
the server does not list that model. Nothing SHALL be said when the list could not be loaded or
is empty.

#### Scenario: Typo
- **WHEN** the provider is Custom, the server lists `qwen3:8b`, and the user saves `qwen3:8`
- **THEN** the model is saved, and the row says the server does not list `qwen3:8`

## MODIFIED Requirements

### Requirement: Provider and default model setting
The user SHALL choose one provider and pick or type one model ID for that provider in Settings.
Every AI Trait call SHALL use that provider and model. The choice SHALL be stored with the
app settings, outside the Mini-Me Data folder, and SHALL survive a restart. Until a model is
set, AI Trait calls SHALL fail with code `model_not_set` and a message pointing to Settings.

#### Scenario: Changing the model
- **WHEN** the user sets the provider to Anthropic with a model ID and then asks Scribe for a
  summary
- **THEN** the call's `model` is `{ provider: "anthropic", model: <that ID> }`

#### Scenario: No model chosen
- **WHEN** no model is set and the user asks Scribe for a summary
- **THEN** the reply fails with code `model_not_set`, and its message says to choose a model
  in Settings

#### Scenario: Custom model
- **WHEN** the user sets the provider to Custom with the format OpenAI-compatible, the endpoint
  `http://localhost:1234/v1` and a model ID, and then asks Scribe for a summary
- **THEN** the call's `model` is `{ provider: "custom", model: <that ID>, endpoint:
  "http://localhost:1234/v1", api_format: "openai" }`
