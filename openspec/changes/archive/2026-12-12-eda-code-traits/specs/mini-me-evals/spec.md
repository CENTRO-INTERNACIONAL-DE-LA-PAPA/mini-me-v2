# Spec Delta

## ADDED Requirements

### Requirement: Variants are feature flags over the built-in Mini-Mes
An evaluation variant SHALL be a name and a list of feature flag IDs. Every variant SHALL run the
Exploratory Data Analysis and Diagnostic Analytics Mini-Mes and their Traits as `builtin.json`
defines them at the time of the run, and the stand-in SHALL answer `features.active` with the
variant's flags. The evaluation SHALL list the `code` variant, with no flags.

#### Scenario: A variant's flags reach the sidecar
- **WHEN** a variant lists `data-personas` and a Trait asks whether `data-personas` is on
- **THEN** the stand-in answers `{ "features": ["data-personas"] }`

#### Scenario: Instructions edited
- **WHEN** a developer edits *Find Drivers*' instructions in `builtin.json` and runs the
  evaluation
- **THEN** every variant's *Find Drivers* Step uses the edited instructions

### Requirement: Running an evaluation changes nothing in the app
Running an evaluation SHALL NOT change `builtin.json`, the user's library, the Mini-Me Data
folder or the app's settings, including which feature flags are on.

#### Scenario: Library unchanged
- **WHEN** an evaluation finishes
- **THEN** `builtin.json` and the user's `library.json` are unchanged, and the app lists no new
  Mini-Me or Trait

## MODIFIED Requirements

### Requirement: A run drives the sidecar without the Rust core
An evaluation SHALL run each case through the sidecar's own Workflow and Trait code, with a
stand-in for the Rust core answering the sidecar's requests on the link: `secret.get`,
`asset.read`, `asset.write`, `component.add`, `component.read`, `conversation.history`,
`conversation.results`, `features.active` and `code.run`. A request it does not support SHALL be
answered with an error, and the case recorded as failed with that request's method.

#### Scenario: A data Trait reads its table
- **WHEN** a case references `#field-trial.csv` and the *Profile Data* Step asks for the
  table with `asset.read`
- **THEN** the stand-in answers with the bytes of the case's copy of `field-trial.csv`

#### Scenario: Unsupported request
- **WHEN** a Step sends `dataverse.search`
- **THEN** the stand-in answers with an error, and the report marks the case failed, naming
  `dataverse.search`

## REMOVED Requirements

### Requirement: Four variants answer the same cases
**Reason**: Variants are now lists of feature flags over the app's own Mini-Mes; the fixed variant's Traits no longer exist.
**Migration**: See "Variants are feature flags over the built-in Mini-Mes".

### Requirement: The fixed variant follows the built-in library
**Reason**: Every variant now follows the built-in library.
**Migration**: See "Variants are feature flags over the built-in Mini-Mes".

### Requirement: Evaluation variants stay out of the app
**Reason**: Variant behaviour now lives in the app behind feature flags.
**Migration**: See "Running an evaluation changes nothing in the app".
