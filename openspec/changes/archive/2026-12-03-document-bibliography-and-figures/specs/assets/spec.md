## MODIFIED Requirements

### Requirement: Which names are generated
The generated file name format SHALL apply to files Mini-Mes save, hidden files, pasted images
without a clipboard name, new documents, references files, exported PDFs, and tables and charts
saved to Files. Files the user brings, pasted images with a clipboard name and Dataverse
downloads SHALL keep their names.

#### Scenario: An uploaded file
- **WHEN** the user uploads `Field Trial 2025.xlsx`
- **THEN** it is stored as `Field Trial 2025.xlsx`
