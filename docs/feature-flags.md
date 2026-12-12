# Feature flags

A feature flag ships an experimental feature in the normal release, switched off. A tester adds
it by entering the feature's ID in Settings → Developer → Feature flags, so they can try it
without a separate build. An added flag starts switched on and stays listed when it is switched
off. Mini-Me Canary (and `npm run tauri:dev`) lists every flag, switched off, with no ID field.

IDs are plain text in the code, which is open source. A flag hides unfinished work; it is not
access control.

## Adding a flag

1. Add the flag to `FEATURES` in `src-tauri/src/app/features.rs`:

   ```rust
   pub const FEATURES: &[Feature] = &[Feature {
       id: "dark-theme",
       name: "Dark theme",
       description: "A dark version of every screen.",
   }];
   ```

2. Tell the testers the ID.

Keep a flag's ID the same across versions: a new ID counts as a new flag, and testers have to
enter it again. Once the feature is finished, remove the flag and its checks.

## Gating a library entry

A built-in Mini-Me or Trait in `src-tauri/library/builtin.json` can carry a `feature_flag`
naming one of the flags. While the flag is off the entry is hidden from the `@` list, the
Library view and routing; turning the flag on shows it at once. A Mini-Me whose Workflow runs
a hidden Trait is hidden with it.

## Checking a flag

In the UI:

```tsx
import { useFeatureFlags } from "../../hooks/useFeatureFlags";

const { flags } = useFeatureFlags();
const darkTheme = flags.some((flag) => flag.id === "dark-theme" && flag.on);
```

In a Trait's adapter, during a call:

```python
if await context.feature_on("dark-theme"):
    ...
```
