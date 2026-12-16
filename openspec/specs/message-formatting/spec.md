# message-formatting Specification

## Purpose
Defines how the text of a Mini-Me's reply and of an opened Step output is formatted: which
Markdown renders, what is shown as text instead, how links open and how Text Components
stay chips.

## Requirements

### Requirement: Replies render Markdown
The UI SHALL render the content of a message authored by a Mini-Me, and the output of a Trait
Step opened in a Workflow's progress card, as GitHub-flavoured Markdown: bold, italics,
strikethrough, headings, ordered and unordered lists, task lists, block quotes, inline code,
code blocks, links, horizontal rules and tables. A single line break SHALL show as a line
break. The user's own messages and system messages SHALL stay plain text.

#### Scenario: Bold and lists
- **WHEN** a Mini-Me replies "**Claim:** the sky is blue\n\n- first\n- second"
- **THEN** "Claim:" is bold and "first" and "second" are shown as a bulleted list, without
  the `**` and `-` markers

#### Scenario: Table
- **WHEN** a reply holds a Markdown table
- **THEN** it is shown as a table with a header row, on a bordered card

#### Scenario: Line break
- **WHEN** a reply holds "Yield\nper plot" on two lines
- **THEN** "per plot" is shown on its own line

#### Scenario: Opened Step output
- **WHEN** the user opens a done Trait Step in Investigator's progress card and its output
  holds a numbered list
- **THEN** the output is shown as a numbered list

#### Scenario: User message stays plain
- **WHEN** the user sends "**draft** notes"
- **THEN** the sent message shows "**draft** notes" as typed

### Requirement: HTML and images are not rendered
Raw HTML in a reply SHALL be shown as text and never rendered. A Markdown image SHALL be shown
as a link with its alt text, and the image SHALL NOT be loaded, so a reply never makes the
app fetch anything.

#### Scenario: HTML in a reply
- **WHEN** a reply holds `<b>hi</b><script>alert(1)</script>`
- **THEN** that text is shown as typed, and nothing runs

#### Scenario: Image in a reply
- **WHEN** a reply holds `![field](https://example.org/plot.png)`
- **THEN** a link reading "field" is shown and no request is made for the image

### Requirement: Links open in the browser
A link in a reply SHALL open in the user's default browser, never inside the app window. Only
`http`, `https` and `mailto` links SHALL be active; any other link SHALL be shown as its text.

#### Scenario: Web link
- **WHEN** the user clicks a link to `https://cipotato.org` in a reply
- **THEN** it opens in the default browser and the app stays on the Conversation

#### Scenario: Unsafe link
- **WHEN** a reply holds `[click](javascript:alert(1))`
- **THEN** "click" is shown as plain text

### Requirement: Text Components stay chips in Markdown
A reply's Text Components SHALL keep showing as chips at their positions while the rest of the
text is formatted: a `mini_me` Text Component as the Mini-Me's pill, an `asset` one as a file
chip that opens the file.

#### Scenario: Mention inside a list
- **WHEN** a reply holds a list item "ask @Skeptic next" whose "@Skeptic" is a `mini_me` Text
  Component
- **THEN** the item is shown in a list with "@Skeptic" as Skeptic's pill

### Requirement: Streaming text is formatted as it arrives
While a reply streams, the text received so far SHALL be formatted as Markdown. A marker
whose closing half has not arrived yet SHALL be shown as typed until it does. A finished reply
SHALL NOT be formatted again unless its content changes.

#### Scenario: Unfinished bold
- **WHEN** a streaming reply has received "the **main"
- **THEN** it shows "the **main" as typed, and "main" turns bold once the closing `**`
  arrives

### Requirement: File chips show their file's kind and maker
A file chip (references, the `#` picker, files a Step saved, hand-offs) SHALL be white and outlined, led by the icon of the file's kind, showing its name without `#`. An attached file SHALL be a small white card with that icon (an image's thumbnail), its name, size and type. The icon SHALL be in the `ink` of the Mini-Me that created the Asset, named in the tooltip; for a user-uploaded Asset, neutral.

#### Scenario: Referencing a Mini-Me file in the composer
- **WHEN** the user picks `#trial_data_clusters.csv` (created by Exploratory Data Analysis) in the composer
- **THEN** the `#` picker, the composer and the sent message show a white chip "trial_data_clusters.csv" led by a data-file icon in Exploratory Data Analysis's `ink`

