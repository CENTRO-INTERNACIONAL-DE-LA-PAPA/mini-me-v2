## MODIFIED Requirements

### Requirement: Tools offered to the model
A prompt-based Trait's model SHALL be offered, on every call, every tool that has a form for
models: read-a-file, read-a-component, hand-off, save-a-file, show-a-table, show-an-image,
write-a-document and suggest. The tools offered SHALL NOT depend on the Trait, nor on whether the call answers a
comment thread.

#### Scenario: Assistant's tools
- **WHEN** Assistant answers in a Conversation
- **THEN** its model is offered read-a-file, read-a-component, hand-off, save-a-file,
  show-a-table, show-an-image, write-a-document and suggest

#### Scenario: Assistant in a comment thread
- **WHEN** Assistant answers "@Assistant is this clear?" in a comment thread
- **THEN** its model is offered the same tools

#### Scenario: Scout's tools
- **WHEN** Explorer answers with *Scout*
- **THEN** its model is offered the same tools as Assistant's

### Requirement: Likely tools in the request
When a call's `context.tools` is not empty, a prompt-based or code Trait's model request SHALL
name those of the tools it is offered as likely useful, in their order. The model SHALL still be
offered every tool its adapter offers, and an empty `context.tools`, or one naming none of them,
SHALL add nothing to the request.

#### Scenario: Hint
- **WHEN** a call's `context.tools` is `["show_table", "save_file"]`
- **THEN** its first request says show_table and save_file are likely useful, and the model is
  offered every tool

#### Scenario: No hint
- **WHEN** a call's `context.tools` is empty
- **THEN** its first request names no likely tools

#### Scenario: A tool Coder does not have
- **WHEN** Coder's call has `context.tools` `["suggest", "read_file"]`
- **THEN** its first request names only read_file as likely useful
