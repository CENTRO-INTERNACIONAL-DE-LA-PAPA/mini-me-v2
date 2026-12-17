# Design

## Context

An Asset is a row in `project.sqlite` (`id`, `name`, `rel_path`, `size_bytes`, …) and one file,
`assets/<name>` or `assets/.hidden/<name>`. Everything outside the registry addresses it by ID.

What happens to a file's content today, in `src-tauri/src/projects/assets.rs`:

- `copy_in` and `store` create a file; a taken name gets a suffix, so a Mini-Me saving
  `trial_cleaned.csv` twice makes a second Asset, not a second version.
- `refill` is the one function that writes over an existing file: Replace, exporting a PDF again
  (`replace_or_write_generated`) and adding a file under a missing Asset's name. The earlier
  content is lost.
- `documents::write` writes a document over itself on every save: typing, closing, exporting, a
  draft ending.
- `relink` gives a missing Asset another file.
- A file changed in another application is noticed only by its size: `keep_size` runs when Files
  lists (`file_entries`) and when a Trait reads the first chunk (`requests::read_asset`).
- `delete` removes the file and keeps the row, so references show "(Missing)".

A reply reads files through `asset.read` (`requests::read_asset`) and as code-run inputs
(`runs/code.rs::read_inputs`). Neither records what was read.

`Cargo.lock` already carries `sha2` and `hex` through other dependencies. The UI has no toast
or notification component; questions are popovers under the button that raised them
(`TakenNames.tsx`, DESIGN.md "Popovers, tooltips, menus").

## Goals / Non-Goals

**Goals:**
- Earlier content of a file survives Replace, a new export, a restore and an edit made in
  another application.
- A reply can say which content of a file it read.
- The user's file stays where it is, `assets/<name>`, opened and edited as today.
- One mechanism for every kind of file, owned by the Rust core.

