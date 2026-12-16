## ADDED Requirements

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
