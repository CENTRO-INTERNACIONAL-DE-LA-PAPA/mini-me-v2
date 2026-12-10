## MODIFIED Requirements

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
with `#`. The Files screen SHALL filter Assets by name and by kind (data, documents, images, or files a
Mini-Me saved), import files with Upload, and open an Asset when its row is clicked.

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
