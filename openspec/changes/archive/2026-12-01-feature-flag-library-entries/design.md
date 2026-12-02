# Design

## Context

The Rust core already owns the whole feature-flag system: `FEATURES` in
`src-tauri/src/app/features.rs`, the on/off state in the app settings
(`Settings::active_features`, with Canary starting all flags on), and the IPC the UI and the
sidecar use to ask which flags are on. The core also owns the library: `Library::builtin()`
parses `src-tauri/library/builtin.json`, merges `library.json`, and serves every listing from
there — the `@` list and Library view through `Library::summaries()` / `trait_summaries()`,
and routing and hand-off through `RouteMiniMe::all` in `src-tauri/src/sidecar/link.rs`. The
sidecar keeps no copy of the library; it only ever receives the lists the core sends.

See proposal.md for the motivation; the delta specs state the requirements.

## Goals / Non-Goals

**Goals:**

- A built-in Mini-Me or Trait definition can name a feature flag, and while the flag is off
  the entry is absent from the `@` list, the Library view, and everything the core offers to
  routing and hand-off.
- One visibility rule, applied in one place, so all consumers see the same set.
- A startup check that a `feature_flag` names a flag the release carries.

**Non-Goals:**

- Gating user-made entries (the field is ignored for them — see Decisions).
- Any new flag UI, storage, or sidecar logic.
- Per-Project flag state.

## Decisions

**1. The field is a plain optional flag ID on the definitions.**
`TraitDef` and `MiniMe` each gain `feature_flag: Option<String>`, deserialized with
`#[serde(default, skip_serializing_if = "Option::is_none")]` so existing `builtin.json` and
`library.json` files are unchanged. Alternatives: a nested struct (id + display name) —
rejected, nothing beyond the ID is needed; a separate "hidden" list in code — rejected, it
would live outside the definitions and drift from them.

**2. The filter lives in the Rust core, at the listing points.**
Visibility is computed where the core builds its lists: `Library::summaries()`,
`Library::trait_summaries()` and `RouteMiniMe::all` each take the set of active flag IDs and
drop entries that are not visible. The UI and the sidecar never see hidden entries, so no UI
logic, no protocol field and no sidecar code change are needed, and the feature-flags rule
that "the core is the only owner of which flags are on" keeps holding. Alternative: send the
full list plus the active flags and let the UI filter — rejected: the same rule would then
have to exist in the UI, and the sidecar's routing and hand-off lists would still need the
core-side filter.

**3. The active flags are passed in as a set of IDs.**
Each listing function takes `&HashSet<String>` (the active flag IDs). The IPC handlers
(`list_mini_mes`, `list_library`) and the two routing call sites build it from
`settings.active_features(is_canary)`, the same source the Feature flags section uses, so
every surface answers from one truth. `ipc.rs` already has an `active_feature_ids` helper for
this.

**4. A Mini-Me is visible only while it and all of its Traits are visible.**
A Mini-Me's own flag must be on, and every Trait its Workflow references must be visible.
The built-in EDA and Diagnostic Analytics are caught by their own flag; the rule that a
user-made Mini-Me over a hidden Trait is hidden falls out of the same check, because a
user-made Mini-Me has no flag of its own.

**5. `problems()` rejects a `feature_flag` that names no flag in `FEATURES`.**
The existing consistency check already runs against the built-in library at startup and is
debug-asserted by `Library::builtin()`; a new check per flagged definition keeps a typo in
`builtin.json` from silently hiding an entry forever.

**6. The field is ignored on user-made entries.**
`library.json` is stored "in the built-in library's format", so a hand-edited file could
carry the field. Honouring it would make a private file a way to gate entries the app did
not intend to gate; rejecting the entry would turn a stray field into a skip. Ignoring it
is the least surprising option, and matches the specs, which gate built-in entries.

**7. Canary needs no special handling.**
Canary already starts every flag on, so Canary users see EDA and Diagnostic Analytics from
the first launch and stable users do not until the flag's ID is entered — the intended split.

**8. The flag is turned on by its ID; the separate key goes away.**
`Feature` no longer carries a `key`: the ID is what the tester enters in Settings →
Developer, so there is one string to remember and one to match, and `matching` compares the
entered text against `id`.

**9. The UI refetches when a flag changes.**
The `@` list and the Library view read the core's lists; for the change to "show at once"
when a flag is turned on in Settings → Developer, the flag toggle must trigger a refetch of
the Mini-Me list (and the Library view's lists when it is open). The apply phase confirms
how the UI currently reacts to settings changes and uses the existing refresh path.

## Risks / Trade-offs

- [A tester's user-made Mini-Me runs a Trait that is later gated] → the Mini-Me disappears
  from the `@` list and routing while the flag is off. Accepted: that is the designed
  behaviour, and its earlier replies keep showing with the neutral pill.
- [Gating a Trait that a stable Mini-Me shares would hide the stable Mini-Me] → the rule in
  Decision 4 makes this a data decision at definition time; this change gates only the eight
  Traits that EDA and Diagnostic Analytics exclusively use.
- [The three listing points drifting apart] → one visibility predicate and one source for
  the active IDs (Decisions 2 and 3) keep them in step; the `problems()` check and the
  existing `the_builtin_library_has_no_problems` test catch definition-level mistakes.

## Migration Plan

No persisted data changes: the field is optional and absent from every existing file, and
`library.json` files round-trip unchanged. Rollback is reverting the change.

## Open Questions

None.
