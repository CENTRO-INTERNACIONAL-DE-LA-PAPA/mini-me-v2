## Purpose

Defines how Mini-Me runs Python code that an AI model wrote: one contract owned by the Rust core,
the isolation that keeps the code away from the network and from files it was not given, the
files going in and out, the limits, and how a run fails.

## ADDED Requirements

### Requirement: One contract for a code run
The Rust core SHALL run code through one contract: a job holds Python code, input files (each a
name and its bytes) and limits; its result holds the text the code printed, its error if it
failed, and the files it saved. Callers SHALL depend only on this contract, so another backend
can serve it without changing them. This release SHALL have one backend, which runs on the
user's machine.

#### Scenario: A run that prints
- **WHEN** a job's code is `print(1 + 1)` with no input files
- **THEN** the result's printed text is "2", with no error and no saved files

#### Scenario: A run that fails
- **WHEN** a job's code raises `ValueError("bad column")`
- **THEN** the result's error holds the exception and its traceback, and the text printed
  before it is kept

### Requirement: Code reads only its input files
The code SHALL see each input file as a copy under `/input/<name>`, and no other file of the
user's machine, the app or the Project. Changing or deleting a copy SHALL NOT change the Asset
it came from.

#### Scenario: Reading an input
- **WHEN** a job gives `trial.csv` and its code calls `pandas.read_csv("/input/trial.csv")`
- **THEN** the code reads the file's rows

#### Scenario: Reaching outside
- **WHEN** a job's code tries to open a path of the user's machine, such as the user's home
  folder or the Mini-Me Data folder
- **THEN** the file is not found, and nothing outside the job is read

#### Scenario: Deleting a copy
- **WHEN** a job's code deletes `/input/trial.csv`
- **THEN** the Asset `trial.csv` in the Project is unchanged

### Requirement: Code has no network
The code SHALL NOT reach any network address, local or remote, by any means it has, including
Python's sockets and HTTP libraries and the JavaScript host's fetch.

#### Scenario: Fetching a page
- **WHEN** a job's code tries to download `https://example.org`
- **THEN** the attempt fails, the run goes on, and the error is in the printed text or the
  result's error

### Requirement: Code reaches nothing of the app
The code SHALL NOT call any of the app's commands, read the app's settings or secrets, or
reach the main window. The window that hosts the sandbox SHALL be allowed only to take its
next job, read that job's input files and return that job's result.

#### Scenario: Calling an app command
- **WHEN** a job's code tries to call an app command, such as listing Projects
- **THEN** the call fails, and the app is unchanged

### Requirement: Saved files become new Assets
Files the code writes under `/output/` SHALL be returned in the result. When a Trait asked for
the run, the Rust core SHALL save each as a new Asset attached to the reply, through the same
checks as a Trait's saved file, so it stays inside the Project folder. No Asset SHALL be
changed or deleted by a run.

#### Scenario: Saving a chart
- **WHEN** a job's code saves `/output/yield.png`
- **THEN** `yield.png` is attached to the reply as a new Asset

#### Scenario: A name that already exists
- **WHEN** a job's code saves `/output/trial.csv` and the Project already has `trial.csv`
- **THEN** both are kept, each with its own Asset ID, and the existing `trial.csv` is unchanged

#### Scenario: A name the save checks refuse
- **WHEN** a job's code saves a file in a subfolder, such as `/output/plots/yield.png`
- **THEN** that file is not saved, the result says why, and nothing is written outside the
  Project folder

### Requirement: Fixed packages
The code SHALL be able to import Python's standard library and pandas, numpy, scipy,
scikit-learn, statsmodels and openpyxl, shipped with the app at pinned versions. It SHALL NOT
be able to install or download any other package.

#### Scenario: Importing a shipped package
- **WHEN** a job's code imports `statsmodels.api` with no network
- **THEN** the import succeeds

#### Scenario: Installing a package
- **WHEN** a job's code tries to install a package
- **THEN** the attempt fails, and no package is added

### Requirement: Each run starts fresh
Each run SHALL start a new interpreter. Nothing a run defines, imports or writes SHALL be seen
by a later run.

#### Scenario: A variable from an earlier run
- **WHEN** one run sets `x = 5` and a later run prints `x`
- **THEN** the later run fails with `NameError`

### Requirement: Run limits
A run SHALL end with a time-out after 120 seconds. The core SHALL refuse a job whose code is
larger than 64 KiB or whose input files total more than 200 MiB, and SHALL keep at most 20
saved files of at most 32 MiB each, saying in the result which were dropped.

#### Scenario: Endless loop
- **WHEN** a job's code runs `while True: pass`
- **THEN** the run ends after 120 seconds with the error code `timed_out`, and its saved files
  are discarded

#### Scenario: Too many saved files
- **WHEN** a job's code saves 25 files
- **THEN** the first 20 are kept and the result says 5 were dropped for the limit

### Requirement: Running out of memory fails the run
When the code uses more memory than the sandbox has, the run SHALL fail with an error that says
so, and the app and later runs SHALL keep working.

#### Scenario: A huge allocation
- **WHEN** a job's code builds a list of ten billion numbers
- **THEN** the run fails with an out-of-memory error, and the next run works

### Requirement: A run can be stopped
The core SHALL stop a run when the reply that asked for it is stopped or its call ends. A
stopped run's saved files SHALL be discarded and its result SHALL carry the error code
`call_not_active`.

#### Scenario: Stopping the reply
- **WHEN** the user stops a reply while its code is running
- **THEN** the run ends at once, and no file from it is saved

### Requirement: Runs wait their turn
The sandbox SHALL run one job at a time, in the order the jobs arrived; a job waiting for its
turn counts against its call's time only once it starts.

#### Scenario: Two replies at once
- **WHEN** two replies each ask for a run at the same time
- **THEN** one runs, the other waits and runs after it, and both finish
