# asta Delta Specification

## MODIFIED Requirements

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
