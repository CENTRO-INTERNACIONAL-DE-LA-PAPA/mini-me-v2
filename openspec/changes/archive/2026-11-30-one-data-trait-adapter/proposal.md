# Proposal

## Why

The 13 data Traits each have a sidecar adapter class in `adapters/data/__init__.py` that
differs from the others only in its ID, whether it needs a model, and the `replies.py`
function it calls; adding or changing a data Trait means copying or editing a whole class
(#222).

## What Changes

- One `DataTrait` adapter, built with a Trait's adapter ID, the name of its `replies.py`
  function and whether it needs a model, replaces the 13 classes; `DATA_TRAITS` lists the 13,
  one line each, and `load_adapters` registers them.
- `Adapter.info` is declared as an attribute any adapter may set, not only on the class.
- `replies.py` and the computation modules stay as they are; #222's one-module-per-Trait
  split and shared `tables/` package are left out.

No behaviour changes: the same adapters, with the same IDs and providers, run the same
functions.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

None: code only (`skip_specs`).

## Impact

- `sidecar/src/mini_me_sidecar/adapters/data/__init__.py`, `adapters/__init__.py`,
  `adapters/base.py`.
- No new dependency, external service, credential or cost to the user.
