# Proposal

## Why

Mini-Me still presents itself as a research tool for scientists at CIP: in its model prompts,
the built-in Traits' instructions, Settings → About and its planning context. It has grown into
a tool for building mini versions of yourself that work the way you do, in any field (#300).
The prompts matter most: they tell every model its user is a CIP scientist.

## What Changes

- The prompt adapter's system prompt says the model works for the person using Mini-Me, whose
  work can be in any field, in place of CIP scientists doing agricultural research.
- Built-in Trait instructions say "for the user" in place of "for a researcher", and *Assist* is
  a general assistant, no longer "a research assistant for scientists at CIP".
- Settings → About describes Mini-Me with the new positioning.
- The package description and `openspec/config.yaml`'s project context and glossary follow.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `ai-providers`: the system prompt's statement of who the model works for.
- `mini-mes`: Assistant is a general assistant.
- `reply-logic`: logic entries use plain wording, not wording "for scientists".

## Impact

- `src-tauri/library/builtin.json`: instructions of *Summarize*, *Assist*, *Scout*, *Run
  Python*, *Model*, *Predict*, *Validate Data*, *Clean Data*, *Join Data* and *Plot*.
- `sidecar/src/mini_me_sidecar/adapters/model_chat.py`: the system prompt's context.
- `src/components/settings/AboutPage.tsx`, `src-tauri/Cargo.toml`, `openspec/config.yaml`.
- No new external service, credential or cost. Models lose the agricultural domain hint, so a
  provider may decline some plant-pathogen requests more often.

Out of scope: research-specific Mini-Mes and Traits (Researcher, Theorist, *Find Papers*, Asta,
CIP's Archivist), facts about CIP that stay true (who makes Mini-Me, CIP's Dataverse, sharing
usage data with CIP), and scenario titles and examples in specs that use research as their
example.
