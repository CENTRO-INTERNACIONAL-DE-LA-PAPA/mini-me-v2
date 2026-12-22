## ADDED Requirements

### Requirement: Templates
A template SHALL give a document a layout, a Quarto format the app bundles with its fonts, and a
starting body. Templates SHALL be bundled with the app, one folder each, so adding one needs no
code. The first template SHALL be IEEE paper: the IEEE conference layout, with Introduction,
Related work, Method, Results and Conclusion.

#### Scenario: IEEE paper
- **WHEN** the user picks IEEE paper beside Start blank
- **THEN** the document has the IEEE layout and the template's sections

### Requirement: Template menus
Draft report and Start blank SHALL each have a menu button beside them listing the templates by
name; picking one SHALL act at once, as the button does but with that template. Without
templates, the menu buttons SHALL not show.

#### Scenario: The menus
- **WHEN** the user opens the Report panel
- **THEN** Draft report and Start blank each have a menu button beside them that lists IEEE
  paper

### Requirement: Layouts
When a document's header sets `format` to a template's format, the core SHALL write that
template's layout files into the render folder and render to it, for the preview and for the PDF
export; any other document SHALL render as before. Layout files from the Project SHALL stay
refused, so only the app's own layouts are used.

#### Scenario: Offline IEEE
- **WHEN** the computer has no network and the user exports an IEEE document
- **THEN** the PDF has two columns in the IEEE font and ends with References listing Mini-Me

#### Scenario: A layout in the Project
- **WHEN** the Project holds an `_extensions` folder and a document names a layout from it
- **THEN** that folder is not copied into the render, and the render fails with Quarto's message

## MODIFIED Requirements

### Requirement: Drafting from a Conversation
Draft from this conversation SHALL show the Mini-Mes that replied in the Conversation, a "Draft
report" button with its template menu. Clicking the button, or a template in the menu, SHALL
create a document titled after the Conversation, with the user's name as author and the picked template's layout in its header,
open it, and fill its body with a report Scribe drafts from the Conversation's messages as the
text arrives; the template's body SHALL not be used. Nothing SHALL be added to the Conversation.

#### Scenario: Drafting
- **WHEN** Curator and Plotter have replied in "Trial design" and the user clicks Draft report
- **THEN** a document titled "Trial design" opens, the panel had shown Curator's and Plotter's
  avatars, and the report appears in the source as Scribe writes it, with no new message in the
  Conversation

#### Scenario: Drafting in a layout
- **WHEN** the user picks IEEE paper in Draft report's menu
- **THEN** the document's header names the IEEE layout, Scribe's report is its only body, and the
  preview shows it in two columns

#### Scenario: Nothing to draft from
- **WHEN** the Conversation has no reply from a Mini-Me, or a reply is running
- **THEN** Draft report cannot be clicked

#### Scenario: Without Quarto
- **WHEN** no Quarto is found
- **THEN** Draft report cannot be clicked

### Requirement: Starting a blank document
Start blank SHALL create a document named `untitled_document.qmd`, or the suffix name when that
is taken, titled "Untitled document", with the user's name as author when they have one, and its
references file as "A document's references" describes, and open it in the document view. Picking
a template in the menu beside it SHALL instead create the document titled and named after the
template, with its layout in the header and its body. It SHALL be available only while Quarto is
found.

#### Scenario: Blank document
- **WHEN** the user's name is "Ana Pérez" and they click Start blank
- **THEN** a document titled "Untitled document" by Ana Pérez opens, and Files lists it as
  `untitled_document.qmd`

#### Scenario: A second blank document
- **WHEN** the Project holds `untitled_document.qmd` and the user clicks Start blank
- **THEN** the new document is `untitled_document-1.qmd`

#### Scenario: From a template
- **WHEN** the user picks IEEE paper in the menu beside Start blank
- **THEN** a document titled "IEEE paper" opens with the template's sections in two columns, and
  Files lists it as `ieee_paper.qmd`
