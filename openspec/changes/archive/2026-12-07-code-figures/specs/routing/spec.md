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
  `mini_me`, plus `none`,
  asking, when the message asks for more than one thing, which Mini-Me should handle what is
  asked after the first thing.

#### Scenario: Message without a mention
- **WHEN** the user sends "summarize #field-notes.txt" in a Conversation without tables or
  charts
- **THEN** one Jev request is sent with the `mini_me`, `reaction`, `needs_context`, `tools`
  and `next_mini_me` questions

#### Scenario: Message with a mention
- **WHEN** the user sends "@Scribe summarize #field-notes.txt" in a Conversation without
  tables or charts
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
- **WHEN** Plotter drew "Yield by variety" from `field-trial.csv`, Curator then showed a table
  without a title from `field-trial-cleaned.csv`, and the user sends "make it a bar chart"
- **THEN** the Jev request has a `component` question whose options are the table, then the
  chart, each by its kind, title and source file, and `none`

#### Scenario: Tool options
- **WHEN** the user sends any message in a Conversation
- **THEN** the `tools` question offers read-a-file, read-a-component, save-a-file,
  show-a-table, show-an-image, write-a-document, suggest and `none`, and not hand-off

### Requirement: The hand-off tool
A prompt-based or code Trait's model SHALL hand off with the hand-off tool, whose arguments are
`mini_me`, a Mini-Me's name; `request`, what to ask; and `file`, optionally the ID of one of
the Conversation's files. The prompt SHALL list the call's `mini_mes` by name, description and
the names of their Traits under "Mini-Mes you can hand off to". The sidecar SHALL send the
core `reply.hand_off { mini_me_id, request, asset_id }` with the call's `call_id`, and give the
model any refusal as the tool's result.

#### Scenario: Assistant hands off to Profiler
- **WHEN** Assistant's model, answering "what's in #field-trial.csv?", calls hand-off with
  `mini_me: "Profiler"`, `request: "profile this table"` and the file's ID
- **THEN** the sidecar sends `reply.hand_off` with Profiler's ID, the request and the file's
  ID

#### Scenario: Unknown name
- **WHEN** the model calls hand-off with `mini_me: "Theorizer"` and no Mini-Me has that name
- **THEN** nothing is sent to the core, and the tool's result names the Mini-Mes it can
  choose

#### Scenario: Mini-Mes by their Traits
- **WHEN** the library holds Researcher, whose Workflow runs *Find Papers* and then
  *Summarize*
- **THEN** Researcher's line under "Mini-Mes you can hand off to" names *Find Papers* and
  *Summarize*

### Requirement: The model is told Jev's recommendation
When a call's `context.hand_off` names a Mini-Me, a prompt-based or code Trait's request SHALL tell the
model that Mini-Me should handle the part of the request it does not cover, and to hand off to
it with the hand-off tool. The model SHALL decide whether to hand off; without
`context.hand_off` the request SHALL say nothing about a recommended Mini-Me.

#### Scenario: Recommendation
- **WHEN** Assistant's call has `context.hand_off` with Plotter's ID
- **THEN** its first request names Plotter as the Mini-Me to hand off to with the hand-off tool

### Requirement: The core hands off for a Mini-Me without a model
When a reply completes with a recommended hand-off and without an accepted one, and none of its
Mini-Me's Workflow's Traits uses the prompt or code adapter, the core SHALL hand off as if the reply
had called the hand-off tool: to the recommended Mini-Me, with the reply's input as the
request and, as the file, the message's first referenced or attached file, or else the reply's
`context.file`. A Mini-Me with a prompt-based or code Trait SHALL hand off only through its model.

#### Scenario: Researcher hands off
- **WHEN** the user sends "find papers on late blight and write a report", Researcher, whose
  Workflow runs only *Find Papers*, answers with `context.hand_off` naming Scribe, and its
  reply completes
- **THEN** Researcher's reply shows a hand-off card to Scribe with that request, and Scribe
  answers next

#### Scenario: A model that does not hand off
- **WHEN** Assistant's reply has `context.hand_off` naming Plotter and its model calls no tool
- **THEN** no other reply starts

#### Scenario: Coder already drew the plot
- **WHEN** the user sends "@Coder #field-trial.csv what is the mean yield per variety? Make a plot
  showing it", Coder's reply has `context.hand_off` naming Plotter, and its model shows its own
  plot and calls no hand-off
- **THEN** no other reply starts
