---
name: releases
description: Claude's part in a Mini-Me release (writing the changelog), the version rules, and what to know when touching CHANGELOG.md, canary.yml, release.yml, build.yml or the version scripts. Load when preparing a release, bumping the version, or changing those files.
---

# Releases

Claude only writes `CHANGELOG.md`: propose the version and notes, write them once approved. The
maintainer sets the version, runs `npm run sync-version`, commits `chore(release): <version>` and
merges `dev` into `main`. Never run `sync-version` or open the PR into `main` unasked.

## Changelog

- Holds only the release being prepared: the app shows it as "What's new" and the GitHub release
  uses the same text.
- First line `# Mini-Me 0.8.0` is the version source.
- Sections "New", "Improved", "Fixed" (omit empty ones), plain language for users.
- The first change after a release replaces the old notes.

## Version

- `npm run sync-version` copies the changelog's version into `package.json` and
  `package-lock.json`, committing nothing. `tauri.conf.json` reads `package.json`. `Cargo.toml`'s
  `0.0.0` is unused.
- `npm run check-version` checks they agree (CI runs it).
- The version on `dev` names the next release. Canary fails while it's already released.

## Workflows

- `release.yml` runs when `main` changes and builds only an untagged version. A failed platform
  leaves the release a draft: re-run the failed jobs or merge a fix into `main`.
- `canary.yml` builds `dev` pushes that change more than Markdown, `docs/` or `openspec/`, as
  `<version>-canary.<n>`. Windows Canary is NSIS only (MSI rejects the version).
- Both share platform builds through `build.yml`; change pinned actions and bundles there.
- Never delete the pre-release tagged `canary`: its `latest.json` is the Canary update feed.
- Update files are signed with `TAURI_SIGNING_PRIVATE_KEY`; losing it breaks self-updates.
