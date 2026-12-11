# Tasks

Written to the recommendations in `design.md`'s open questions; a different answer changes the
tasks that name it.

## 1. Store and history in the core

- [ ] 1.1 In `src-tauri/src/projects/db.rs`, add the migration creating `asset_versions` and `message_file_versions` and adding `checked_modified_at` and `versions_asked_at` to `assets`, with one test that a database of the previous version upgrades and keeps its Assets; verify with `cd src-tauri && cargo test`.
- [ ] 1.2 Add `sha2` as a direct dependency and create `src-tauri/src/projects/versions.rs` with `Hash` (64 lowercase hex characters only), `keep` (hash while copying to `assets/.versions/<hash>` through a temporary file, skipped when present) and `record` (next number, nothing when the hash equals the current version's); one test that a hash that is not hex is refused and stored content is read back byte for byte; verify with `cargo test`.
- [ ] 1.3 Record the Original in `copy_in` and `store`, and the picked file's content in `relink`, in `src-tauri/src/projects/assets.rs`; verify with `cargo test`.
- [ ] 1.4 Add `check` (hash a visible Asset's file only when its size or modified time changed, record `changed_outside`, give an Asset without versions its Original) and call it where `keep_size` is called in `file_entries` and `requests::read_asset`, and when a file is opened or revealed in `src-tauri/src/ipc.rs`; verify with `cargo test`.
- [ ] 1.5 Make `refill` run `check`, store the new content and record `replaced` or `saved` after writing, with one test that the content a file had before Replace, and before a Replace that follows an outside edit, is still in the store; verify with `cargo test`.
- [ ] 1.6 In `src-tauri/src/documents.rs`, record a version when a document is closed, before a Mini-Me writes into it and when it is exported, and none while typing: add a flag to `save_document` in `src-tauri/src/ipc.rs` that the document view sets on close; verify with `cargo test` and `npx tsc --noEmit`.

## 2. Using versions in the core

- [ ] 2.1 Add `versions::list` and the `asset_versions` command, and add the version count to `FileEntry`; verify with `cargo test`.
- [ ] 2.2 Add `versions::restore` (write the version's content to the file, record `restored` with the number) and the `restore_asset_version` command, with one test that restoring gives the file the Original's bytes and adds a version without changing the others; verify with `cargo test`.
- [ ] 2.3 Add `versions::open_copy` (a read-only copy at `assets/.versions/open/<stem> (Version n).<ext>`, opened with the system's application) and the `open_asset_version` command, and empty `assets/.versions/open/` when a Project opens; verify with `cargo test`.
- [ ] 2.4 Add `versions::delete_version` and `delete_older` (keep the Original, the latest 3 and named versions), removing stored content only when no undeleted version has its hash, and the `delete_asset_version` and `delete_older_asset_versions` commands; one test that the Original and content shared with another version survive; verify with `cargo test`.
- [ ] 2.5 Add `versions::name` (up to 60 characters, empty removes it) and the `name_asset_version` command; verify with `cargo test`.
- [ ] 2.6 Make `assets::delete` delete the file's versions; verify with `cargo test`.
- [ ] 2.7 Add the limit to `Settings` in `src-tauri/src/accounts/settings.rs` (15, at least 5), `keep_asset_versions` (stores the count at which Keep all was picked), and whether the question is due to `FileEntry`; verify with `cargo test`.
- [ ] 2.8 Record the version read in `requests::read_asset` at offset 0 and in `runs/code.rs::read_inputs`, and add a `conversation_file_versions` command returning, per reply, the files read whose content is no longer the file's current content; verify with `cargo test`.

## 3. UI

- [ ] 3.1 Add the commands and types to `src/api.ts` and `src/protocol/types.ts`; verify with `npx tsc --noEmit`.
- [ ] 3.2 Add the Versions sheet in `src/components/files/` (the list with named versions titled by their name, Open, Restore with its question, Name, Delete with its confirmation, deleted versions muted) and Versions in `FileMenu.tsx`; verify with `npx tsc --noEmit`.
- [ ] 3.3 Show the version badge after a file's name in `FilesView.tsx`, opening the Versions sheet without opening the file; verify with `npx tsc --noEmit`.
- [ ] 3.4 Fold runs of unnamed versions with the same reason and author into one line that opens on a click; verify with `npx tsc --noEmit`.
- [ ] 3.5 Add Versions to the header of an open document in `src/components/documents/DocumentView.tsx`, opening the same sheet beside it; verify with `npx tsc --noEmit`.
- [ ] 3.6 Show the limit question at the top of the Versions sheet, and the line in Files saying how many files wait for an answer; verify with `npx tsc --noEmit`.
- [ ] 3.7 Add the sentence about the earlier version to the Replace question in `TakenNames.tsx`, and add the red line with the number of versions to the Delete question in `FileMenu.tsx` when the file has more than one; verify with `npx tsc --noEmit`.
- [ ] 3.8 Add the Files section with "Versions before Mini-Me asks" to `src/components/settings/GeneralPage.tsx`; verify with `npx tsc --noEmit`.
- [ ] 3.9 Show "(Earlier version)" on a reply's file chips and component sources, opening the Versions sheet with that version marked; verify with `npx tsc --noEmit`.

## 4. Check in the app

- [ ] 4.1 User check: uploading a file gives it an Original; Replace, a second PDF export and a Mini-Me writing into a document each add a version; editing a file in Excel and returning to Files adds "Changed outside Mini-Me"; saving it unchanged adds nothing; typing in a document adds one version on close; a file with several versions shows a badge that opens Versions without opening the file; Versions lists them newest first with who, why and when; a version can be named and the name cleared; a series of outside edits folds into one line that opens, and naming one of them takes it out; an open document reaches its versions from its header; Open shows the earlier content under a name with its version; Restore brings the content back and adds a version; Delete marks a version "(Deleted)" and is not offered on the Original or the current one; at 15 versions Files and the sheet ask, Delete older versions keeps the Original, the latest 3 and named versions, Keep all asks again at 30; changing the limit in Settings moves the question; a reply that read a file shows "(Earlier version)" after the file changes; deleting a file with several versions warns in red how many go with it, and removes them; a Project made before this change shows one Original per file; `assets/.versions/` holds one file per distinct content.

## Workflow follow-up

- Add a CHANGELOG line under "New".
- Update the sentence about cleaned tables and originals in `docs/using.md`.
- Archive the change, syncing the deltas into `openspec/specs/`.
- Ask the user, then open the PR into `dev` (closes #254).
