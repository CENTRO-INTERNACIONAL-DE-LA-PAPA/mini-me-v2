# mini-mes Specification

## Purpose

Defines the shared Trait library and the Mini-Mes built from it: what a Trait and a Mini-Me
definition hold, which ones Mini-Me ships with, and how the UI lists and shows them.

## Requirements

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
*Experiment*, *Explain*, *Search CIP Dataverse*, *Run Python*, *Model*, *Predict*, *Index Sources*,
*Search Library*, *Profile Data*, *Validate Data*, *Clean Data*, *Join Data*, *Plot*,
*Describe Variables*, *Find Correlations*, *Detect Outliers*, *Find Clusters*, *Compare Groups*,
*Find Drivers*, *Check Confounders* and *Analyze Trends*, and the placeholder Trait *Collect Data*.

#### Scenario: Built-in Traits
- **WHEN** the app starts
- **THEN** the library contains *Summarize*, *Assist*, *Scout*, *Refute*, *Plan*,
  *Wonder*, *Experiment* and *Explain* (adapter `prompt`), *Find Papers* (adapter
  `asta-paper-finder`), *Theorize* (adapter `asta-theorizer`), *Search CIP Dataverse*
  (adapter `cip-dataverse`), *Run Python*, *Model* and *Predict* (adapter `code`),
  *Index Sources* (adapter `pdf-index`, ID `5f0c8a2e-6d1b-4b7e-9a43-2c8e1f0d7a17`),
  *Search Library* (adapter `pdf-search`), *Profile Data* (adapter `data-profile`),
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

