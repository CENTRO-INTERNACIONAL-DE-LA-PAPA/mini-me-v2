## ADDED Requirements

### Requirement: Mini-Me-produced file chips carry their maker's tint
In the composer, its `#` picker, and messages, chips referencing or attaching an Asset created by a Mini-Me SHALL use that Mini-Me's `tint` background, `edge` outline, and `ink` leading `#`, keeping them distinct from borderless `@Mini-Me` pills. Chips for user-uploaded Assets or Assets whose Mini-Me is missing SHALL stay white and neutral.

#### Scenario: Referencing a Mini-Me file in the composer
- **WHEN** the user picks `#trial_data_clusters.csv` (created by Exploratory Data Analysis) in the composer
- **THEN** the chip in the `#` picker, composer, and sent message renders with Exploratory Data Analysis's `tint` fill, `edge` outline, and `ink` `#` sign

#### Scenario: Referencing a user-uploaded file in the composer
- **WHEN** the user picks `#trial_data.csv` (uploaded by the user) in the composer
- **THEN** the chip stays white with a neutral outline
