# ai-providers Specification

## Purpose

Defines which AI providers Mini-Me supports, how the user chooses the provider and default
model that AI Traits use, and how the prompt adapter calls them.

## Requirements

### Requirement: Supported providers
Mini-Me SHALL support the providers `openai` (OpenAI), `anthropic` (Anthropic), `google`
(Google Gemini), `openrouter` (OpenRouter) and `custom` (Custom, a server the user names). Each
provider is used with the user's own API key; for Custom the key is optional.

#### Scenario: Provider list in Settings
- **WHEN** the user opens Settings
- **THEN** they can choose among OpenAI, Anthropic, Google, OpenRouter and Custom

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

### Requirement: Prompt adapter
The sidecar's `prompt` adapter SHALL declare all five providers. For each call it SHALL
request the secret for `model.provider`, send the Trait's `instructions` as the system
prompt and the call's material as the user prompt to that provider's model, and stream the
model's text as it arrives. It SHALL call the provider's official API directly, OpenRouter's
API for `openrouter`, or the Custom endpoint in its API format for `custom`.

#### Scenario: Streaming answer
- **WHEN** the prompt adapter runs as a one-Step Workflow with a valid key and model
- **THEN** the reply's text grows as the provider streams its answer and the run ends with
  `run.done`

#### Scenario: Cancelling
- **WHEN** the user stops a reply produced by the prompt adapter
- **THEN** the adapter stops reading the provider's stream and the run ends as cancelled

#### Scenario: Self-contained message
- **WHEN** Jev answers `needs_context` with `no`
- **THEN** the call sends no `conversation.history` request

#### Scenario: Anthropic-compatible endpoint
- **WHEN** the provider is Custom with the format Anthropic-compatible and the user asks Scribe
  for a summary
- **THEN** the request goes to the Custom endpoint in Anthropic's Messages API format, and the
  reply streams as it does for Anthropic

### Requirement: Provider errors are actionable
The prompt adapter SHALL end the call with these error codes, each with a message the user
can act on and that contains no secret:
- `provider_auth`: the provider rejected the key;
- `provider_model`: the model ID was not found;
- `provider_rate_limit`: the provider is rate-limiting or the account is out of credit;
- `provider_unavailable`: the provider could not be reached or failed;
- `provider_context`: the request is longer than the model reads at once;
- `tools_unsupported`: the model cannot call tools, or cannot be made to call one, which
  Mini-Mes need;
- `input_too_large`: the material exceeds 400,000 characters.

#### Scenario: Wrong key
- **WHEN** the stored OpenAI key is invalid and the user asks Scribe for a summary
- **THEN** the reply fails with code `provider_auth` and a message saying the OpenAI key was
  rejected and can be replaced in Settings

### Requirement: Testing the model
Settings' Models & keys page SHALL have a "Test model" icon button, a flask with that name as its
label, beside Save. It SHALL send the provider and model in the fields, saved or not, and for
Custom the endpoint and API format in the fields, saved or not, one small request that needs a
tool call, which every Mini-Me depends on, and SHALL show that the model works with Mini-Me, or
why it did not pass, with the same messages as a failed reply, in a small popover that opens over
the button, and not in the row's description. The button SHALL be unavailable while the model
field is empty or a test is running. The result SHALL be shown only: it is not stored, and
clicking outside the popover closes it.

#### Scenario: A model that calls tools
- **WHEN** the user types a model that supports tool calls and presses "Test model"
- **THEN** the popover says "Testing the model…" and then that the model works with Mini-Me

#### Scenario: A model that does not
- **WHEN** the user tests a model that does not call the tool it is offered
- **THEN** the popover says the model did not call the tool, which Mini-Mes need, and to choose
  another model in Settings

#### Scenario: Untested changes
- **WHEN** the user presses "Test model" with a model they have not saved
- **THEN** that model is tested, and the saved model is unchanged

#### Scenario: Unsaved Custom endpoint
- **WHEN** Custom is saved with one endpoint, and the user types another endpoint and presses
  "Test model"
- **THEN** the typed endpoint is tested, and the saved endpoint is unchanged

### Requirement: Provider calls stay out of Projects
The prompt adapter SHALL read Project content only through `asset.read` for Assets of the
call's Project, and SHALL write nothing to disk. What it sends to the provider is limited to
the Trait's instructions, the message text and those Assets.

#### Scenario: Only referenced Assets are sent
- **WHEN** a Project has ten Assets and the message references one
- **THEN** only that one Asset's content is sent to the provider

### Requirement: Earlier messages as chat turns
When `context.needs_context` is `true` or `null`, the prompt and code adapters SHALL request the
history and send its entries before the current material as chat turns:
- the user's messages as user turns;
- the calling Mini-Me's own replies as assistant turns;
- other Mini-Mes' replies as user-side context introduced by "<Name> replied:".

Incomplete replies are marked as such, and consecutive turns of the same kind are merged.
When `needs_context` is `false`, it SHALL request and send no history. In every case the current
material SHALL put "The user's new message, to answer now:" right before the message's text, or,
for a reply a hand-off started, "<Name>'s request, handed to you, to answer now:" before the
request.

#### Scenario: Building on another Mini-Me
- **WHEN** Scribe summarized a file and the user then sends "@Assistant what would you
  test next, based on that?"