### Requirement: A Trait is shown by its icon
Every built-in Trait SHALL carry an icon. Wherever the UI shows a Trait (the Library's Traits
list, a Mini-Me's Traits, the Trait editor's header and the Workflow editor's Trait Steps) it
SHALL show the Trait's icon as a plain line icon in ink, never on a filled or tinted tile. A
Trait without an icon, or whose icon the UI does not know, SHALL show the puzzle piece.

#### Scenario: Built-in Traits differ
- **WHEN** the user opens the Library's Traits section
- **THEN** *Summarize* and *Plot* each show their own icon, and neither shows the puzzle piece

#### Scenario: Trait Step
- **WHEN** a Workflow runs *Plot*
- **THEN** its node shows *Plot*'s icon

#### Scenario: Unknown icon
- **WHEN** `library.json` holds a Trait whose icon is not one the UI knows
- **THEN** the Trait is listed and shows the puzzle piece

### Requirement: Mini-Me definitions
Each Mini-Me SHALL have:
- an `id` (UUID, stable across installations);
- a `name` and a `description`;
- colours `tint`, `solid` and `ink`;
- an avatar: one part per avatar layer, by layer name: a `base`, `eyes` and a `mouth`, and
  optionally an `accessory` and a `held` item, each the id of one of the UI's avatar part
  files for that layer;
- a `group`, one of `thinking`, `literature` and `data`, which the `@` list shows it under;
- exactly one Workflow, a list of Steps as Workflows define them;
- optionally a `feature_flag`: the ID of a feature flag that hides the Mini-Me while it is
  off.

A Mini-Me's Traits are the Traits its Trait Steps reference. The predefined Mini-Mes are
built-in and read-only. User-made Mini-Mes are created, edited and deleted as the Library
editors describe. The list of Mini-Mes the UI gets SHALL say for each whether it is built-in.

#### Scenario: One-Step Workflow
- **WHEN** a Mini-Me whose Workflow has one Trait Step answers a message
- **THEN** that Step's Trait is the one called

#### Scenario: Multi-Step Workflow
- **WHEN** Investigator answers a message
- **THEN** its reply is produced by running each Step of its Workflow

#### Scenario: Unknown group
- **WHEN** the built-in library names a Mini-Me with a `group` other than `thinking`,
  `literature` or `data`, or with none
- **THEN** the library fails to load, naming that Mini-Me; a user-made Mini-Me with such a
  group is skipped instead

#### Scenario: User-made Mini-Me is listed
- **WHEN** the user has saved "Field Translator"
- **THEN** the UI's list of Mini-Mes includes it after the built-in ones, marked as not
  built-in

### Requirement: Avatars are drawn from layers
The UI SHALL draw an avatar by stacking its parts in layer order: Base, Eyes, Mouth, Accessory,
Held item. Each part SHALL be an SVG file in its layer's folder, used as exported: its body
and freckle placeholder colours SHALL take the Mini-Me's `solid` and `ink`. A layer without
parts SHALL NOT be offered, and an unknown part id SHALL draw nothing for its layer.

#### Scenario: Built-in Mini-Mes look as before
- **WHEN** the app shows Scribe
- **THEN** Scribe has the long base, round open eyes, no visible mouth and a bow tie, in
  Scribe's colours

#### Scenario: A new part
- **WHEN** a developer adds an exported SVG to the accessories folder
- **THEN** the next build offers it as an accessory, coloured and animated like the others

#### Scenario: Held item without parts
- **WHEN** the Held item folder is empty
- **THEN** no Held item is offered when picking a Mini-Me's avatar

### Requirement: Predefined Mini-Mes
Mini-Me SHALL ship with twenty-two Mini-Mes:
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
- **Explainer:** "Explains unfamiliar terms in plain language, and goes deeper with examples
  or step-by-step technical detail when you ask"; one Step running *Explain*.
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
  the Workflow described by the Investigator requirements below.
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

Only **PDF Librarian**, *Index Sources* and *Search Library* are gated behind the `pdf-librarian`
feature flag; no other predefined Mini-Me or built-in Trait is gated behind a feature flag.

Their colours follow DESIGN.md's Mini-Me colour family, and no two share a colour.

#### Scenario: Mini-Mes available
- **WHEN** the `pdf-librarian` feature flag is off and the user types `@` in the composer
- **THEN** Scribe, Assistant, Researcher, Theorist, Explorer, Skeptic, Planner, Inquirer,
  Experimenter, Explainer, Profiler, Validator, Curator, Linker, Plotter, CIP's Archivist,
  Investigator, Exploratory Data Analysis, Diagnostic Analytics, Coder and Predictive Analytics
  are offered, and PDF Librarian is hidden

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

### Requirement: A Mini-Me is shown by name, avatar and colour
The UI SHALL get the list of Mini-Mes (ID, name, description, colours, avatar, group) from the
Rust core. It SHALL show each reply authored by a Mini-Me with that Mini-Me's name and its
avatar, whose body is in its `solid` colour and whose freckles are in its `ink`. Wherever the
UI names a Mini-Me inline (an `@` mention in the composer, a sent message or a reply, an entry
in the `@` list, a name in a reaction tooltip), it SHALL show the Mini-Me's pill: its avatar
and name on a rounded chip in its `tint` with `ink` text. A reply whose Mini-Me is unknown
SHALL show "Mini-Me" with a neutral avatar, and an inline name of an unknown Mini-Me SHALL show
a neutral pill.

#### Scenario: Reply header
- **WHEN** Scribe answers
- **THEN** the reply's header reads "Scribe" next to Scribe's avatar in Scribe's solid
  colour

#### Scenario: Unknown Mini-Me
- **WHEN** a Conversation holds a reply from a Mini-Me that no longer exists
- **THEN** the reply is shown as "Mini-Me" with a neutral avatar and its text intact

#### Scenario: Mention in a sent message
- **WHEN** the user sends a message mentioning @Skeptic
- **THEN** "@Skeptic" is shown as Skeptic's pill

#### Scenario: Mention in the composer
- **WHEN** the user picks Skeptic from the `@` list
- **THEN** the composer shows "@Skeptic" as Skeptic's pill, with Skeptic's avatar

#### Scenario: Mention of a Mini-Me that no longer exists
- **WHEN** a sent message mentions a Mini-Me that no longer exists
- **THEN** its mention is shown as a neutral pill with the text it had

#### Scenario: Reaction tooltip
- **WHEN** the user points at a reaction Skeptic added
- **THEN** a tooltip names Skeptic as its pill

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

### Requirement: Built Traits keep their placeholder ID
When a change builds a Trait that is a placeholder, it SHALL keep the placeholder's ID and
replace its adapter, so anything that references the Trait keeps working.

#### Scenario: Building a placeholder
- **WHEN** a later change builds *Code*
- **THEN** *Code* has the same ID as its placeholder and no longer uses `echo`

### Requirement: Investigator explores, then plans
Investigator's Workflow SHALL start with a parallel Step whose branches are "Directions",
running *Scout*, and "Questions", running *Wonder*, followed by a *Plan* Step.

#### Scenario: Opening a question
- **WHEN** the user sends "@Investigator does early planting reduce late blight?"
- **THEN** *Scout* and *Wonder* run at the same time, then *Plan* runs with both of their
  outputs

### Requirement: Investigator tests its plan against criticism
After its first *Plan* Step, Investigator's Workflow SHALL run a loop of *Refute* then
*Plan*, at most 2 times, whose question asks whether the latest critique found a serious
flaw that the revised plan may still have.

#### Scenario: Sound plan
- **WHEN** the model answers `stop` after the first run of the loop
- **THEN** *Refute* and *Plan* ran once each inside the loop

### Requirement: Investigator designs an experiment only if approved
Investigator's Workflow SHALL end with a condition asking whether the plan rests on a
hypothesis that an experiment could test. Its "testable" branch runs an approval, "Design an
experiment to test this plan's hypothesis?", then *Experiment*; its "not testable" branch
runs *Wonder*.

#### Scenario: Testable plan, approved
- **WHEN** the model finds the plan testable and the user approves
- **THEN** the reply's text is *Experiment*'s design, and its progress card lists every Step
  that ran

#### Scenario: Not testable
- **WHEN** the model finds the plan not testable
- **THEN** no approval is asked, and the reply's text is the questions *Wonder* wrote

### Requirement: The @ list finds, describes and groups Mini-Mes
While the user types an `@` query in the composer, the UI SHALL list the Mini-Mes whose name
contains the query, ignoring case and accents. Each entry SHALL show the Mini-Me's pill and its
description. Entries SHALL be grouped under the headings Thinking, Literature and Data, in
that order, keeping the library's order within a group; a group with no matching Mini-Me SHALL
be left out.

#### Scenario: Narrowing the list
- **WHEN** the user types "@pro"
- **THEN** the list shows Profiler under Data, and no other Mini-Me

#### Scenario: Groups
- **WHEN** the user types "@" alone
- **THEN** the list shows every Mini-Me under its group's heading, with its description

### Requirement: Picking from the suggestion list with the keyboard
In the `@`, `#` and `$` suggestion lists, the up and down arrow keys SHALL move a highlight
through the entries, and Enter or Tab SHALL pick the highlighted entry. Escape SHALL close the
list. The first entry SHALL be highlighted until the user moves the highlight, and again
whenever the query changes.

#### Scenario: Picking with the keyboard
- **WHEN** the user types "@" and presses the down arrow, then Enter
- **THEN** the second entry is inserted as a mention

#### Scenario: No match
- **WHEN** the user types "@zzz"
- **THEN** no list is shown, and Enter sends the message as usual

### Requirement: Picked references are pills in the composer
After the user picks a Mini-Me, a file or a table or chart in the composer, or adds a table
or chart with its reference button, the composer SHALL show that reference inline as it is
shown in a sent message: a Mini-Me's pill, a file chip, or a table or chart chip with its
icon. Typing, selecting, undo, paste and input methods SHALL work as in a plain text box, and
the caret SHALL stay where the text it follows is drawn, however many references the text
holds.

#### Scenario: Picked mention
- **WHEN** the user types "@Sk" and picks Skeptic
- **THEN** "@Skeptic" is shown as Skeptic's pill in the composer before sending

#### Scenario: Caret after several references
- **WHEN** the composer holds an `@` mention, a `#` file and a long `$` reference, and the
  user types after them
- **THEN** the caret is drawn right after the last character typed

### Requirement: Picked references act as one block
In the composer, a picked reference SHALL act as one block: the caret SHALL step over it, a
selection SHALL hold all of it or none of it, and Backspace or Delete next to it SHALL remove
all of it. The message SHALL be sent with the reference's label as its text, and copying or
cutting text with references SHALL put the text as it would be sent on the clipboard. A new
line typed with Shift+Enter SHALL be sent as a line break.

#### Scenario: Stepping over a picked mention
- **WHEN** the caret is right after a picked "@Skeptic" and the user presses the left arrow
- **THEN** the caret moves to just before "@"

#### Scenario: Deleting a picked mention
- **WHEN** the caret is right after a picked "@Skeptic" and the user presses Backspace
- **THEN** the whole mention is removed

#### Scenario: Sent text
- **WHEN** the user sends "Ask " followed by a picked "@Skeptic" and " about this"
- **THEN** the message's content is "Ask @Skeptic about this" and its `mini_me` Text
  Component covers "@Skeptic"

### Requirement: Predefined Mini-Mes have groups
The predefined Mini-Mes SHALL have these groups: Thinking for Assistant, Scribe, Explorer,
Skeptic, Planner, Inquirer, Experimenter, Explainer and Investigator; Literature for Researcher,
Theorist and PDF Librarian; Data for Profiler, Validator, Curator, Linker, Plotter, CIP's Archivist,
Exploratory Data Analysis, Diagnostic Analytics, Coder and Predictive Analytics.

#### Scenario: Data Mini-Mes
- **WHEN** the user types "@" alone
- **THEN** Profiler, Validator, Curator, Linker, Plotter, CIP's Archivist, Exploratory Data
  Analysis, Diagnostic Analytics, Coder and Predictive Analytics are listed under Data

#### Scenario: Literature Mini-Mes
- **WHEN** the `pdf-librarian` flag is on and the user types `@` alone
- **THEN** Researcher, Theorist and PDF Librarian are listed under Literature

#### Scenario: Explainer under Thinking
- **WHEN** the user types "@Exp"
- **THEN** Explorer, Experimenter and Explainer are listed under Thinking

### Requirement: Exploratory Data Analysis explores a table in Steps
The Exploratory Data Analysis Mini-Me's Workflow SHALL run *Profile Data*, *Describe
Variables*, *Find Correlations* and *Detect Outliers*, in that order, then a condition asking
whether clustering is worthwhile for the table, whose "cluster" branch runs *Find Clusters* and
whose "skip" branch has no Steps. Every Step but *Profile Data* is an analysis code Trait, which
draws the figures the message asks for.

#### Scenario: Exploring a table
- **WHEN** the user sends "@Exploratory Data Analysis explore #field-trial.csv" for a table of
  240 rows with five number columns
- **THEN** the reply's progress card shows *Profile Data*, *Describe Variables*, *Find
  Correlations* and *Detect Outliers* done, the condition answered "cluster", and *Find
  Clusters* done

#### Scenario: Too little to cluster
- **WHEN** the table has one number column
- **THEN** the condition answers "skip", and *Find Clusters* does not run

#### Scenario: Extra chart asked for
- **WHEN** the message is "explore #field-trial.csv and show mean yield by site"
- **THEN** a code Step draws mean yield by site, and the reply shows it as an `image`
  Interactive Component

#### Scenario: Every Step reads the same table
- **WHEN** the message references `field-trial.csv`
- **THEN** every Step of the run reads `field-trial.csv`

### Requirement: Diagnostic Analytics asks, then picks its method
The Diagnostic Analytics Mini-Me's Workflow SHALL run two conditions in order: "clear"
(no Steps) or "unclear" (a written-answer approval whose questions the AI model writes); then
"groups" (*Compare Groups*), "drivers" (*Find Drivers*, then *Check Confounders*) or "trend"
(*Analyze Trends*). Its Steps are analysis code Traits, which draw the figures the message asks
for.

#### Scenario: A clear groups question
- **WHEN** the user sends "@Diagnostic Analytics #field-trial.csv does yield_t_ha differ
  between sites?"
- **THEN** the first condition answers "clear", the second "groups", *Compare Groups* runs, and
  no approval is shown

#### Scenario: An unclear question
- **WHEN** the user sends "@Diagnostic Analytics why is yield low? #field-trial.csv"
- **THEN** the first condition answers "unclear", and the reply waits at an approval with
  questions about the outcome and the possible drivers

#### Scenario: Drivers, then confounders
- **WHEN** the user's answer says "yield_t_ha; check rainfall_mm, with altitude_m as a control"
- **THEN** the second condition answers "drivers", and *Find Drivers* runs, then *Check
  Confounders* with `rainfall_mm` as its focus and `altitude_m` as a control

### Requirement: Predictive Analytics asks, then models or predicts
The Predictive Analytics Mini-Me's Workflow SHALL run two conditions in order: "clear" (no
Steps) or "unclear" (a written-answer approval whose questions the AI model writes); then
"model" (*Model*), "predict" (*Predict*), or "both" (*Model*, then *Predict*). *Model* and
*Predict* draw the figures the message asks for.

