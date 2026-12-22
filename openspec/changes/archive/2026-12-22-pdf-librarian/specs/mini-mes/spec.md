# mini-mes Delta Specification

## MODIFIED Requirements

### Requirement: Trait library
The Rust core SHALL hold a shared Trait library. Each Trait definition SHALL have:
- an `id` (UUID, stable across installations);
- a `name` (imperative verb in Title Case) and a `description`;
- a `color`: one bright fill on which a black line glyph stays legible, as DESIGN.md
  describes for Trait icons;
- optionally an `icon`: the name of one of the UI's Trait icons;
- the `adapter` that runs it;
- its `instructions` (text, or none for adapters that take none);
- optionally a `feature_flag`: the ID of a feature flag that hides the Trait while it is off.

A definition lists no tools and no Interactive Component kinds: a prompt-based Trait's model is
offered every tool, and an adapter that runs fixed code uses the tools its code calls.

The library holds built-in Traits, which are read-only, and user-made Traits, which the user
creates, edits and deletes as the Library editors describe. The built-in Traits are
*Summarize*, *Assist*, *Find Papers*, *Theorize*, *Scout*, *Refute*, *Plan*, *Wonder*,
*Experiment*, *Search CIP Dataverse*, *Run Python*, *Model*, *Predict*, *Index Sources*,
*Search Library*, *Manage Library*, *Profile Data*, *Validate Data*, *Clean Data*, *Join Data*, *Plot*,
*Describe Variables*, *Find Correlations*, *Detect Outliers*, *Find Clusters*, *Compare Groups*,
*Find Drivers*, *Check Confounders* and *Analyze Trends*, and the placeholder Trait *Collect Data*.

#### Scenario: Built-in Traits
- **WHEN** the app starts
- **THEN** the library contains *Summarize*, *Assist*, *Scout*, *Refute*, *Plan*,
  *Wonder* and *Experiment* (adapter `prompt`), *Find Papers* (adapter
  `asta-paper-finder`), *Theorize* (adapter `asta-theorizer`), *Search CIP Dataverse*
  (adapter `cip-dataverse`), *Run Python*, *Model* and *Predict* (adapter `code`),
  *Index Sources* (adapter `pdf-index`, ID `5f0c8a2e-6d1b-4b7e-9a43-2c8e1f0d7a17`),
  *Search Library* (adapter `pdf-search`), *Manage Library* (adapter `pdf-library`), *Profile Data* (adapter `data-profile`),
  *Validate Data* (adapter `data-validate`), *Clean Data* (adapter `data-clean`),
  *Join Data* (adapter `data-join`), *Plot* (adapter `data-plot`), *Describe Variables*
  (adapter `data-describe-variables`), *Find Correlations* (adapter `data-correlations`),
  *Detect Outliers* (adapter `data-outliers`), *Find Clusters* (adapter `data-clusters`),
  *Compare Groups* (adapter `data-compare-groups`), *Find Drivers* (adapter `data-drivers`),
  *Check Confounders* (adapter `data-confounders`), *Analyze Trends* (adapter `data-trends`),
  and the placeholder Trait *Collect Data* (adapter `echo`)

#### Scenario: Components of the built-in Traits
- **WHEN** the app starts
- **THEN** no built-in Trait definition holds a list of tools or component kinds

#### Scenario: User-made Traits join the library
- **WHEN** the app starts and `library.json` holds a valid Trait *Translate*
- **THEN** the library contains *Translate* next to the built-in Traits, marked as
  user-made

### Requirement: Predefined Mini-Mes
Mini-Me SHALL ship with twenty-one Mini-Mes:
- **Scribe:** "Summarizes your messages and the files you reference"; one Step running
  *Summarize*.
- **Assistant:** "Answers general questions and requests that no other Mini-Me specializes
  in, and can save files and show tables"; one Step running *Assist*, whose instructions
  make it a general assistant that uses its tools when the request needs them,
  reads referenced files when relevant and says when it does not know. Assistant also
  answers whenever routing has no confident choice.
