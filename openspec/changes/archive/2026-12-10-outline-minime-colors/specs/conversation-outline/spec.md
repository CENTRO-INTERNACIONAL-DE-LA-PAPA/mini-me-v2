## ADDED Requirements

### Requirement: Mini-Me attribution on Outline rows
In the Outline panel, Mini-Me-created entries under **Files** and Mini-Me-produced entries under **Tables and charts** SHALL use the producer Mini-Me's `tint` background, `ink` leading mark and count, and include the Mini-Me's name in parentheses in the hover tooltip. **Tables and charts** entries SHALL lead with a table or chart icon. User-uploaded Assets and entries whose Mini-Me is missing SHALL stay neutral.

#### Scenario: User file alongside Mini-Me file and table
- **WHEN** the user uploads `plots.csv` and asks @Linker to join it with `yields.csv`, and Linker attaches `plots_joined.csv` and shows the table "plots joined with yields"
- **THEN** in the Outline, `plots.csv` and `yields.csv` remain neutral under Files, while `plots_joined.csv` under Files and "plots joined with yields" under Tables and charts are tinted with Linker's `tint`, show Linker's `ink` on their leading mark (`#` or table icon) and count, and show "(Linker)" in their hover tooltip

#### Scenario: Mini-Me file referenced from another Conversation
- **WHEN** `plots_joined.csv` was created by Linker in an earlier Conversation and the user references `#plots_joined.csv` in a new Conversation
- **THEN** `plots_joined.csv` under Files in the new Conversation's Outline is tinted with Linker's `tint`

#### Scenario: User file cited by a Mini-Me
- **WHEN** the user uploads `trial_data.csv` and @Profiler mentions `#trial_data.csv` in its reply
- **THEN** `trial_data.csv` under Files in the Outline remains neutral
