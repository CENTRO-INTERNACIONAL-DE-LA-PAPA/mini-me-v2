# Proposal

## Why

A file that is replaced, exported again or edited in another application loses its earlier
content, and nothing records which content of a file a reply used (#254). A scientist who cleans
a raw table by hand in Excel cannot get the raw table back, and an analysis made last week
silently points at this week's data. This change keeps versions of every file in a Project, so
earlier content can be seen and restored and a reply can say which version it read.

## What Changes

- Every Asset has a history of versions, kept by the Rust core. The first is the **Original**
  and is never deleted; the latest is the current content of the file.
- A version is recorded when a file is added, when a Mini-Me saves it, when it is replaced
  (Replace, exporting a PDF again, choosing a new file for a missing one), when it is restored,
  and when Mini-Me finds that the file was changed in another application.
- Version content is stored once per distinct content, named by its SHA-256 hash, in
  `assets/.versions/` inside the Project folder. The file the user works with stays at
  `assets/<name>`.
- In Files, a file with more than one version shows a badge with its version number; clicking
  it, or **Versions** in the file's "…" menu, opens a sheet listing the file's versions, newest
  first, with who made each, why and when. From there the user can open an earlier version,
  restore it, name it or delete it. An open document reaches the same sheet from its header.
- A version can be given a name, such as "Field raw". Runs of unnamed automatic versions fold
  into one line, so named versions stand out.
- Restore puts an earlier version's content back in the file and records that as a new version;
  nothing in the history is rewritten.
- When a file reaches 15 versions, Mini-Me asks whether to delete older versions or keep them
  all. Nothing is deleted without that answer. The number is a setting.
- A reply records the version of each file it read. Where the reply shows that file, the chip
  says "(Earlier version)" once the file has moved on.
- The Replace question says that the current content stays as an earlier version.
- Hidden Assets get a version only when they are saved; they are not checked for outside
  changes.

## Capabilities

### New Capabilities

- `asset-versions`: the history of an Asset's versions, where version content is kept, when a
  version is recorded, seeing, opening, restoring and deleting versions, the version limit, and
  the versions a reply read.

### Modified Capabilities

- `assets`: Replace keeps the earlier content as a version; a file changed outside Mini-Me gets
  a version as well as its new size; deleting a file deletes its versions; the file menu gains
  Versions.

## Impact

- Rust core: a new `src-tauri/src/projects/versions.rs` (store and history),
  `src-tauri/src/projects/assets.rs` (every path that stores, replaces, restores or deletes a
  file), `src-tauri/src/projects/db.rs` (a migration adding the history tables),
  `src-tauri/src/documents.rs` (when a document takes a version),
  `src-tauri/src/sidecar/runs/requests.rs` and `runs/code.rs` (recording what a reply read),
  `src-tauri/src/accounts/settings.rs` (the limit) and new commands in `src-tauri/src/ipc.rs`.
- New direct dependency: the `sha2` crate, which `Cargo.lock` already carries through other
  dependencies, so the app does not grow.
- UI: `src/components/files/` (the Versions sheet, the version badge, the limit question),
  `src/components/documents/DocumentView.tsx` (Versions in the header),
  `TakenNames.tsx` (the Replace wording), `src/components/settings/GeneralPage.tsx` (the limit)
  and the file chips in replies.
- Disk: a Project's files take about twice the space, since the store keeps a copy of each
  file's current content beside the file itself.
- No sidecar change, no new protocol event, no new external service, credential or cost.

## Out of scope

- Sending versions to a server or sharing them between computers.
- DVC, pins, Git or Delta Lake inside a Project.
- Comparing two versions (a diff).
- Storing only the difference between versions; each version is a whole copy.
- Parquet or another format for tables (#31).
- Noticing files added to the `assets` folder outside Mini-Me.
- Recording the version of the files attached to the user's own messages; the reply that reads
  them records it.
