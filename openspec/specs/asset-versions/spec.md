# asset-versions Specification

## Purpose

Defines per-Project version history for Assets: how version content is stored by SHA-256 hash in
`assets/.versions/`, when versions are recorded (creation, overwrite, outside edits, documents,
restore), how the user inspects, names, folds, opens, restores and deletes versions, the
configurable version limit, and how replies mark reads of earlier file versions.

## Requirements

### Requirement: Version history of an Asset
Each Asset SHALL have a history of versions kept in `project.sqlite`. Each version SHALL have a
number counted from 1 within its Asset, the SHA-256 hash of its content, its size, the time it
was recorded, who made it (the user, a Mini-Me, or nobody when the file was changed outside
Mini-Me) and why (`added`, `saved`, `replaced`, `changed_outside` or `restored`). Version 1 SHALL
be the Original. The version with the highest number SHALL be the current one, and its content
SHALL be the content of the Asset's file. The history SHALL belong to the Asset's ID, so it
follows the file through Rename and Replace. A recorded version SHALL never be changed or
renumbered.

#### Scenario: A new file
- **WHEN** the user uploads `field-trial.csv`
- **THEN** the file has one version, the Original, made by the user with the reason `added`

#### Scenario: Rename
- **WHEN** `field-trial.csv` has 3 versions and the user renames it to `trial-2025`
- **THEN** `trial-2025.csv` has the same 3 versions

#### Scenario: Duplicate
- **WHEN** the user duplicates `field-trial.csv`, which has 3 versions
- **THEN** `field-trial-1.csv` has one version, its Original, with the current content of
  `field-trial.csv`

### Requirement: Where version content is kept
The content of each version SHALL be stored inside the Project folder as
`assets/.versions/<hash>`, where `<hash>` is its SHA-256 in lowercase hexadecimal. Identical
content SHALL be stored once, whichever Assets and versions have it. The content of an Asset's
current version SHALL be stored there as well as in the Asset's file. Every path in
`assets/.versions/` SHALL be resolved under the Project-folder confinement rule, and a hash that
is not 64 lowercase hexadecimal characters SHALL be refused. Files in `assets/.versions/` SHALL
NOT be Assets: they SHALL NOT be listed in Files, offered as references or listed to a model.

#### Scenario: Stored location
- **WHEN** `field-trial.csv` is uploaded and its content hashes to `9f2c…e1`
- **THEN** `<Project folder>/assets/.versions/9f2c…e1` holds that content, and
  `<Project folder>/assets/field-trial.csv` is unchanged

#### Scenario: The same content twice
- **WHEN** a file is restored to the content of its Original
- **THEN** no new file is written to `assets/.versions/`

### Requirement: When a version is recorded
A version SHALL be recorded when an Asset is created (imported, pasted, dropped, uploaded,
downloaded from Dataverse, duplicated, started as a document, or saved by a Mini-Me), when its
file is written over (Replace, exporting a PDF whose name exists, adding a file under a missing
Asset's name, choosing a new file for a missing Asset), when it is restored, and when its content
is found changed outside Mini-Me. No version SHALL be recorded when the content's hash equals the
current version's. Before the app writes over a file, it SHALL make sure the file's present
content is recorded, so that content changed outside Mini-Me is never lost to a write.

#### Scenario: Replace
- **WHEN** `field-trial.csv` has one version and the user uploads another `field-trial.csv` and
  picks Replace
- **THEN** the file has two versions: the Original with the first content, and Version 2 with
  the new content and the reason `replaced`

#### Scenario: Exporting a PDF again
- **WHEN** the user exports `report.qmd` to PDF twice, changing the document in between
- **THEN** `report.pdf` has two versions

#### Scenario: Replace with the same content
- **WHEN** the user replaces `field-trial.csv` with a file of identical content
- **THEN** no version is recorded

#### Scenario: Edited outside, then replaced
- **WHEN** the user edits `field-trial.csv` in Excel and then replaces it in Mini-Me before
  opening Files
- **THEN** the history holds the Original, the content edited in Excel and the replacement

### Requirement: Changes made outside Mini-Me
For each visible Asset, the core SHALL compare the file with its current version whenever Files
lists the Project's files, whenever the file is opened or shown in its folder from the app, and
whenever a reply reads it. The file SHALL be hashed only when its size or modified time differs
from when it was last hashed. When the hash differs from the current version's, the core SHALL
record a version with the reason `changed_outside` and no author. A missing file SHALL record
nothing.

#### Scenario: Edited in Excel
- **WHEN** the user opens `field-trial.csv` from Files, changes cells in Excel, saves, and
  returns to Files
- **THEN** the file has a new version, "Changed outside Mini-Me", and the earlier content is
  still available as the version before it

#### Scenario: Opened and saved unchanged
- **WHEN** the user opens `field-trial.csv` in another application and saves it without
  changing its content
- **THEN** no version is recorded

### Requirement: Versions of hidden Assets
A hidden Asset SHALL get a version each time the app saves it, as "When a version is recorded"
describes, and SHALL NOT be checked for changes made outside Mini-Me. Hidden Assets and their
versions SHALL NOT be shown to the user.

#### Scenario: A hidden file saved
- **WHEN** Find Papers saves a hidden `papers.json`
- **THEN** the hidden Asset has one version

### Requirement: Versions of documents
A document edited in Mini-Me SHALL take a version when it is closed, before a Mini-Me writes
into it, and when it is exported, when its content differs from its current version. Saving
while the user types SHALL NOT record a version.

#### Scenario: One sitting
- **WHEN** the user opens `report.qmd`, types for ten minutes and closes it
- **THEN** the document has one new version

#### Scenario: A Mini-Me drafts into a document
- **WHEN** the user has typed into `report.qmd` and a Mini-Me then writes a section into it
- **THEN** the history holds the user's text as one version and the Mini-Me's as the next

### Requirement: Assets from before versions
An Asset with no version, as in a Project made by an earlier version of Mini-Me, SHALL get its
present content as its Original the first time it is compared with its history.

#### Scenario: An older Project
- **WHEN** a Project made before versions existed is opened and Files is shown
- **THEN** every file listed has one version, the Original, with the content it has now

### Requirement: Seeing a file's versions
The "…" menu of a file SHALL have Versions, which opens a sheet listing the file's versions,
newest first. Each line SHALL show the version's title (the name the user gave it, otherwise
"Original" for version 1 and "Version n" for the others, with "(Current)" after the current
one), who made it and why in plain words ("Added by You", "Saved by Curator", "Replaced by You",
"Changed outside Mini-Me", "Restored from Version 2"), and when. A named version's line SHALL
also show its number, or "Original". The sheet SHALL show the number of versions and the space
their stored content takes.