- **THEN** Assistant's model receives Scribe's summary as user-side context introduced by
  "Scribe replied:", and Assistant's reply does not start with another Mini-Me's name

#### Scenario: Self-contained message
- **WHEN** Jev answers `needs_context` with `no`
- **THEN** the call sends no `conversation.history` request

#### Scenario: A new message after other Mini-Mes' replies
- **WHEN** Coder and Plotter replied since Assistant's last reply, and the user sends "Add
  #mean_yield_per_variety.png to #Mean Yield by Variety in Field Trial.qmd"
- **THEN** Assistant's last turn holds their replies, then "The user's new message, to answer
  now:" and the message, and Assistant suggests adding the image to the document

#### Scenario: A hand-off
- **WHEN** Assistant hands "Re-run the bar chart with the Canchán bar in red" to Coder
- **THEN** Coder's last turn puts "Assistant's request, handed to you, to answer now:" before
  that request

### Requirement: The model knows which Mini-Me it is
When the call has a `mini_me_name`, the prompt adapter SHALL start the system prompt with
"You are <name>, a Mini-Me.".

#### Scenario: Assistant's call
- **WHEN** Assistant's Trait runs
- **THEN** the system prompt starts with "You are Assistant, a Mini-Me."

### Requirement: Replies start with the answer
The prompt adapter's system prompt SHALL tell the model to start with its answer, with no
title, heading or introduction that restates the request, before the Trait's instructions.
This holds for every Trait the adapter runs, with or without a `mini_me_name`.

#### Scenario: No restating title
- **WHEN** the user sends "@Skeptic the sky is blue"
- **THEN** Skeptic's reply starts with its argument, not with a title such as "Skeptic's
  response to "the sky is blue""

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

### Requirement: Earlier Step outputs in the prompt
When a prompt adapter call has earlier Step outputs, it SHALL send them to the model after
the Conversation's earlier messages and before the call's material, as one user turn that
says they come from earlier Steps of this Mini-Me's Workflow. Each output SHALL be under a
`--- <name> ---` line, in order.

#### Scenario: Plan sees the critique
- **WHEN** Investigator's second *Plan* Step runs after *Refute* wrote a critique
- **THEN** the model receives the critique under `--- Refute ---` before the user's message

#### Scenario: One-Step Workflow
- **WHEN** Scribe's call has no earlier Step outputs
- **THEN** the turns sent to the model are the same as without Workflows

### Requirement: A Step knows it is part of a Workflow
When a prompt adapter call has earlier Step outputs, its system prompt SHALL say that the
call is one Step of the Mini-Me's Workflow, that the earlier outputs and the user's message
together are its material, and that it does not comment on what the user's message alone
lacks.

#### Scenario: Experiment after a plan
- **WHEN** Investigator's *Experiment* Step runs after a *Plan* Step whose output states a
  hypothesis, and the user's message is a question
- **THEN** the system prompt tells the model it is a Step of Investigator's Workflow, and
  the reply designs an experiment for that hypothesis without saying the message holds none

#### Scenario: One-Step Workflow
- **WHEN** Scribe's call has no earlier Step outputs
- **THEN** its system prompt has no Workflow sentence

### Requirement: Answers a content filter stopped partway fail
When the provider ends a prompt adapter call's stream with a content-filter or refusal
finish reason after some text, the call SHALL fail with `provider_refused` and a message
saying the provider's filter stopped the answer partway. The text already written stays in
the reply, and in a Workflow no later Step runs.

#### Scenario: Cut off mid-answer
- **WHEN** a *Wonder* Step's stream ends with finish reason `content_filter` after one line
- **THEN** the run fails with `provider_refused`, and *Plan* does not run with the cut-off
  output

### Requirement: Custom endpoint and API format
When Custom is chosen, Settings SHALL show an API format choice, OpenAI-compatible (`openai`) or
Anthropic-compatible (`anthropic`), and an Endpoint field. Saving or testing SHALL be refused
with code `invalid_input` and a message saying what to fix while the endpoint is empty or is
not an absolute `http://` or `https://` URL. The endpoint and format SHALL be stored with the
app settings and kept while another provider is chosen.

#### Scenario: Endpoint required
- **WHEN** the user chooses Custom, types a model ID, leaves the endpoint empty and presses
  Save
- **THEN** nothing is saved, and the row says to type the endpoint's URL

#### Scenario: Not a web address
- **WHEN** the user types `localhost:1234` or `ftp://models.example.org` as the endpoint and
  presses "Test model"
- **THEN** no request is sent, and the popover says the endpoint must start with `http://` or
  `https://`

#### Scenario: Switching back to Custom
- **WHEN** the user saves Custom with an endpoint, switches to OpenAI and saves, and then
  chooses Custom again
- **THEN** the endpoint and format fields show what was saved for Custom

### Requirement: Unreachable Custom endpoint
When a Custom call cannot reach the endpoint, the call SHALL fail with `provider_unavailable`
and a message that names the endpoint and says to check it in Settings. Other provider errors
SHALL use the same codes and messages as the other providers, with the provider named
"Custom".

#### Scenario: Server not running
- **WHEN** the provider is Custom with the endpoint `http://localhost:1234/v1`, nothing listens
  there, and the user asks Scribe for a summary
- **THEN** the reply fails with `provider_unavailable`, and its message names
  `http://localhost:1234/v1` and says to check the endpoint in Settings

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
