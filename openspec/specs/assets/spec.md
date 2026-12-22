# assets Specification

## Purpose

Defines the per-Project registry of files (Assets): how files enter a Project, how they are
identified and attached to messages, and how the user opens them.

## Requirements

### Requirement: Asset registry
Each Project SHALL keep a registry of its Assets in `project.sqlite`. Each Asset SHALL have an
`id` (UUIDv7), a `name` (original file name), a `media_type`, a `size_bytes`, a `source`
(`upload` or `generated`), a creation time and a `hidden` flag, `false` unless the Asset was
written as hidden. Assets SHALL be addressed by ID everywhere outside the registry.

#### Scenario: Registry entry after import
- **WHEN** a file is imported into a Project
- **THEN** the registry contains an entry with its ID, original name, media type, size,
  source `upload`, creation time and `hidden` `false`

#### Scenario: Registry from an older version
- **WHEN** a Project created by an earlier version of Mini-Me is opened
- **THEN** every Asset it already had is registered with `hidden` `false`

### Requirement: Import a file as an Asset
The user SHALL be able to attach files from their computer to a message: by picking them, by
pasting an image into the composer, or by dropping files on the open Conversation. The app
SHALL copy each file into the Project's `assets` folder and register it as an `upload` Asset.
The original file SHALL NOT be modified or moved. Picked and dropped files SHALL come only
from the operating system's file picker or drop, never from a path the UI names: the core
SHALL import a dropped file only when its path is one the operating system reported for the
latest drop on the window. A pasted image SHALL be stored from its bytes, named after its
file name when the clipboard gives one and otherwise `pasted_image` with the extension of its
media type. Folders SHALL NOT be imported. A file whose name is taken SHALL be handled as
"Adding a file whose name is taken" and "Taken names nobody is asked about" describe.

#### Scenario: Attach a file
- **WHEN** the user attaches `field-trial.csv` while writing a message
- **THEN** a copy is stored inside the Project's `assets` folder, an Asset is registered,
  and the file shows as an attachment in the composer
- **AND** the original `field-trial.csv` is unchanged

#### Scenario: Same file name twice
- **WHEN** the user imports a file named `data.csv` into a Project that holds `data.csv`
- **THEN** the app asks whether to Replace it or Keep both before anything is stored

#### Scenario: Pasting a screenshot
- **WHEN** the user copies a screenshot and pastes it into the composer
- **THEN** it is stored as `pasted_image.png` in the Project's `assets` folder and shows as
  an attachment in the composer

#### Scenario: Pasting text
- **WHEN** the user pastes text with no image on the clipboard
- **THEN** the text is inserted and nothing is attached

#### Scenario: Dropping files
- **WHEN** the user drops `plots.csv` and `field.jpg` on the open Conversation
- **THEN** both are imported and show as attachments in the composer

#### Scenario: A path that was not dropped
- **WHEN** the UI asks the core to import a path that was not part of the latest drop
- **THEN** the request is refused and nothing is imported

### Requirement: Asset files stay inside the Project
Asset files SHALL be stored only inside the Project's `assets` folder: a visible Asset as
`assets/<name>` and a hidden Asset as `assets/.hidden/<name>`. Resolving an Asset ID to a file
SHALL follow the Project-folder confinement rule.

#### Scenario: Stored location
- **WHEN** `field-trial.csv` is imported
- **THEN** its file is `<Project folder>/assets/field-trial.csv`

#### Scenario: Hidden file location
- **WHEN** Find Papers saves a hidden `papers.json`
- **THEN** its file is `<Project folder>/assets/.hidden/papers.json`

### Requirement: Attachments on messages
A message's attachments SHALL be Asset IDs from the same Project. `attachment.added` with
payload `{ message_id, asset: { id, name, media_type, size_bytes } }` SHALL add an Asset to an
existing message. A message referencing an Asset ID that does not exist in the Project SHALL
be rejected.

#### Scenario: Attachment shown on a sent message
- **WHEN** the user sends a message with an attached Asset
- **THEN** the message shows the attachment with its name and size

#### Scenario: Attachment added to an existing reply
- **WHEN** an `attachment.added` event arrives for a reply message
- **THEN** the attachment appears on that same message rather than in a new message

#### Scenario: Unknown Asset ID
- **WHEN** a message is sent with an attachment ID that is not in the Project's registry
- **THEN** the message is rejected and nothing is persisted

