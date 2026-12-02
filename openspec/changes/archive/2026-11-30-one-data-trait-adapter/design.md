# Design

## Context

See proposal.md - Why. Each class imports `replies` inside `run`, since pandas and pointblank
take a second to load and most calls never need them.

## Decisions

**Function by name.** A `DataTrait` keeps the name of its `replies.py` function and looks it
up with `getattr` after importing `replies` in `run`, keeping the on-demand import. A
misspelled name fails the first time that Trait runs. Alternative: a lambda per Trait that
picks the function from the loaded module; longer on every line for little gain.

**Providers.** `needs_model` (default true) gives `providers=tuple(PROVIDER_NAMES)`; Profile
Data, which needs no model, sets it false.

**Registration.** `load_adapters` lists `*DATA_TRAITS` where the 13 instances are today, in the
same order.

## Risks / Trade-offs

- [A misspelled function name] → Fails on that Trait's first run with an `AttributeError`,
  reported as a failed reply; using the Trait once shows it.

## Migration Plan

Code only. Rollback is reverting the merge.
