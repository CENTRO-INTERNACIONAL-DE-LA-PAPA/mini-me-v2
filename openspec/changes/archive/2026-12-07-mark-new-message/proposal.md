# Proposal

## Why

When other Mini-Mes replied since a Mini-Me's last reply, their replies and the new message reach
the model as one user turn, and nothing marks which part to answer. In #276 Assistant answered
Coder's earlier, unfinished request instead of "Add #mean_yield_per_variety.png to #Mean Yield by
Variety in Field Trial.qmd".

## What Changes

- The model's last turn puts a fixed label right before the text to answer: "The user's new
  message, to answer now:" for a message from the user, and "<Mini-Me>'s request, handed to you,
  to answer now:" for a reply started by a hand-off.
- This applies to every Trait that sends earlier messages as chat turns: prompt-based Traits and
  code Traits.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `ai-providers`: "Earlier messages as chat turns" marks the text to answer.

## Impact

- Sidecar only: the model request the prompt and code adapters build. No protocol, context or
  stored data changes; no new service, credential or cost.
- Out of scope: how earlier turns are laid out (merging, "<Name> replied:"), the data adapters,
  and Jev's questions.