#### Scenario: A file with four versions
- **WHEN** the user picks Versions on `field-trial.csv`, which has four versions
- **THEN** the sheet lists Version 4 (Current), Version 3, Version 2 and Original, each with who
  made it, why and when

### Requirement: The version badge in Files
In Files, a file with more than one version SHALL show a badge after its name with "V" and the
number of its current version. Clicking the badge SHALL open the file's Versions sheet and SHALL
NOT open the file. Its hint SHALL say how many versions the file has. A file with one version
SHALL show no badge.

#### Scenario: Badge
- **WHEN** `field-trial.csv` has four versions and `plots.csv` has one
- **THEN** Files shows "field-trial.csv" with the badge "V4", and "plots.csv" with no badge

#### Scenario: Clicking the badge
- **WHEN** the user clicks "V4" on `field-trial.csv`
- **THEN** the Versions sheet of `field-trial.csv` opens, and the file is not opened

### Requirement: Naming a version
The user SHALL be able to give any version that still has its content a name of up to 60
characters, to change it and to remove it. The name SHALL be shown as the version's title. A
name SHALL NOT change the version's number, content or place in the history. Two versions MAY
have the same name.

#### Scenario: Name the Original
- **WHEN** the user names the Original of `field-trial.csv` "Field raw"
- **THEN** its line reads "Field raw", with "Original, added by You" below

#### Scenario: Remove a name
- **WHEN** the user clears the name of Version 4
- **THEN** its line reads "Version 4" again

### Requirement: Folded versions
In the Versions sheet, a run of two or more neighbouring versions that have no name, the same
reason and the same author SHALL be shown as one line saying how many versions it holds, with
the reason and the time of the newest. Clicking the line SHALL show the versions in it, each
with its own actions. The Original, the current version and named versions SHALL never be
folded.

#### Scenario: A series of outside edits
- **WHEN** Versions 5, 6 and 7 of a file were each changed outside Mini-Me and have no name,
  and Version 8 is the current one
- **THEN** the sheet shows one line, "3 versions", "Changed outside Mini-Me", between Version 8
  and Version 4, and clicking it shows Versions 7, 6 and 5

#### Scenario: A named version inside a run
- **WHEN** the user names Version 6 "Checked with Ana"
- **THEN** Version 6 has its own line, and Versions 5 and 7 are no longer folded

### Requirement: Versions from an open document
The header of a document open in Mini-Me SHALL have Versions among its actions, opening the
document's Versions sheet beside it.

#### Scenario: From a document
- **WHEN** the user picks Versions in the header of `report.qmd`
- **THEN** the Versions sheet of `report.qmd` opens beside the document

