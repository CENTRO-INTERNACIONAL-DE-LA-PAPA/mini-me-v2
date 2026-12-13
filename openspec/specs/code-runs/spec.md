# code-runs Specification

## Purpose
Defines how Mini-Me runs Python code that an AI model wrote: one contract owned by the Rust core,
the process and folder each run gets on the user's computer, what the guard refuses, the files
going in and out, the limits, and how a run fails.

## Requirements

### Requirement: One contract for a code run
The Rust core SHALL run code through one contract: a job holds Python code, input files (each a
name and its bytes) and limits; its result holds the text the code printed, its error if it
failed, and the files it saved. Callers SHALL depend only on this contract, so another backend
can serve it without changing them. This release SHALL have one backend, which runs the code on
the user's computer without a sandbox.

#### Scenario: A run that prints
- **WHEN** a job's code is `print(1 + 1)` with no input files
- **THEN** the result's printed text is "2", with no error and no saved files

#### Scenario: A run that fails
- **WHEN** a job's code raises `ValueError("bad column")`
- **THEN** the result's error holds the exception and its traceback, and the text printed
  before it is kept

### Requirement: Each run is its own process
Each run SHALL be a new process of the Python shipped with the app, started by the Rust core,
never by the sidecar, with the run's folder as its working folder.

#### Scenario: A variable from an earlier run
- **WHEN** one run sets `x = 5` and a later run prints `x`
- **THEN** the later run fails with `NameError`

### Requirement: Each run has its own folder
Each run SHALL get its own folder, `sandboxes/<run-id>/` inside its Project's folder, created
through the Project-folder confinement check, holding the code as `run.py`, the input copies
under `input/` and the files the code saves under `output/`. The folder SHALL be kept after the
run and removed only with its Project.

#### Scenario: A run's folder
- **WHEN** a run of code reading `input/trial.csv` and saving `output/means.csv` ends
- **THEN** the Project folder holds `sandboxes/<run-id>/run.py`, `input/trial.csv` and
  `output/means.csv`

### Requirement: No secrets reach a run
A run's process SHALL start with an emptied environment: none of the app's or the user's
environment variables, only the few the operating system needs for Python to start, and the
home and temporary folders pointing into the run's folder. No secret SHALL be passed to it in
any way.

#### Scenario: Reading the environment
- **WHEN** a job's code prints every environment variable
- **THEN** none holds an API key, a token or a path outside the run's folder, other than the
  ones the operating system needs

### Requirement: The guard refuses what code should not do
Before the code runs, the run's process SHALL install a guard that refuses, with an error the
code sees: any network connection; starting another program or process; writing or deleting a
file outside the run's folder; and reading a file in the user's home folder or the Mini-Me Data
folder outside the run's folder, except the Python install the app ships.

#### Scenario: Fetching a page
- **WHEN** a job's code tries to download `https://example.org`
- **THEN** the attempt fails with the guard's error, and the run goes on

#### Scenario: Reading outside
- **WHEN** a job's code tries to open a file in the user's home folder, the Mini-Me Data folder
  or another run's folder
- **THEN** the attempt fails with the guard's error, and nothing outside the run's folder is
  read

#### Scenario: Starting a program
- **WHEN** a job's code calls `subprocess.run(["ls"])` or `os.system("ls")`
- **THEN** the attempt fails with the guard's error

#### Scenario: Importing a shipped package
- **WHEN** a job's code imports `statsmodels.api`
- **THEN** the import succeeds

### Requirement: Input files are copies
The code SHALL see each input file as a copy under `input/<name>` in its folder. Changing or
deleting a copy SHALL NOT change the Asset it came from.

#### Scenario: Reading an input
- **WHEN** a job gives `trial.csv` and its code calls `pandas.read_csv("input/trial.csv")`
- **THEN** the code reads the file's rows

#### Scenario: Deleting a copy
- **WHEN** a job's code deletes `input/trial.csv`
- **THEN** the Asset `trial.csv` in the Project is unchanged

### Requirement: Saved files become new Assets
Files the code writes at the top of `output/` SHALL be returned in the result. When a Trait asked
for the run, the Rust core SHALL save each as a new Asset attached to the reply, through the same
checks as a Trait's saved file, so it stays inside the Project folder. No Asset SHALL be changed
or deleted by a run.

#### Scenario: Saving a chart
- **WHEN** a job's code saves `output/yield.png`
- **THEN** `yield.png` is attached to the reply as a new Asset

#### Scenario: A name that already exists
- **WHEN** a job's code saves `output/trial.csv` and the Project already has `trial.csv`
- **THEN** both are kept, each with its own Asset ID, and the existing `trial.csv` is unchanged

#### Scenario: A file in a subfolder
- **WHEN** a job's code saves `output/plots/yield.png`
- **THEN** that file is not saved as an Asset, and the result says why

### Requirement: Fixed packages
The code SHALL be able to import Python's standard library and the packages shipped with the
app's Python, including pandas, numpy, scipy, scikit-learn, statsmodels, openpyxl and matplotlib.
matplotlib SHALL draw without a display, and keep its configuration and font cache inside the
run's folder. The code SHALL NOT be able to install a package.

#### Scenario: Installing a package
- **WHEN** a job's code tries to install a package
- **THEN** the attempt fails, and no package is added

#### Scenario: A figure
- **WHEN** a job's code plots yield by site with matplotlib and saves `output/yield_by_site.png`
- **THEN** the run saves `yield_by_site.png`, with no window opened and nothing written outside
  the run's folder

### Requirement: Run limits
A run SHALL end with a time-out after 120 seconds. The core SHALL refuse a job whose code is
larger than 64 KiB or whose input files total more than 200 MiB, and SHALL save as Assets at most
20 files of at most 32 MiB each, saying in the result which were dropped.

#### Scenario: Endless loop
- **WHEN** a job's code runs `while True: pass`
- **THEN** its process is ended after 120 seconds, the result carries the error code
  `timed_out`, and none of its files is saved as an Asset

#### Scenario: Too many saved files
- **WHEN** a job's code saves 25 files
- **THEN** 20 are saved as Assets and the result says 5 were dropped for the limit

### Requirement: A crashed run does not crash the app
When a run's process ends without a result, for example because it ran out of memory, the run
SHALL fail with an error that says so, and the app and later runs SHALL keep working.

#### Scenario: A huge allocation
- **WHEN** a job's code allocates more memory than the computer has
- **THEN** the run fails with an error saying its process ended, and the next run works

### Requirement: A run can be stopped
The core SHALL end a run's process when the reply that asked for it is stopped or its call ends.
A stopped run's files SHALL NOT be saved as Assets, and its result SHALL carry the error code
`call_not_active`.

#### Scenario: Stopping the reply
- **WHEN** the user stops a reply while its code is running
- **THEN** the run's process ends at once, and no file from it is saved as an Asset

### Requirement: Runs wait their turn
The core SHALL run one job at a time, in the order the jobs arrived; a job waiting for its turn
counts against its call's time only once it starts.

#### Scenario: Two replies at once
- **WHEN** two replies each ask for a run at the same time
- **THEN** one runs, the other waits and runs after it, and both finish
