# Proposal

## Why

The team needs to know roughly where installations are used: the country, and the city where it
can be told. From the `installation-enroll-ip` change in mini-me-services, the ingestion service
stores the public IP address each installation enrolls from, and the country and city that address
points to. Sharing is then no longer anonymous, so the app's description of sharing has to say what
CIP keeps. Workshop participants are told about it.

## What Changes

- The text that describes the "Share usage data with CIP" switch, in the welcome dialog and in
  Settings, stops saying that sharing is anonymous and says that CIP keeps the IP address this
  computer registered from and its approximate location.
- `docs/usage-data-api-contract.md`, this repository's copy of the service's contract, documents
  what `POST /v1/enroll` now stores, in step with the service's own copy.
- Nothing changes in what the app sends or in any request or response body: the service reads the
  address from the connection.

Out of scope:

- The service side (migration, enroll handler, GeoLite2 lookup and its monthly update, MaxMind
  credentials): the `installation-enroll-ip` change in mini-me-services.
- Any identifier for the computer (MAC address, the operating system's machine ID).
- A history of addresses, updating them after enrollment, or a retention window.
- Showing the user what was recorded, or any new setting or switch.

No new external service, credential or cost in this repository.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `usage-data`: the sharing switch's description tells the user that CIP keeps the address the
  computer registered from and its approximate location.

## Impact

- `src/components/shell/WelcomePanel.tsx` and `src/components/settings/AboutPage.tsx` (wording
  only), `docs/usage-data-api-contract.md`, `CHANGELOG.md`.
- No change to the Rust core, the sidecar or the event protocol.
- Released together with the service change. Older beta installations keep showing the old text
  until they update.