### Requirement: Opening an earlier version
The user SHALL be able to open any version that still has its content. The core SHALL copy it,
read-only, to `assets/.versions/open/<stem> (Version n).<extension>` inside the Project folder,
resolved under the Project-folder confinement rule, and open that copy with the system's
application. Opening a version SHALL NOT change the Asset or its history. The copies SHALL be
removed when the Project is opened.

#### Scenario: Open the Original
- **WHEN** the user picks Open on the Original of `field-trial.csv`
- **THEN** `field-trial (Version 1).csv` opens in the system's application, and
  `field-trial.csv` is unchanged

### Requirement: Restoring a version
The user SHALL be able to restore any version other than the current one that still has its
content. Restore SHALL ask first, saying that every message that uses the file will show the
restored content and that the present content stays as a version. After confirmation the core
SHALL write the version's content to the Asset's file, keeping the Asset's ID and name, and
record a new version with the reason `restored` and the number it was restored from.

#### Scenario: Restore the Original
- **WHEN** `field-trial.csv` has three versions and the user restores the Original
- **THEN** the file has the Original's content, and the history has four versions, the fourth
  reading "Restored from Version 1"

### Requirement: The version limit
The app SHALL have a setting, "Versions before Mini-Me asks", in Settings → General, a whole
number of at least 5, 15 unless the user changes it, applying to every Project. The app SHALL
NOT delete any version on its own, whatever the number of versions.

#### Scenario: Default
- **WHEN** the user has never changed the setting
- **THEN** the limit is 15

### Requirement: Reaching the limit
When a visible Asset's versions that still have content reach the limit, the app SHALL ask what
to do: Files SHALL say how many files wait for an answer, with a way to open the first, and the
file's Versions sheet SHALL show the question above the list, with the answers Delete older
versions and Keep all. Delete older versions SHALL delete the content of every version except
the Original, the latest 3 and the versions the user named. Keep all SHALL delete nothing and SHALL ask again only when the
file has as many more versions as the limit.

#### Scenario: Delete older versions
- **WHEN** `field-trial.csv` has 15 versions and the user picks Delete older versions
- **THEN** the Original and Versions 13, 14 and 15 keep their content, and Versions 2 to 12 are
  shown as deleted

#### Scenario: A named version
- **WHEN** `field-trial.csv` has 15 versions, Version 5 is named "After cleaning", and the user
  picks Delete older versions
- **THEN** Version 5 keeps its content with the Original and Versions 13, 14 and 15

#### Scenario: Keep all
- **WHEN** `field-trial.csv` has 15 versions, the limit is 15 and the user picks Keep all
- **THEN** nothing is deleted, and the question returns when the file has 30 versions

#### Scenario: No answer
- **WHEN** a file has reached the limit and the user has not answered
- **THEN** new versions are still recorded and nothing is deleted

### Requirement: Deleting a version
The user SHALL be able to delete a single version, after a confirmation. The Original and the
current version SHALL NOT be deletable. A deleted version SHALL keep its line in the history,
shown as "(Deleted)" without Open or Restore, and SHALL keep its number. Stored content SHALL be
removed from `assets/.versions/` only when no undeleted version of any Asset in the Project has
that hash. A version whose stored content is not found SHALL be shown as deleted.

#### Scenario: Delete one version
- **WHEN** the user deletes Version 2 of a file with four versions
- **THEN** the list shows Version 4 (Current), Version 3, Version 2 (Deleted) and Original

#### Scenario: Content shared with another version
- **WHEN** Version 2 and Version 4 of a file have the same content and the user deletes
  Version 2
- **THEN** the stored content stays, and Version 4 can still be opened

#### Scenario: The Original
- **WHEN** the user opens the "…" menu of the Original
- **THEN** it has Open and Restore and no Delete

### Requirement: Replies record the versions they read
When a Trait running for a reply reads an Asset, through `asset.read` or as an input of a code
run, the core SHALL first compare the file with its history as "Changes made outside Mini-Me"
describes, and SHALL record the Asset's current version against that reply. Where the reply or
one of its Interactive Components shows that file, the chip SHALL show "(Earlier version)" after
the name while the content read differs from the file's current content, compared by hash, and
clicking it SHALL open the file's Versions sheet with that version marked. No protocol event is added: the UI asks the core
for a Conversation's reads when it opens the Conversation and after a file changes.

#### Scenario: The file changed after the reply
- **WHEN** Curator's reply read `field-trial.csv` at Version 2 and the user later replaces the
  file
- **THEN** the reply's chip reads "field-trial.csv (Earlier version)" and opens Versions with
  Version 2 marked

#### Scenario: The file has not changed
- **WHEN** a reply read `field-trial.csv` at its current version
- **THEN** the chip shows the name alone

#### Scenario: Restored to what the reply read
- **WHEN** a reply read Version 2, the file moved on to Version 3, and the user restores
  Version 2
- **THEN** the chip shows the name alone, since Version 4 has the content the reply read
