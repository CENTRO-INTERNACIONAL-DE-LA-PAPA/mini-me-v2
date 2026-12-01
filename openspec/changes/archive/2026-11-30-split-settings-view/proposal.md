# Proposal

## Why

`src/components/settings/SettingsView.tsx` is 1,278 lines holding all five Settings pages and
their rows, so changing one page means reading the others (#222).

## What Changes

- Each Settings page moves to its own file in `src/components/settings/` (`GeneralPage`,
  `ModelsPage`, `AccountsPage`, `DeveloperPage`, `AboutPage`), with the rows only it uses.
- The rows every page shares (`SettingRow`, `SwitchRow`, `AccountCard`, `StatusLabel`) move to
  `SettingRows.tsx`; `KeyRow` and the provider list stay with Accounts, which Models imports.
- `SettingsView.tsx` keeps the Settings screen and its page list.
- #222's `DocumentView` and `App.tsx` splits are left out.

No behaviour changes.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

None: code moves only (`skip_specs`).

## Impact

- `src/components/settings/`. Nothing outside it imports more than `SettingsView`.
- No new dependency, external service, credential or cost to the user.