#### Scenario: Clear modeling request
- **WHEN** the user sends "@Predictive Analytics predict yield_t_ha on #field-trial.csv using
  grouped validation by site"
- **THEN** the first condition answers "clear", the second "model", *Model* runs, and no
  clarifying approval is shown before *Model*

#### Scenario: Unclear modeling request
- **WHEN** the user sends "@Predictive Analytics forecast my data #field-trial.csv"
- **THEN** the first condition answers "unclear", and the reply waits at a written-answer
  approval with questions about the target, time or grouping structure, and goal

#### Scenario: Prediction with a saved model
- **WHEN** the user sends "@Predictive Analytics apply #model.joblib to #new-plots.csv"
- **THEN** the first condition answers "clear", the second "predict", and *Predict* runs

#### Scenario: Train and predict in one request
- **WHEN** the user sends "@Predictive Analytics train a model for yield_t_ha on #train.csv
  and predict on #test.csv"
- **THEN** the second condition answers "both", *Model* runs first and saves the model bundle,
  and *Predict* runs next using that saved model on `test.csv`

### Requirement: A feature flag can hide a library entry
A built-in Mini-Me or Trait definition MAY name a feature flag by its ID. While that flag is
off, the entry is not in the `@` list, not in the Library view, and not offered to Jev, to
hand-off, or in a run's Mini-Me list. While the flag is on, the entry is listed and offered
as any other entry. A user-made Mini-Me whose Workflow references a Trait hidden by a flag
SHALL itself not be in the `@` list and not be offered to routing while the flag is off, and
SHALL return when the flag is on.