### Requirement: Open an Asset
The user SHALL be able to open an attached Asset with the operating system's default
application for its type. A document (a `.qmd` Asset) SHALL instead open in the document view,
from an attachment and from its row in Files.

#### Scenario: Open an attachment
- **WHEN** the user clicks an attachment on a message
- **THEN** the file stored in the Project opens in the system's default application

#### Scenario: Open a document from Files
- **WHEN** the user clicks "Huancayo 2025 report.qmd" in Files
- **THEN** it opens in the document view, not in another application

### Requirement: List Assets for references
The app SHALL provide the list of a Project's Assets that are not hidden, filtered by name, so
the user can pick one when typing `#` in the composer.

#### Scenario: Filter by name
- **WHEN** the user types `#trial` in the composer
- **THEN** the suggestions show the Project's Assets whose names contain "trial"

#### Scenario: Hidden file
- **WHEN** Profiler's reply saved the hidden file of its column table and the user types `#`
- **THEN** that hidden file is not among the suggestions

### Requirement: The Files screen lists a Project's Assets
The app SHALL show every Asset of the open Project that is not hidden on its Files screen,
newest first, with
its name, who added it, the Conversations that use it, when it was added and its size. "Who
added it" SHALL be the author recorded with the Asset when it is created: the user for a file
they upload, paste, drop or start, the Mini-Me whose reply saves a file, Scribe for a document
it drafted, and for a PDF exported from a document, whoever added that document. A file
downloaded from CIP Dataverse SHALL show "From Dataverse" in place of who added it, which
opens its dataset. An Asset
SHALL count as used in a Conversation when one of its messages attaches it or references it
with `#`. The Files screen SHALL filter Assets by name and by kind (data, documents, images,
scripts, or files a Mini-Me saved), import files with Upload, and open an Asset when its row is
clicked.

#### Scenario: A file used in two Conversations
- **WHEN** the user attaches `field-trial.csv` to a message in one Conversation and
  references it with `#field-trial.csv` in another
- **THEN** the Files screen shows `field-trial.csv` as added by You and used in 2 conversations

#### Scenario: A file a Mini-Me saved
- **WHEN** Curator saves `trial_cleaned.csv` and attaches it to its reply
- **THEN** the Files screen shows `trial_cleaned.csv` under Mini-Me outputs, added by Curator

#### Scenario: A drafted report and its PDF
- **WHEN** Scribe drafts `trial_design.qmd` from a Conversation and the user exports it
- **THEN** the Files screen shows both `trial_design.qmd` and `trial_design.pdf` as added by
  Scribe

#### Scenario: A file from Dataverse
- **WHEN** the user downloads `late-blight-2021.csv` from a dataset in a results card
- **THEN** the Files screen shows it as "From Dataverse", which opens the dataset's DOI

#### Scenario: Hidden results of Researcher
- **WHEN** Researcher's reply saved its papers as a hidden JSON file
- **THEN** the Files screen does not list that file

#### Scenario: Images
- **WHEN** the Project holds `field-trial.csv`, an uploaded `field.jpg` and `yield_by_site.png`
  saved by a code run, and the user chooses the Images tab
- **THEN** the Files screen lists `field.jpg` and `yield_by_site.png` only

#### Scenario: Scripts
- **WHEN** the Project holds `field-trial.csv`, an uploaded `clean_trial.R` and
  `train_model.py` saved by Model, and the user chooses the Scripts tab
- **THEN** the Files screen lists `clean_trial.R` and `train_model.py` only

#### Scenario: A script a Mini-Me saved
- **WHEN** Predict saves `predict.py` and the user chooses the Mini-Me outputs tab
- **THEN** the Files screen lists `predict.py` there too

### Requirement: Attachments in the composer
Files attached to a message being written SHALL show in a row at the top of the composer,
above the text, each with a button that removes it from the message. An image the webviews
can draw on every platform (PNG, JPEG, GIF or WebP) SHALL show as a small thumbnail with its
name; any other file SHALL show its name and size. While files are dragged over the open
Conversation, it SHALL show that dropping them attaches them.

#### Scenario: Image attachment
- **WHEN** the user attaches `field.jpg`
- **THEN** the composer shows a thumbnail of the photo with the name `field.jpg` above the
  text

#### Scenario: Other attachment
- **WHEN** the user attaches `field-trial.csv`
- **THEN** the composer shows `field-trial.csv` and its size above the text

#### Scenario: Removing an attachment
- **WHEN** the user removes `field.jpg` from the row
- **THEN** it is no longer attached, and the message is sent without it

