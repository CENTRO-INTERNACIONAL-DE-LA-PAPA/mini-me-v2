# Tasks

## 1. Wording and contract

- [ ] 1.1 In `src/components/shell/WelcomePanel.tsx`, replace the switch description with the
  user's wording (design.md Open Questions 1); verify by opening the welcome dialog in a fresh
  Canary profile and reading it
- [ ] 1.2 In `src/components/settings/AboutPage.tsx`, change the switch's description and its
  connected status to the user's wording; verify in Settings > About with sharing on and connected
- [ ] 1.3 In `docs/usage-data-api-contract.md`, document under `POST /v1/enroll` what the service
  stores on a `201` (address, country, city), that a `200` retry and every other endpoint leave
  them unchanged, copied from the service's contract once its `installation-enroll-ip` change
  settles it; verify the two copies read the same for `POST /v1/enroll`

## Workflow follow-up

- Add a line to `CHANGELOG.md` saying that the sharing description now tells users CIP keeps the
  IP address their computer registered from and its approximate location.
- Archive the change with `/openspec-archive-change`, syncing the `usage-data` delta.
- After asking, open the pull request into `dev`, released together with the service change.