#### Scenario: The experimental Mini-Mes, flag off
- **WHEN** a built-in Mini-Me names a flag that is off and the user types `@`
- **THEN** the list does not offer that Mini-Me

#### Scenario: The experimental Mini-Mes, flag on
- **WHEN** the tester switches that flag on
- **THEN** the Mini-Me is in the `@` list, offered to routing, and in the Library view, without
  a restart

#### Scenario: User-made Mini-Me over a hidden Trait
- **WHEN** the user has saved a Mini-Me whose Workflow runs a built-in Trait that names a flag,
  and that flag is off
- **THEN** the Mini-Me is not in the `@` list and not offered to routing, and turning the flag
  on lists and offers it again

### Requirement: PDF Librarian indexes or searches the Project library
The PDF Librarian Mini-Me's Workflow SHALL run a condition Step with branches `"index"`
(*Index Sources*), `"search"` (*Search Library*), and `"both"` (*Index Sources*, then
*Search Library*). Both *Index Sources* and *Search Library* SHALL also be available in the Trait
library (while the `pdf-librarian` flag is on) for users to compose in custom Mini-Mes.

#### Scenario: Indexing request
- **WHEN** the user sends `@PDF Librarian index #canete_trial.pdf`
- **THEN** the condition picks `"index"` and *Index Sources* extracts and indexes
  `canete_trial.pdf`, recording a `library-documents` card in the Step

#### Scenario: Search request
- **WHEN** the user sends `@PDF Librarian what do my papers say about late blight resistance?`
- **THEN** the condition picks `"search"` and *Search Library* searches the library, reads
  relevant sections of the matched extracted Markdown, writes a detailed answer in the user's
  language and records a `library-documents` card in the Step

#### Scenario: Index and search in one request
- **WHEN** the user sends `@PDF Librarian index #canete_trial.pdf and tell me what my library says about irrigation`
- **THEN** the condition picks `"both"`, *Index Sources* indexes `canete_trial.pdf` first and
  *Search Library* searches the library and answers from the extracted text next