- **Researcher:** "Finds research papers on a topic with Ai2's Paper Finder"; one Step
  running *Find Papers*.
- **Theorist:** "Builds scientific theories from the literature with Ai2's Theorizer"; one
  Step running *Theorize*.
- **PDF Librarian:** "Reads your PDFs, builds a Project library and searches it by meaning";
  the Workflow described by the PDF Librarian requirement below, gated behind the
  `pdf-librarian` feature flag.
- **Explorer:** "Suggests a range of directions worth exploring on a topic"; one Step
  running *Scout*.
- **Skeptic:** "Argues against a statement or claim to test how well it holds up"; one
  Step running *Refute*.
- **Planner:** "Plans a project as an architecture or an ordered list of steps"; one Step
  running *Plan*.
- **Inquirer:** "Asks questions that open up a topic further"; one Step running *Wonder*.
- **Experimenter:** "Designs experiments to test a hypothesis"; one Step running
  *Experiment*.
- **Profiler:** "Describes what is in a data table: its columns, types, missing values and
  duplicates"; one Step running *Profile Data*.
- **Validator:** "Checks a data table against rules and reports which checks fail"; one
  Step running *Validate Data*.
- **Curator:** "Cleans a data table and saves the result as a new file"; one Step running
  *Clean Data*.
- **Linker:** "Joins two data tables on their key columns"; one Step running *Join Data*.
- **Plotter:** "Draws interactive charts of a data table, from a set of chart types"; one Step
  running *Plot*.
- **CIP's Archivist:** "Finds datasets in CIP's Dataverse and downloads their files into the
  Project"; one Step running *Search CIP Dataverse*.
- **Investigator:** "Investigates a research question in several steps: explores it, plans,
  tests the plan against criticism and, if you approve, designs an experiment"; the
  Workflow described by the Investigator requirements below.
- **Exploratory Data Analysis:** "Explores a data table: describes its columns, finds
  correlations and outliers, and groups similar rows when that helps"; the Workflow
  described by the Exploratory Data Analysis requirement below.
- **Diagnostic Analytics:** "Looks into why something happened in a data table: compares
  groups, finds what goes with an outcome and checks for confounders, or follows a trend over
  time"; the Workflow described by the Diagnostic Analytics requirement below.
- **Coder:** "Writes and runs Python on your files to answer a request, from statistics to custom
  figures"; one Step running *Run Python*, a Trait whose adapter is `code`.
- **Predictive Analytics:** "Builds predictive models from a data table with leakage-safe
  validation and uses saved models to predict new rows with uncertainty intervals"; the
  Workflow described by the Predictive Analytics requirement below.

Only **PDF Librarian**, *Index Sources*, *Search Library*, and *Manage Library* are gated behind the `pdf-librarian`
feature flag; no other predefined Mini-Me or built-in Trait is gated behind a feature flag.

Their colours follow DESIGN.md's Mini-Me colour family, and no two share a colour.

#### Scenario: Mini-Mes available
- **WHEN** the `pdf-librarian` feature flag is off and the user types `@` in the composer
- **THEN** Scribe, Assistant, Researcher, Theorist, Explorer, Skeptic, Planner, Inquirer,
  Experimenter, Profiler, Validator, Curator, Linker, Plotter, CIP's Archivist, Investigator,
  Exploratory Data Analysis, Diagnostic Analytics, Coder and Predictive Analytics are offered,
  and PDF Librarian is hidden

#### Scenario: PDF Librarian available when flag is on
- **WHEN** the `pdf-librarian` feature flag is on and the user types `@` in the composer
- **THEN** PDF Librarian is offered under Literature alongside Researcher and Theorist

#### Scenario: General question
- **WHEN** the user sends "@Assistant what is late blight?"
- **THEN** Assistant answers with an explanation from the AI model chosen in Settings

