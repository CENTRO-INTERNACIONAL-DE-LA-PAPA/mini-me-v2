# Proposal

## Why

A new user meets Mini-Me without being asked for their name or whether to share usage data with
CIP. Both choices live only in Settings, which many users never open. Sharing is on by default,
so a user can share without ever having seen the choice (#298).

## What Changes

- A welcome panel opens at launch until the user has completed or skipped it once, in Mini-Me
  and Mini-Me Canary alike. Existing installs see it once as well.
- The panel is a centered sheet over the dimmed app. It welcomes the user, explains why it asks for
  their name and why sharing usage data with CIP matters, and holds a name field and a "Share
  usage data with CIP" switch.
- The name field saves to the same profile name as Settings → General → "Your name", with the
  same rules. The switch is the same setting as in Settings → About.
- "Get started" saves the name, if one was typed, and closes the panel for good. "Skip" closes it
  for good without saving a name. Either way, the switch keeps whatever it is set to.

## Capabilities

### New Capabilities

- `onboarding`: the welcome panel, when it opens, what it holds and how it closes.

### Modified Capabilities

None. The name and the sharing switch keep their rules in `user-profile` and `usage-data`.

## Impact

- Rust core: one new setting recording that onboarding is done, and two IPC commands.
- UI: a new Dialog component (shadcn, Base UI) restyled to DESIGN.md; the welcome panel, opened
  from `App.tsx`; the sharing switch row shared between Settings → About and the panel.
- `CHANGELOG.md`: a "New" line.
- No new external service, credential or cost.

Out of scope: the conversational onboarding (#90), setting up an AI API key (#161), and any data
beyond the name and the sharing switch.
