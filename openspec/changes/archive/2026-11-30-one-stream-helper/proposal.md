# Proposal

## Why

A Mini-Me's reply (`adapters/prompt.py`), a Workflow's summary (`workflow/summary.py`) and a
document draft (`documents.py`) each stream a model's answer with their own copy of the same
loop, and the copies have drifted (#222).

## What Changes

- One `stream` helper in `adapters/providers.py` runs the loop: passes each piece of text on,
  stops when the call is cancelled, collects how the answer ended (finish reason, model, token
  usage) and the whole message.
- The three callers use it and keep their own error mapping and their own messages for an
  answer the content filter stopped or an empty answer.
- `summary.py` (the Overview summary and titles, not streamed) and the error wording stay as
  they are; #222's other sidecar items are left out.

No behaviour changes.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

None: code only (`skip_specs`).

## Impact

- `sidecar/src/mini_me_sidecar/adapters/providers.py`, `adapters/prompt.py`,
  `workflow/summary.py`, `documents.py`.
- No new dependency, external service, credential or cost to the user.
