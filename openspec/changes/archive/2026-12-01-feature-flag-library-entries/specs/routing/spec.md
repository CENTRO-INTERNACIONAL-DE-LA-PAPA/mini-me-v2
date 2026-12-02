# routing Delta

## MODIFIED Requirements

### Requirement: One Jev request per message
For each user message, the Rust core SHALL ask the sidecar for one routing decision before
the reply starts. The sidecar SHALL send one request to Typesafe's Jev (model `jev-latest`)
with the message as the state and these Choice questions:
- `mini_me`: only when the message mentions no Mini-Me; one option per Mini-Me the library
  offers, keyed by its ID and described by its name, its description and the names of its
  Traits;
- `reaction`: options `none`, `👍`, `🎉`, `💛`, `😄`, `😡`, `😢`, `🥔`, `🤔`, `😮`, `💪`,
  `🌱`, `😅`, `🙏`, `☕`, `🧪`, `🌧️`, each described by when it fits;
- `needs_context`: options `yes`, `no`;
- `file`: only when the message references and attaches no Asset and its Conversation has
  at least one; one option per Asset of the Conversation, keyed by its ID and described by
  its name and by the tables and charts of the Conversation shown from it, newest first, each
  by its kind and title, plus `none`;
- `component`: only when the Conversation has at least one table or chart; one option per
  table or chart, newest first, keyed by its ID and described by its kind, its title and its
  source file's name, plus `none`;
- `tools`: one option per tool with a form for models except hand-off, keyed by the tool's
  name and described by the description its model reads, plus `none`;
- `next_mini_me`: one option per Mini-Me the library offers, keyed and described as in
  `mini_me`, plus `none`, asking, when the message asks for more than one thing, which
  Mini-Me should handle what is asked after the first thing.

#### Scenario: Message without a mention
- **WHEN** the user sends "summarize #field-notes.txt" in a Conversation without tables or
  charts
- **THEN** one Jev request is sent with the `mini_me`, `reaction`, `needs_context`, `tools`
  and `next_mini_me` questions

#### Scenario: Message with a mention
- **WHEN** the user sends "@Scribe summarize #notes.txt" in a Conversation without tables or
  charts
- **THEN** one Jev request is sent with only the `reaction`, `needs_context`, `tools` and
  `next_mini_me` questions

#### Scenario: Untagged file in a Conversation with files
- **WHEN** the Conversation holds `field-trial.csv` and `field-trial-cleaned.csv` and the
  user sends "@Validator check the cleaned data"
- **THEN** one Jev request is sent with the `reaction`, `needs_context`, `file`, `tools` and
  `next_mini_me` questions, the `file` options being the two Assets and `none`

#### Scenario: Surprising result
- **WHEN** the user sends "wow, I didn't expect yield to drop that much"
- **THEN** the `reaction` question offers 😮, described as the user being surprised by a
  result

#### Scenario: Conversation without files
- **WHEN** the Conversation holds no Asset and the user sends "check the data"
- **THEN** the Jev request has no `file` question

#### Scenario: A file shown as a chart
- **WHEN** Plotter drew "Yield by variety" from `field-trial.csv` and the user sends
  "@Plotter make that chart a bar chart"
- **THEN** the `file` option for `field-trial.csv` reads "The file field-trial.csv. Used by
  components: chart 'Yield by variety'"

#### Scenario: A Mini-Me described by its Traits
- **WHEN** the library holds Researcher, described "Finds papers", whose Workflow runs
  *Find Papers* and then *Summarize*, and the user sends a message without a mention
- **THEN** Researcher's `mini_me` and `next_mini_me` options name Researcher, "Finds papers",
  *Find Papers* and *Summarize*

#### Scenario: Component options
- **WHEN** Plotter drew "Yield by variety" from `field-trial.csv`, Curator then showed a
  table without a title from `field-trial-cleaned.csv`, and the user sends "make it a bar
  chart"
- **THEN** the Jev request has a `component` question whose options are the table, then the
  chart, each by its kind, title and source file, and `none`

#### Scenario: Tool options
- **WHEN** the user sends any message in a Conversation
- **THEN** the `tools` question offers read-a-file, read-a-component, save-a-file,
  show-a-table, write-a-document, suggest and `none`, and not hand-off

### Requirement: The Mini-Me list is passed on
Every run SHALL carry `context.mini_mes`, `[{ id, name, description, traits }]`, every
Mini-Me of the library except those hidden by a feature flag, with the names of its Traits,
passed to each of its Trait calls.

#### Scenario: Any reply
- **WHEN** a reply's run starts
- **THEN** its `run.start` carries every Mini-Me in `context.mini_mes`