#### Scenario: Referencing a user-uploaded file in the composer
- **WHEN** the user picks `#trial_data.csv` (uploaded by the user) in the composer
- **THEN** the chip is led by a neutral data-file icon

### Requirement: Replies render LaTeX math
The UI SHALL render inline LaTeX math (`$…$`, `\(…\)`) and display LaTeX math (`$$…$$`,
`\[…\]`) in Mini-Me replies and opened Trait Step outputs offline with bundled fonts and no
network requests. Math inside code spans or fenced code blocks SHALL stay literal code, wide
display formulas SHALL scroll horizontally, and user messages, system messages and Interactive
Components SHALL NOT render math.

#### Scenario: Inline math in a reply
- **WHEN** a Mini-Me replies `The sample variance is $s^2 = \frac{1}{n-1}\sum (x_i - \bar{x})^2$.`
- **THEN** the formula renders as formatted inline math within the sentence, offline, without
  showing raw `$` delimiters

#### Scenario: Display math in a reply
- **WHEN** a Mini-Me replies with `$$\frac{a}{b}$$` or `\[\frac{a}{b}\]`
- **THEN** the formula renders as a centred display math block, offline

#### Scenario: Parenthesised inline math
- **WHEN** a Mini-Me replies `Mean \(\bar{x}\) and variance \(s^2\)`
- **THEN** both formulas render as formatted inline math

#### Scenario: Opened Trait Step output
- **WHEN** the user opens a done Trait Step whose output contains `$R^2 = 0.84$`
- **THEN** the formula renders as formatted inline math in the Step output

#### Scenario: Math inside code stays literal
- **WHEN** a Mini-Me replies ``Use `$x^2$` for a square``
- **THEN** `$x^2$` is shown literally inside inline code and not rendered as math

#### Scenario: User message stays plain
- **WHEN** the user sends `Check $x^2$ and $$\frac{a}{b}$$`
- **THEN** the sent message shows the raw text as typed

#### Scenario: Unfinished math while streaming
- **WHEN** a streaming reply has received `The formula is $\frac{a}{b}` without a closing `$`
- **THEN** it shows `The formula is $\frac{a}{b}` as typed until the closing `$` arrives

#### Scenario: Text Components alongside math
- **WHEN** a reply contains a Text Component labelled `$trial` and an inline formula `$x^2$`
- **THEN** `$trial` renders as its chip and `$x^2$` renders as formatted math

### Requirement: Currency and plain text are not mistaken for math
Single-dollar inline math SHALL require no whitespace immediately after the opening `$`, no
whitespace immediately before the closing `$`, no line break inside the span, no unescaped `$`
inside the span, and no ASCII digit immediately after the closing `$`. Escaped dollar signs
(`\$`) SHALL NOT open or close math.

#### Scenario: Prices in a sentence
- **WHEN** a Mini-Me replies `The seed costs between $5 and $10 per bag.`
- **THEN** `$5` and `$10` are shown as plain text, not rendered as math

#### Scenario: Price followed by inline math
- **WHEN** a Mini-Me replies `A $5 plot yields $x^2$ tubers.`
- **THEN** `$5` is shown as plain text and `$x^2$` renders as formatted inline math

#### Scenario: Escaped dollar signs
- **WHEN** a Mini-Me replies `Use \$a\$ as a placeholder`
- **THEN** `$a$` is shown as plain text

### Requirement: Invalid LaTeX falls back to its source text
When a math expression cannot be parsed as valid LaTeX, the UI SHALL show that expression's
original source text (including its delimiters) in the surrounding text colour, without error
colouring, without crashing, and without preventing the rest of the reply from rendering.

#### Scenario: Invalid inline LaTeX
- **WHEN** a Mini-Me replies `Before $\frac{a}{$ after and $x^2$`
- **THEN** `$\frac{a}{$` is shown as plain text in the surrounding text colour, `Before` and
  `after` render normally, and `$x^2$` renders as formatted inline math

#### Scenario: Invalid display LaTeX
- **WHEN** a Mini-Me replies with `$$\unknowncommand{$$` followed by `Next paragraph.`
- **THEN** `$$\unknowncommand{$$` is shown as plain text in the surrounding text colour and
  `Next paragraph.` renders normally
