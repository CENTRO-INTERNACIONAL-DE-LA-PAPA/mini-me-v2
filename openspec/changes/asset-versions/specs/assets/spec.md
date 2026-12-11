# Spec Delta

## MODIFIED Requirements

### Requirement: File actions
Each file row in Files, and wherever a file row appears such as the Overview's outputs, SHALL have a
"…" menu with Rename, Delete, Open, Show in folder, Duplicate and Versions. Rename SHALL keep the
extension and change only the name stored for the file's ID, and SHALL refuse a name another file of
the Project has, compared ignoring case. Duplicate SHALL add a copy named with the suffix for a taken
name. Versions SHALL open the file's versions as the `asset-versions` capability describes.

#### Scenario: Rename
- **WHEN** the user renames `field-trial.csv` to `trial-2025`
- **THEN** the file is `trial-2025.csv`, and messages that referenced it still refer to it

#### Scenario: Rename to a taken name
- **WHEN** the Project holds `trial-2025.csv` and the user renames `field-trial.csv` to
  `Trial-2025`
- **THEN** the rename is refused, saying another file has that name, and nothing changes

#### Scenario: Duplicate
- **WHEN** the user duplicates `field-trial.csv`
- **THEN** Files lists `field-trial-1.csv` as a new file

#### Scenario: Show in folder
- **WHEN** the user picks Show in folder
- **THEN** the system's file manager opens at the file

#### Scenario: Versions
- **WHEN** the user picks Versions on `field-trial.csv`
- **THEN** the sheet listing its versions opens

### Requirement: Deleting a file
Delete SHALL ask first. When the file has more than one version, the question SHALL say, in a
line in the destructive colour, how many versions will be deleted with it. After confirmation
Delete SHALL remove the file from the Project's folder and delete the content of every one
of its versions, keeping its record, so the file is missing as "Missing files" describes. Stored
content another Asset's version still has SHALL stay.

#### Scenario: Delete
- **WHEN** the user confirms deleting `field-trial.csv`
- **THEN** it is gone from Files and from the Project's folder, and its versions' content is
  gone from `assets/.versions/`

#### Scenario: The warning
- **WHEN** the user picks Delete on `field-trial.csv`, which has four versions
- **THEN** the question shows "All 4 versions will be deleted too." in red before the user
  confirms

#### Scenario: A file with one version
- **WHEN** the user picks Delete on a file that has only its Original
- **THEN** the question shows no line about versions

#### Scenario: A reference to a deleted file
- **WHEN** a message references a file that was deleted
- **THEN** the reference shows as a chip with "(Missing)" after its name and opens nothing

### Requirement: Stored size follows the file
Whenever the core lists or reads an Asset, it SHALL compare the Asset's file with the
registry and, when the file's size differs, store the new size, so a file edited in another
application shows its current size. For a visible Asset it SHALL also record a version when the
content changed, as the `asset-versions` capability describes. A missing file SHALL leave the
registry unchanged.

#### Scenario: Edited in Excel
- **WHEN** the user opens `field-trial-cleaned.csv`, adds rows in Excel and saves, then opens
  the Files screen
- **THEN** the file's row shows its new size and one more version

### Requirement: Replace keeps the file
Replace SHALL put the new content in the existing file, keeping its ID, name and author, so every
message that attaches or references the file shows the new content. The content it had SHALL stay
as an earlier version. The question SHALL say both before the user picks Replace.

#### Scenario: Replace
- **WHEN** the Project holds `field-trial.csv`, attached to an earlier message, and the user
  uploads another `field-trial.csv` in Files and picks Replace
- **THEN** the Project holds one `field-trial.csv`, with the new content, the earlier
  message's attachment opens the new content, and the earlier content is the file's Original