### Requirement: Reading an image Asset for its thumbnail
The UI SHALL be able to read the bytes of a PNG, JPEG, GIF, WebP or SVG Asset of the open Project
from the Rust core, to draw its thumbnail or an `image` component. The core SHALL resolve the Asset ID to its file
through the Project-folder confinement rule and refuse any other media type.

#### Scenario: Reading an image
- **WHEN** the UI asks for the bytes of the Asset `field.jpg`
- **THEN** it gets the file's bytes with media type `image/jpeg`

#### Scenario: Not an image
- **WHEN** the UI asks for the bytes of the Asset `field-trial.csv`
- **THEN** the request is refused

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

### Requirement: Hidden files are hidden from the user only
A hidden Asset SHALL be stored and confined to its Project like any other Asset. The UI SHALL
NOT show it: not on the Files screen, in the `#` list, in the Outline, among the Overview's
latest outputs or as an attachment of a message. Traits and Jev SHALL see it like any other
file of the Conversation. It SHALL be deleted with its Project.

#### Scenario: Reading a hidden file
- **WHEN** a Trait reads, by its ID, the hidden JSON file of an earlier `paper-sources`
  component of its Conversation
- **THEN** it gets the file's content

#### Scenario: Listed to a model
- **WHEN** Researcher's reply saved its papers as a hidden `papers.json` and the user asks
  Assistant "which paper is the most recent?"
- **THEN** the model's list of the Conversation's files includes `papers.json`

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

### Requirement: File names are unique in a Project
No two visible Assets of a Project SHALL share a name, and no two hidden Assets SHALL share a
name, compared ignoring case; a visible and a hidden Asset MAY share one. A missing Asset's name
SHALL count as taken. Every way an Asset is created or renamed SHALL keep this true: importing,
pasting, dropping, Upload in Files, Rename, Duplicate, starting or exporting a document,
downloading from Dataverse and files saved by Mini-Mes.

#### Scenario: Names that differ only in case
- **WHEN** the Project holds `Data.csv` and a file named `data.csv` is added
- **THEN** `data.csv` counts as a taken name

#### Scenario: Hidden files
- **WHEN** two replies of Find Papers each save a hidden `papers.json`
- **THEN** the second is stored as `papers-1.json`

### Requirement: A suffix for a taken name
When a file is kept beside another of the same name, it SHALL be named `<stem>-<n>` followed by
the extension, with `n` the smallest number from 1 whose name is not taken. A file without an
extension SHALL be named `<name>-<n>`.

#### Scenario: First suffix
- **WHEN** the Project holds `data.csv` and a second `data.csv` is kept beside it
- **THEN** the new file is named `data-1.csv`

#### Scenario: Next free number
- **WHEN** the Project holds `data.csv` and `data-1.csv` and another `data.csv` is kept
- **THEN** the new file is named `data-2.csv`

### Requirement: Generated file names
A name the app or a Mini-Me gives a file SHALL be lowercase ASCII: accented letters SHALL become
their plain letter, every run of characters that are not a letter or digit SHALL become one `_`,
with no `_` at the start or end, the extension SHALL be kept in lowercase, and a name left empty
SHALL be `file`.

#### Scenario: A Mini-Me's file name
- **WHEN** a model saves a file named `Año Café (final).CSV`
- **THEN** it is stored as `ano_cafe_final.csv`

### Requirement: Which names are generated
The generated file name format SHALL apply to files Mini-Mes save, hidden files, pasted images
without a clipboard name, new documents, references files, exported PDFs, and tables, charts and
code saved to Files. Files the user brings, pasted images with a clipboard name and Dataverse
downloads SHALL keep their names.

#### Scenario: An uploaded file
- **WHEN** the user uploads `Field Trial 2025.xlsx`
- **THEN** it is stored as `Field Trial 2025.xlsx`

### Requirement: Adding a file whose name is taken
When the user picks, drops or uploads a file, or downloads one from Dataverse, whose name is
taken, the app SHALL ask, naming the file, whether to Replace the existing file or Keep both, and
SHALL offer Cancel. Keep both SHALL import the new file under the suffix name. Cancel SHALL import
nothing for that file. Files whose names are free SHALL be imported without asking.

#### Scenario: Keep both
- **WHEN** the Project holds `field-trial.csv`, the user attaches another `field-trial.csv` and
  picks Keep both
- **THEN** the Project holds `field-trial.csv` and `field-trial-1.csv`, and the new one is
  attached

