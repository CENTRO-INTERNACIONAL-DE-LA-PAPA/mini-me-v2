# Design

## Context

See proposal.md - Why. Both deletes lock the Project, run their check, then run the same ten
statements in one transaction; they differ only in the order of the `components` and
`message_steps` statements, which both reference `messages` and not each other.

## Decisions

**The shared steps live in `conversations.rs`**, as `delete_rows(state, conversation_id)`,
since they delete a Conversation's rows and a thread is a Conversation. It takes the locked
`ProjectState`, so each caller's check and the delete happen under one lock, as today. It uses
`conversations::delete`'s order.

**`comments::delete` keeps its check and its error** ("Comment thread not found") and calls
`delete_rows`; `conversations::delete` keeps `require_conversation`.

## Risks / Trade-offs

- [The statement order changes for threads] → `components` and `message_steps` do not
  reference each other, so either order deletes the same rows.

## Migration Plan

Code only. Rollback is reverting the merge.
