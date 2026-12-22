# Proposal

## Why

The Workflow editor lists Traits in the library's own order, so a Trait is hard to find once
there are many (#286).

## What Changes

- The Trait lists in the Workflow editor are sorted by name, A to Z: the Trait picker when a
  Trait step is dropped on the canvas, and the Trait dropdown in the Step inspector. Case is
  ignored and numbers go in natural order, so "Trait 2" comes before "Trait 10".

Out of scope: the order of Traits anywhere else in the app.

No new external service, credential or cost.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `workflow-editor`: the order of its Trait lists.

## Impact

- UI: `src/components/library/MiniMeEditor.tsx`, which passes the Traits to `WorkflowCanvas` and
  `StepInspector`.
- No core, sidecar, protocol or storage change.
