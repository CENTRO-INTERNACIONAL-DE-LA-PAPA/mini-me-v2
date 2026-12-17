---
name: add-trait
description: Rules and steps for adding or changing Mini-Me's Traits, Mini-Mes, Workflows, sidecar adapters and tools. Load when a task touches builtin.json, a Trait or Mini-Me, a Workflow, sidecar/adapters, sidecar/tools, context.py or sidecar/workflow.
---

# Traits, Mini-Mes, adapters and tools

## Library

- Built-ins: `src-tauri/library/builtin.json` (embedded, read-only). User-made: `library.json` in the
  Mini-Me Data folder, merged in by `library/user_library.rs`.
- **A prompt-based Trait needs no code:** add it with `"adapter": "prompt"` and its
  `instructions`, plus a Mini-Me whose Step uses it.
- Name Traits as imperative verbs in Title Case ("Summarize", "Find Papers"), never agent nouns
  ("Summarizer"). Needing "and" means two Traits.
- A Trait's `icon` is a name from `src/lib/traitIcons.ts`. A Trait lists no tools.
- A Mini-Me needs a `group` (`thinking`, `literature`, `data`); a missing or unknown one fails the
  load.
- Placeholder Traits run on `echo`; no Mini-Me may use one.
- `Library::problems()` (`library.rs`) refuses broken Workflows at load; a debug assertion runs it
  on `builtin.json`.
- IDs stay stable (user libraries reference them): rename the `name`, never the `id`. Removing a
  Trait or adapter that user libraries may use is a breaking change.

## Workflows

- Stored as data, compiled to LangGraph only in `workflow/graph.py`.
- A Workflow that is more than one Trait Step ends with a model-written summary
  (`workflow/summary.py`) and none of its Steps stream. Only a one-Trait-Step Workflow streams.
- Condition and loop decisions are structured answers limited to the labels or `repeat`/`stop`
  (`workflow/decide.py`).
- A paused run's state is opaque to the core (`workflow/state.py`); the core only stores it.

## Adapters

1. Write the class in `adapters/` (data adapters in `adapters/data/`) with an `AdapterInfo`: `id`
   and the `providers` it may ask secrets for. Any AI provider in `providers` gives it
   `ctx.model`.
2. Register it in `load_adapters()` (`adapters/__init__.py`).
3. Point the Trait's `adapter` at the `id`.

Rules:

- Save files and show components only through tools, never `ctx.write_asset` or `ctx.component`.
  Reads (`ctx.read_component`, `ctx.results`) may be direct.
- Fail with `TraitError(code, message)`. The message speaks as the Mini-Me ("I couldn't …") and
  names the model only when the problem is that model's.
- Check `ctx.cancelled` in long work; wrap blocking calls in `asyncio.to_thread`.
- Provider specifics stay inside the adapter: a new provider changes neither core nor UI. Model
  setup and provider error messages live in `adapters/providers.py`.
- Model-driven adapters reuse the tool loop in `adapters/model_chat.py` (`prompt` and `code` do).
- Data adapters: the model only picks from a fixed catalogue (`adapters/data/catalogue.py`) and
  never sees rows; pandas or pointblank compute every result.
- Jev's hints on `ctx` (`tools`, `file`, `picked_component`, `recommended_hand_off`) never remove
  options.

## Tools

1. Write it in the matching `tools/` module; it acts only through `ctx`, so the core's checks
   apply.
2. Name it in `tools/__init__.py`. To offer it to models, add its form (name, description, JSON
   Schema) in `tools/model.py` and its name to the model tool lists in `tools/__init__.py`.
3. Raise `ToolError` on failure: it ends an adapter's call, while the `prompt` adapter returns the
   message to the model.

A Trait that needs a new core request follows the `add-protocol-event` skill.
