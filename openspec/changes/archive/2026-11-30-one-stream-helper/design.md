# Design

## Context

See proposal.md - Why. The reply's loop already lives in `prompt._stream`, which also keeps
the finish reason, model name and token usage (`ENDING_FIELDS`). The draft checks the content
filter on every piece; the reply and the Workflow summary check it on how the answer ended.

## Decisions

**`stream(chat, messages, write, cancelled=None) -> Streamed`** in `adapters/providers.py`,
next to `filtered` and `provider_error`. `Streamed` holds `wrote`, `ending`, the whole `reply`
and `cancelled`. `write` gets each piece of text, so the reply can put its paragraph break
before the first one. `ENDING_FIELDS` moves with it.

**Errors stay with the callers.** The reply logs the error before mapping it, the draft maps it
in its outer handler, and the Workflow summary maps it directly; moving that into the helper
would change what each logs.

**The draft checks the content filter on how the answer ended,** like the reply. The finish
reason arrives with the last piece, so it is caught at the same point.

## Risks / Trade-offs

- [The draft writes the last piece before raising on a filtered answer] → The filter's finish
  reason comes on the final piece, which carries no text in practice; the draft keeps what was
  written either way, as on any error.

## Migration Plan

Code only. Rollback is reverting the merge.
