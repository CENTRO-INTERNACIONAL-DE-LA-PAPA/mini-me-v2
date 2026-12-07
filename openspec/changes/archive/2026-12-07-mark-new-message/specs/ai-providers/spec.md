## MODIFIED Requirements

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
