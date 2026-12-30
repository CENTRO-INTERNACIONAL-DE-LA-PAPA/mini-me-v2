# asta Specification

## Purpose

Defines how Mini-Me uses Ai2's Asta: signing in to an Ai2 account, keeping its tokens, and
the adapters that run the Asta-based Traits *Find Papers* and *Theorize*.

## Requirements

### Requirement: Signing in to an Ai2 account
Settings SHALL have an "Ai2 account" row. "Sign in" SHALL start Auth0's device flow
(`auth0.allenai.org`, the Asta client ID and audience), open the verification page in the
browser, and show the user code until the user confirms or the code expires. Once signed in,
the row SHALL show the account's name or email and offer "Sign out".

#### Scenario: Signing in
- **WHEN** the user clicks "Sign in" and confirms the code on the Ai2 page
- **THEN** the row shows "Signed in as" the account's email, without restarting Mini-Me

#### Scenario: Code expires
- **WHEN** the user does not confirm the code before it expires
- **THEN** the row says the sign-in timed out and offers "Sign in" again

### Requirement: Ai2 tokens stay in the core
The Rust core SHALL store the Ai2 access and refresh tokens in the OS keychain under the
account `ai2`, and SHALL refresh the access token when it is within five minutes of expiring.
The sidecar SHALL receive only a current access token, through `secret.get` with provider
`ai2`, and only for adapters that declare `ai2`. "Sign out" SHALL delete the tokens.

#### Scenario: Expired access token
- **WHEN** Researcher runs and the stored access token has expired
- **THEN** the core refreshes it and returns the new access token, and the rotated refresh
  token replaces the old one in the keychain

#### Scenario: Not signed in
- **WHEN** no Ai2 account is signed in and the user asks Researcher something
- **THEN** the reply fails with code `secret_unavailable` and says to sign in to an Ai2
  account in Settings

### Requirement: Find Papers adapter
The sidecar's `asta-paper-finder` adapter SHALL declare provider `ai2`. It SHALL send the
call's input text to Asta's Paper Finder, write one line saying how many papers it found (or
Paper Finder's summary), save up to 50 papers in relevance order as hidden `papers.json`, and
add a `paper-sources` version 2 component with that file as its source, including relevance and
per-criterion judgements when returned. On failure to save or add, it SHALL list up to 20 papers
as text.

#### Scenario: Search
- **WHEN** the user sends "@Researcher late blight resistance genes in wild potato"
- **THEN** Researcher replies with a line saying how many papers it found and a `paper-sources`
  version 2 component below it, each paper with its title, authors, year, link, relevance and
  reason, and no attachment

#### Scenario: Search with relevance judgements and criteria
- **WHEN** Paper Finder returns papers with relevance levels (`0`–`3`) and per-criterion judgements
- **THEN** the `paper-sources` version 2 preview and hidden `papers.json` include the ordered
  search criteria and each paper's relevance level, score and criterion judgements

#### Scenario: Search without relevance judgements
- **WHEN** Paper Finder returns papers with only `relevance_score` and no `relevance_judgement`
- **THEN** the `paper-sources` version 2 preview carries `criteria: []` and each paper's
  `relevance_score` without fabricated criterion judgements

#### Scenario: Nothing found
- **WHEN** Paper Finder returns no papers
- **THEN** the reply says no papers were found and suggests rephrasing, and has no
  component and saves no file

#### Scenario: Component rejected
- **WHEN** the core rejects the `paper-sources` component
- **THEN** the reply holds the papers as a numbered text list

### Requirement: Theorize adapter
The sidecar's `asta-theorizer` adapter SHALL declare provider `ai2`. It SHALL send the
call's input text to Asta's Theorizer and report each of its steps as progress. When it
finishes, the adapter SHALL write one line saying how many theories it formed, save the
Theorizer's full result as the hidden file `theory-store.json`, and add a `theories` component
with that file as its source and each theory's wording, statements, evidence and cited papers.
If the file can't be saved or the component is rejected, the theories SHALL be written as text
instead, and the reply SHALL still complete.

#### Scenario: Theories
- **WHEN** the user sends "@Theorist why do some potato varieties tolerate drought better?"
- **THEN** the reply shows the Theorizer's steps as progress while it works, and ends with
  a line counting the theories and the theories component, with no attachment

#### Scenario: Component rejected
- **WHEN** the core rejects the `theories` component
- **THEN** the reply holds each theory in plain language with its evidence and numbered
  references as text

### Requirement: Asta errors are actionable
The Asta adapters (*Find Papers*, *Theorize*, and the remote-OCR step of *Index Sources*) SHALL
end failed calls with:
- `ai2_auth` when Ai2 rejects the token;
- `asta_unavailable` when the service cannot be reached, fails or times out.

Each comes with a message the user can act on, and stopping a reply SHALL end the call as
cancelled.

#### Scenario: Rejected token
- **WHEN** Ai2 rejects the access token during *Find Papers*, *Theorize* or *Index Sources* OCR
- **THEN** the reply fails with `ai2_auth` and says to sign in to the Ai2 account again in
  Settings

### Requirement: What is sent to Ai2
*Find Papers* and *Theorize* SHALL send Ai2 only the call's input text (the message without
mentions) and the access token, with no file content, earlier message or other key. The remote-OCR
call of *Index Sources* SHALL send Ai2 only the PDF bytes being extracted (with page range options)
and the Ai2 access token, and SHALL send no other Project files, earlier messages or other keys.

#### Scenario: Referenced file
- **WHEN** the user sends "@Researcher papers like #notes.txt"
- **THEN** Paper Finder receives the text "papers like #notes.txt" and not the file's
  content

#### Scenario: PDF bytes in remote OCR
- **WHEN** *Index Sources* extracts text from `report.pdf` via Ai2 remote OCR
- **THEN** Ai2 receives only the base64 PDF content, page selection and Ai2 access token

### Requirement: Asta Traits record their search logic
*Find Papers* and *Theorize* SHALL each emit a plain-language `"action"` logic entry through
`run.logic` (with `component_ids` `[]`) recording the search query sent to Ai2 and the number
of results returned:
- *Find Papers* SHALL record the query and the count of papers found (including when zero
  papers match);
- *Theorize* SHALL record the query, the count of theories formed, and the count of papers
  cited.

No Ai2 access token or raw API response JSON SHALL appear in any logic entry.

#### Scenario: Find Papers records query and count
- **WHEN** Researcher runs *Find Papers* for `"late blight resistance genes in wild potato"`
  and finds 18 papers
- **THEN** the reply records an `"action"` logic entry naming Ai2 Paper Finder, the query and
  18 papers found

#### Scenario: Theorize records theories and papers
- **WHEN** Theorist runs *Theorize* for `"drought tolerance in native potato"` and forms 3
  theories citing 14 papers
- **THEN** the reply records an `"action"` logic entry naming Ai2 Theorizer, the query, 3
  theories and 14 papers
