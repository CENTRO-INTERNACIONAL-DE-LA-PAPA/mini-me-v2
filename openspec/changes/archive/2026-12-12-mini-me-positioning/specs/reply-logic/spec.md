# Spec Delta

## MODIFIED Requirements

### Requirement: Plain-language content and privacy boundary
Logic entries SHALL use short, plain, sentence-case wording. They SHALL NOT contain raw
prompts, raw AI model output, raw Tool call JSON, Python source code, stack traces or secrets.
`secret.get` requests SHALL never be recorded as logic entries.

#### Scenario: Tool call is summarized without raw JSON
- **WHEN** Assistant calls `read_file` on `field_notes.txt`
- **THEN** the logic entry names `field_notes.txt` and its size in plain language with no raw
  JSON, prompt text or file content dump

#### Scenario: Secrets are never recorded
- **WHEN** a Trait requests an API key or Ai2 token via `secret.get`
- **THEN** no `logic.added` event is created for that request