**Non-Goals:**
- A remote, sharing between computers, diffs, storing differences between versions.
- Changing how tables are stored (#31).

## Decisions

These are the decisions made before drafting.

**The store is hand-written in the Rust core.** No DVC, pins, Git, Delta Lake or
content-store crate. The format on disk stays under the project's control, which matters for
migrations, and the core already owns every write to a Project.

**Content is stored by hash in `assets/.versions/<hash>`.** One file per distinct content,
inside the Project folder, so a Project stays one self-contained folder.

**The history is a table in `project.sqlite`.** Each version belongs to an Asset by ID, so it
follows the file through Rename and Replace.

**Every visible Asset is versioned, tables included.** One mechanism; Delta Lake for tables is
left out.

**Hidden Assets get a version only when they are saved.** They are not checked for changes made
outside Mini-Me.

**A version is recorded** when a file is added, when a Mini-Me saves it, before and after a file
is written over (Replace, exporting a PDF again), and when the file's content is found to differ
from its latest version, compared by hash.

**Restore records a new version.** The history is never rewritten.

**A reply records the version of each file it read.**

**The limit is 15 versions, and it can be changed.** On reaching it the user is asked whether to
delete older versions or keep going. Nothing is deleted without that answer.

**The Original is never deleted.**

**No remote.**

**Files marks a file that has versions with a clickable badge, and the Versions sheet follows
Figma's history panel:** versions can be named, runs of automatic versions fold into one line,
and an open document reaches its versions from its own header.

**Versions fold when they are neighbours, unnamed, and share a reason and an author.** Runs of
two or more show as one line. The Original, the current version and named versions never fold.

**A name protects a version.** "Delete older versions" keeps the Original, the latest 3 and
every named version.

**Naming and folding are part of this change,** not a later one.

**Deleting a file deletes its versions, and the question says so in red.** Delete keeps meaning
"this is gone and can't be undone", so the confirmation carries a line in `--destructive` with
the number of versions that go with the file.

## How it fits together

Ownership: the Rust core owns the store, the history, the checks and the limit. The UI lists
versions and asks the questions. The sidecar is not involved: it reads and writes files through
`asset.read` and `asset.write` as today, and the core records versions behind those calls.

**Tables** (one migration in `db.rs`):

```sql
CREATE TABLE asset_versions (
    id            TEXT PRIMARY KEY,           -- UUIDv7
    asset_id      TEXT NOT NULL REFERENCES assets(id),
    number        INTEGER NOT NULL,           -- 1 is the Original
    hash          TEXT NOT NULL,              -- SHA-256, lowercase hex
    size_bytes    INTEGER NOT NULL,
    created_at    INTEGER NOT NULL,
    author_kind   TEXT,                       -- none when changed outside Mini-Me
    author_id     TEXT,
    reason        TEXT NOT NULL,              -- added | saved | replaced | changed_outside | restored
    restored_from INTEGER,                    -- the number restored, for `restored`
    name          TEXT,                       -- the user's name for it, if any
    deleted_at    INTEGER,                    -- set when its content was deleted
    UNIQUE (asset_id, number)
);

CREATE TABLE message_file_versions (
    message_id TEXT NOT NULL REFERENCES messages(id) ON DELETE CASCADE,
    version_id TEXT NOT NULL REFERENCES asset_versions(id) ON DELETE CASCADE,
    PRIMARY KEY (message_id, version_id)
);

ALTER TABLE assets ADD COLUMN checked_modified_at INTEGER;  -- the file time last hashed
ALTER TABLE assets ADD COLUMN versions_asked_at INTEGER;    -- the count when "Keep all" was picked
```

**A new module, `src-tauri/src/projects/versions.rs`,** holds the store and the history, since
`assets.rs` is already long. Its steps:

- `Hash`: a type that only holds 64 lowercase hex characters, so a hash can never name a path
  outside `assets/.versions/`. Every store path still goes through `ProjectPaths::resolve`.
- `keep(content)`: hash the content while copying it to `assets/.versions/<hash>.tmp`, then
  rename it to `<hash>`; skipped when `<hash>` exists.
- `record(asset, hash, author, reason)`: add the next-numbered row, unless the hash equals the
  latest version's.
- `check(asset)`: for a visible Asset whose file's size or modified time differs from what was
  last hashed, hash the file; when the hash differs from the latest version's, `keep` and
  `record` it as `changed_outside`. An Asset with no versions gets its current content as its
  Original.
- `restore`, `open_copy`, `delete_version`, `delete_older`.

**Where versions are recorded:**

| Path | Today | With this change |
|---|---|---|
| `copy_in`, `store` (import, paste, Mini-Me save, new document, Duplicate) | writes a new file | records the Original |
| `refill` (Replace, PDF export again, a file for a missing Asset) | writes over the file | `check` first, so content changed outside is kept, then writes and records `replaced` or `saved` |
| `relink` | points the Asset at another file | records the picked file's content |
| `file_entries` (Files lists) | `keep_size` | `check` |
| `requests::read_asset` at offset 0, `code::read_inputs` | `keep_size` / nothing | `check`, then note the version for the reply |
| opening or revealing a file from the app | nothing | `check` |
| `delete` | removes the file | also removes its versions |

**Order of a write-over**, so no content is lost if it fails midway: make sure the current
content is in the store (`check`), store the new content (`keep`), write it over the file,
record the version.

**Deleting stored content:** a file in `assets/.versions/` is removed only when no row without
`deleted_at` still names its hash, in any Asset.

**Commands for the UI** (Tauri commands, not protocol events): `asset_versions`,
`open_asset_version`, `restore_asset_version`, `delete_asset_version`,
`delete_older_asset_versions`, `keep_asset_versions`, `name_asset_version`, and the limit in the existing settings
commands. `FileEntry` gains the version count and whether the limit question is due.

## How it looks

**Files.** A file with more than one version carries a small outline badge after its name with
its current version's number, as Box and Autodesk Docs do. Clicking the badge opens the file's
Versions sheet; hovering says "4 versions". A file with only its Original has no badge. The "…"
menu gains Versions for every file.

```
 Name                                Added by   Used in        Added    Size
 field-trial.csv  [V4]               You        Yield review   Dec 2    2.1 MB   …
 trial_cleaned.csv                   Curator    Yield review   Dec 9    1.8 MB   …
                                                                    ┌───────────────┐
                                                                    │ Open          │
                                                                    │ Show in folder│
                                                                    │ Duplicate     │
                                                                    │ Versions      │
                                                                    │ Rename        │
                                                                    │ Delete        │
                                                                    └───────────────┘
```

**The Versions sheet** follows Figma's history panel. A tool sheet beside Files, with the shared
sheet header. Rows are `ListRow`s, newest first. A Mini-Me's version leads with its avatar in
its colours, the user's with their initials, and a change made outside Mini-Me with a plain file
icon, since colour belongs to Mini-Mes.

A version the user named shows the name as its title, with its number in the line below. Runs
of unnamed automatic versions fold into one line that opens on a click, so the named versions,
the Original and the current one are what the list shows first.

```
┌──────────────────────────────────────────────────┐
│ field-trial.csv                                ✕ │
│ 8 versions (14 MB)                               │
│                                                  │
│ (PP)  Version 8 (Current)                        │
│       Restored from Version 2      Today 10:42   │
│ ──────────────────────────────────────────────── │
│ [ ]   3 versions                             ⌄   │
│       Changed outside Mini-Me      Dec 10        │
│ ──────────────────────────────────────────────── │
│ (🥔)  After cleaning                         …   │
│       Version 4, replaced by Curator   Dec 9     │
│ ──────────────────────────────────────────────── │
│ (PP)  Version 3                              …   │
│       Replaced by You              Dec 5         │
│ ──────────────────────────────────────────────── │
│ (PP)  Version 2                              …   │
│       Replaced by You              Dec 3         │
│ ──────────────────────────────────────────────── │
│ (PP)  Field raw                              …   │
│       Original, added by You       Dec 2         │
└──────────────────────────────────────────────────┘
```

A version's "…" menu holds Open, Restore, Name and Delete. Name asks for the name in the menu,
as Rename does for a file; an empty name removes it. The current version's menu holds only Name.
The Original has no Delete. A deleted version stays in the list, muted, as "Version 3 (Deleted)"
with no menu.

**From an open document.** A document is the one kind of file edited inside Mini-Me, so its
header gains Versions among its actions, opening the same sheet beside the document.

**Restore** asks in a popover under the "…" button, as every confirmation does:

```
┌──────────────────────────────────────────────────┐
│ Restore Version 2?                               │
│ Every message that uses field-trial.csv shows    │
│ this content. Today's content stays as Version 4.│
│                                 Cancel  [Restore]│
└──────────────────────────────────────────────────┘
```

**The limit.** A file that has reached the limit shows the question at the top of its Versions
sheet, as a neutral card. In Files, the line under the title says how many files wait for an
answer and opens the first one.

```
 Files
 50 files (7.4 MB)      2 files have reached 15 versions   Review

┌──────────────────────────────────────────────────┐
│ field-trial.csv                                ✕ │
│ 15 versions (31 MB)                              │
│ ┌──────────────────────────────────────────────┐ │
│ │ This file has 15 versions                    │ │
│ │ Deleting older versions keeps the Original   │ │
│ │ and the latest 3.                            │ │
│ │               Keep all  [Delete older versions]│
│ └──────────────────────────────────────────────┘ │
│ (PP)  Version 15 (Current)                       │
│ ...                                              │
```

**Replace.** The existing question gains one sentence:

```
 field-trial.csv already exists
 Replacing it updates every message that uses it. Its current content stays as an earlier
 version.
                                              Cancel   Keep both   [Replace]
```

**A reply that read an earlier version.** The file's chip on the reply, and the source of a
table or chart made from it, gains "(Earlier version)", the same way a deleted file shows
"(Missing)". Clicking it opens the file's Versions sheet with that version marked.

```
 [ field-trial.csv (Earlier version) ]
```

**Delete.** The confirmation under the "…" button gains a red line, in `--destructive`, when
the file has more than one version. DESIGN.md uses that colour for errors and destructive
actions only; this is a new use of it, a warning inside a confirmation.

```
┌──────────────────────────────────────────────────┐
│ Delete field-trial.csv? It is removed from the   │
│ Project's folder. This can't be undone.          │
│ All 4 versions will be deleted too.        (red) │
│                                   Keep   Delete  │
└──────────────────────────────────────────────────┘
```

**Settings → General → Files.**

```
 Files
 Versions before Mini-Me asks                                  [ 15 ]
 Mini-Me asks before deleting older versions. The Original is always kept.
```

## Open questions

Each was settled only as a recommendation while drafting. The specs and tasks are written to
the recommendation and change if the answer does.

1. **The hash function.**
   - SHA-256 with the `sha2` crate (recommended): `Cargo.lock` already has it, so nothing is
     added to the app; works on Windows, macOS and Linux with no system library.
   - BLAKE3: faster on large files, but a new crate.

2. **Whether the store holds a copy of a file's current content.**
   - Yes (recommended): it is the only way a file edited in Excel keeps its earlier content,
     since Mini-Me learns of the edit after it happened. A Project's files take about twice the
     space.
   - No, store content only when the app itself writes over it: half the space, but an edit made
     outside Mini-Me destroys the earlier content.

3. **When changes made outside Mini-Me are looked for.**
   - When Files lists, when a file is opened from the app and when a reply reads it
     (recommended): the places that compare sizes today; the file is hashed only when its size
     or modified time changed. Two outside edits between checks give one version.
   - A file watcher on `assets/`: a version per save, but a new dependency and a background
     task per open Project.

4. **When a document edited in Mini-Me takes a version.** It is saved on every pause in typing.
   - When the document is closed, before a Mini-Me writes into it, and when it is exported
     (recommended): one version per sitting.
   - On every save: fills the history within minutes.
   - At most one every ten minutes while typing.

5. **What "Delete older versions" keeps.**
   - The Original and the latest 3 (recommended, the habit described: the raw file and the last
     three).
   - The Original and a number the user types in the question.

6. **After "Keep all", when to ask again.**
   - When the file has grown by the limit again: at 30, 45, … (recommended).
   - Never for that file.

7. **Where the limit is set.**
   - In Settings → General, for every Project (recommended): Projects have no settings today.
   - Per Project.

8. **How the user learns a file reached the limit.**
   - In Files and in the file's Versions sheet, as drawn above (recommended): the app has no
     toast, and DESIGN.md has questions asked where they arise.
   - A toast when it happens, wherever the user is: needs a new component and a DESIGN.md
     section.

9. **What remains of a deleted version.**
   - Its line in the history, marked "(Deleted)", without content (recommended): numbers stay
     stable and a reply that read it can still say so.
   - Nothing.

10. **How the UI learns which version a reply read.**
    - A command the UI calls when it opens a Conversation, returning the reads whose version is
      no longer current (recommended): no protocol change.
    - A new protocol event when a reply reads a file: travels with the event log, which future
      collaboration would need, but adds an event type and its fixtures now.

11. **Opening an earlier version.**
    - Copy it to `assets/.versions/open/<stem> (Version n).<ext>`, read-only, and open that with
      the system's application; the folder is emptied when the Project opens (recommended).
    - No Open; only Restore, and "Save as a new file", which adds the version as its own Asset.

12. **What an unnamed version is called.** "Original", then "Version 2", "Version 3", …
    (recommended), or dates only.

13. **How long a version's name may be.** 60 characters (recommended), or no limit.

## Risks / Trade-offs

- [A Project's files take about twice the space, more with many versions of large files] → the
  limit question; identical content is stored once; the Versions sheet shows the total.
- [Hashing a very large file when Files lists] → hashed only when its size or modified time
  changed, and the result is remembered.
- [Two outside edits between checks give one version] → accepted; the content before the first
  edit is still kept.
- [A Project made before this change] → each file's content at its first check becomes its
  Original; earlier content was never kept and cannot be recovered.
- [Someone deletes `assets/.versions/` in the file manager] → versions whose content is gone
  show as "(Deleted)"; the files themselves are untouched.
- [The app stops between storing content and recording the version] → an unused file is left in
  the store; it is harmless and is used again if the same content comes back.
- [A file opened from a version is edited by mistake] → the copy is read-only and its name says
  which version it is.
