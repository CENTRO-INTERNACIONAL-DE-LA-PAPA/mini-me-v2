# Proposal

## Why

Deleting a Conversation (`conversations::delete`) and deleting a comment thread
(`comments::delete`) each list the same ten database steps. The lists have already drifted in
order; a table added to one list and not the other would leave orphaned rows behind (#222).

## What Changes

- One function in `conversations.rs` deletes a Conversation's rows in one transaction; both
  deletes call it after their own check (the Conversation exists, or the thread exists).
- #222's `kind` column on Conversations is left out: the rule that tells threads from
  Conversations already lives in one helper (`comments::not_a_thread`).

No behaviour changes.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

None: code moves only (`skip_specs`).

## Impact

- `src-tauri/src/conversations.rs` and `src-tauri/src/documents/comments.rs`.
- No migration, dependency, external service, credential or cost to the user.