#### Scenario: Cancel
- **WHEN** the user drops `plots.csv` and `field.jpg`, `plots.csv` is taken, and the user picks
  Cancel
- **THEN** only `field.jpg` is imported

### Requirement: Replace keeps the file
Replace SHALL put the new content in the existing file, keeping its ID, name and author, so every
message that attaches or references the file shows the new content. The content it had SHALL stay
as an earlier version. The question SHALL say both before the user picks Replace.

#### Scenario: Replace
- **WHEN** the Project holds `field-trial.csv`, attached to an earlier message, and the user
  uploads another `field-trial.csv` in Files and picks Replace
- **THEN** the Project holds one `field-trial.csv`, with the new content, the earlier
  message's attachment opens the new content, and the earlier content is the file's Original

### Requirement: Taken names nobody is asked about
A file a Mini-Me saves, visible or hidden, a pasted image and a new document whose name is taken
SHALL be stored under the suffix name without asking.

#### Scenario: A Mini-Me saves again
- **WHEN** the Project holds `trial_cleaned.csv` and Curator saves `trial_cleaned.csv` again
- **THEN** the new file is `trial_cleaned-1.csv`, and the earlier file is unchanged

#### Scenario: A second screenshot
- **WHEN** the Project holds `pasted_image.png` and the user pastes another screenshot
- **THEN** it is stored as `pasted_image-1.png`

### Requirement: Missing files
An Asset SHALL be missing whenever no file exists under its name in its folder, however the file
went. A missing Asset SHALL NOT be listed in Files, and every reference to it (attachments, `#`
references, component sources) SHALL show "(Missing)" after its name and open nothing. Adding a
file under a missing Asset's name SHALL store it as that Asset, keeping its ID, without asking.

#### Scenario: Deleted outside Mini-Me
- **WHEN** the user deletes `test_file.csv` from the Project's folder in the system's file
  manager
- **THEN** Files no longer lists it, and a chart made from it shows `test_file.csv (Missing)`

#### Scenario: Back under its name
- **WHEN** `test_file.csv` is missing and the user uploads a file named `test_file.csv`
- **THEN** it is stored as the missing Asset, and the chart's source opens the new file

#### Scenario: Renaming to a missing file's name
- **WHEN** `test_file.csv` is missing and the user renames `trial.csv` to `test_file`
- **THEN** the rename is refused, saying another file has that name

### Requirement: Choosing a new file for a missing one
Clicking a "(Missing)" reference SHALL open the system's file picker and give the missing Asset the
picked file, keeping its ID: a file in the Project's `assets` folder that no other Asset uses SHALL
become the Asset's file by taking its name; any other file SHALL be copied into `assets` under its
name, or its suffix name when taken, which the Asset takes. A file another Asset uses SHALL be
refused, and nothing SHALL change.

#### Scenario: Renamed outside Mini-Me
- **WHEN** the user renamed `test_file.csv` to `test_v2.csv` in the system's file manager, clicks
  `test_file.csv (Missing)` and picks `test_v2.csv` in the Project's `assets` folder
- **THEN** the reference shows `test_v2.csv` and opens it, and nothing is copied

#### Scenario: A file from the computer
- **WHEN** the user clicks `test_file.csv (Missing)` and picks `trial-2026.csv` from their Desktop
- **THEN** `trial-2026.csv` is copied into `assets`, and every reference to the missing file shows
  and opens `trial-2026.csv`

#### Scenario: A file another Asset uses
- **WHEN** the user clicks `test_file.csv (Missing)` and picks `field-trial.csv`, which Files lists
- **THEN** the choice is refused, saying the file is already in the Project as another file

### Requirement: Which files are scripts
An Asset SHALL count as a script when its name ends in `.py`, `.r`, `.sh`, `.js`, `.ts`, `.sql`,
`.jl` or `.m`, compared without regard to case, whatever its media type, and whether the user
added it or a Mini-Me saved it. A script SHALL be no other kind of file on the Files screen, and
SHALL show a script icon wherever a file's kind sets its icon.

#### Scenario: An uploaded R script
- **WHEN** the user uploads `Clean Trial.R`
- **THEN** it counts as a script and shows the script icon

#### Scenario: A TypeScript file
- **WHEN** the Project holds `chart.ts`, which the system takes for a video
- **THEN** it counts as a script, not as any other kind

#### Scenario: Not a script
- **WHEN** the Project holds `notes.txt` and `trial.ipynb`
- **THEN** neither counts as a script
