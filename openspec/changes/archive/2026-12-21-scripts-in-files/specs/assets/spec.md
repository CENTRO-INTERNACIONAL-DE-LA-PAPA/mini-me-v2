## ADDED Requirements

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

### Requirement: Which names are generated
The generated file name format SHALL apply to files Mini-Mes save, hidden files, pasted images
without a clipboard name, new documents, references files, exported PDFs, and tables, charts and
code saved to Files. Files the user brings, pasted images with a clipboard name and Dataverse
downloads SHALL keep their names.

#### Scenario: An uploaded file
- **WHEN** the user uploads `Field Trial 2025.xlsx`
- **THEN** it is stored as `Field Trial 2025.xlsx`