#### Scenario: Routed to a new Mini-Me
- **WHEN** the user sends "Design an experiment to test whether early planting reduces late
  blight" without a mention, and routing picks Experimenter
- **THEN** Experimenter answers by running *Experiment*

#### Scenario: Routed to Plotter
- **WHEN** the user sends "#field-trial.csv plot yield over the season" without a mention,
  and routing picks Plotter
- **THEN** Plotter answers by running *Plot*

#### Scenario: Coder draws its own figure
- **WHEN** the user sends "@Coder #field-trial.csv what is the mean yield per variety? Make a plot
  showing it"
- **THEN** Coder answers with the means and its own figure, and the request is not handed to Plotter

### Requirement: Placeholder Traits
The Trait library SHALL contain the placeholder Trait *Collect Data* for a Trait that a later
change will build. Documents are written with the write-a-document tool, so there is no
*Document* Trait, and *Index Sources* is now built on `pdf-index`. Each placeholder runs on the
`echo` adapter and has no instructions. No predefined Mini-Me's Workflow SHALL reference a
placeholder Trait.

#### Scenario: Placeholders are in the library
- **WHEN** the app starts
- **THEN** the library contains *Collect Data* with adapter `echo`, *Index Sources* with adapter
  `pdf-index` keeping its ID `5f0c8a2e-6d1b-4b7e-9a43-2c8e1f0d7a17`, and no *Document*

#### Scenario: Placeholders can't be invoked
- **WHEN** the user types `@` in the composer, or sends a message without a mention
- **THEN** no offered or routed Mini-Me runs a placeholder Trait

### Requirement: Predefined Mini-Mes have groups
The predefined Mini-Mes SHALL have these groups: Thinking for Assistant, Scribe, Explorer,
Skeptic, Planner, Inquirer, Experimenter and Investigator; Literature for Researcher, Theorist
and PDF Librarian; Data for Profiler, Validator, Curator, Linker, Plotter, CIP's Archivist,
Exploratory Data Analysis, Diagnostic Analytics, Coder and Predictive Analytics.

#### Scenario: Data Mini-Mes
- **WHEN** the user types "@" alone
- **THEN** Profiler, Validator, Curator, Linker, Plotter, CIP's Archivist, Exploratory Data
  Analysis, Diagnostic Analytics, Coder and Predictive Analytics are listed under Data

#### Scenario: Literature Mini-Mes
- **WHEN** the `pdf-librarian` flag is on and the user types `@` alone
- **THEN** Researcher, Theorist and PDF Librarian are listed under Literature

## ADDED Requirements

### Requirement: PDF Librarian indexes or searches the Project library
The PDF Librarian Mini-Me's Workflow SHALL be a single Trait Step running *Manage Library*
(adapter `pdf-library`), so replies stream directly and show `library-documents` components
immediately below the reply text. *Manage Library* SHALL route each request internally to index
PDFs, search or list the library with full-text details from extracted Markdown, or index and then
search in one turn.

#### Scenario: Indexing request
- **WHEN** the user sends `@PDF Librarian index #canete_trial.pdf`
- **THEN** *Manage Library* extracts and indexes `canete_trial.pdf`, replies with its title and summary, and shows the `library-documents` card directly below the reply

#### Scenario: Search request
- **WHEN** the user sends `@PDF Librarian what do my papers say about late blight resistance?`
- **THEN** *Manage Library* searches the library, reads relevant sections of the matched extracted Markdown, streams a detailed answer in the user's language, and shows the `library-documents` card directly below the reply

#### Scenario: Index and search in one request
- **WHEN** the user sends `@PDF Librarian index #canete_trial.pdf and tell me what my library says about irrigation`
- **THEN** *Manage Library* indexes `canete_trial.pdf` first and then searches the library and answers from the extracted text in one reply
