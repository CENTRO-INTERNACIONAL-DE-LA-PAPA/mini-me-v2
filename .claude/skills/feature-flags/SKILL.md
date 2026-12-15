---
name: feature-flags
description: Adding, checking and removing Mini-Me feature flags, which ship unfinished features switched off. Load when a task gates a feature behind a flag, touches features.rs or useFeatureFlags, or a builtin.json entry's feature_flag.
---

# Feature flags

A flag ships an unfinished feature switched off. A tester turns it on by entering its ID in
Settings, Developer, Feature flags. Canary (and `tauri:dev`) lists every flag, off, without the ID
field. IDs are public in the code: a flag hides work, it isn't access control.

The flag machinery stays even when no flags exist. Never remove it or report it as unused.

## Adding

Add it to `FEATURES` in `src-tauri/src/app/features.rs`, then tell the testers the ID:

```rust
pub const FEATURES: &[Feature] = &[Feature {
    id: "dark-theme",
    name: "Dark theme",
    description: "A dark version of every screen.",
}];
```

Keep the ID stable across versions; a new ID is a new flag. When the feature is done, remove the
flag and its checks.

## Checking

UI:

```tsx
const { flags } = useFeatureFlags(); // src/hooks/useFeatureFlags.ts
const darkTheme = flags.some((flag) => flag.id === "dark-theme" && flag.on);
```

Adapter, during a call:

```python
if await ctx.feature_on("dark-theme"):
    ...
```

Library entry: a built-in Trait or Mini-Me in `builtin.json` with `"feature_flag": "<id>"` is
hidden from the `@` list, the Library and routing while the flag is off. A Mini-Me using a hidden
Trait is hidden too.
