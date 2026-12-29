# Mini-Me 0.8.4

## New

- Project files now keep a version history: replacing a file, editing it in another application, exporting a PDF again, or closing an edited document records a version without losing earlier content. Click a file's version badge in Files, pick Versions from its "…" menu, or click Versions in an open document to open, name, restore or delete earlier versions; replies that read an older version of a file show "(Earlier version)" and link straight to it, and you can adjust when Mini-Me asks to clean up older versions in Settings → General.
- Mini-Me replies and opened Step outputs now render LaTeX math offline, without mistaking prices like "$5 and $10" for math.
- Files has a Scripts tab for code files such as `.py`, `.R` and `.sql`, whether you uploaded them or a Mini-Me saved them, and you can save the code of any run to Files from its "…" menu in "Show code".
- Draft report and Start blank have a template menu: pick IEEE paper to write in the IEEE two-column layout, offline.
- Explainer is a new built-in Mini-Me under Thinking that explains unfamiliar terms in plain language by default, and goes deeper with worked examples or step-by-step technical derivations when you ask.

## Improved

- The Workflow editor lists Traits by name, A to Z, so "Trait 2" comes before "Trait 10".
- In Settings › Models & keys, pick the AI model from the provider's list instead of typing its ID; for Custom, the server's models are suggested as you type.
- Papers found by Researcher now show each paper's relevance and the search criteria it meets, with controls to sort by relevance, year or title and filter by relevance or criteria.

## Fixed

- Usage data shared with CIP now includes how many tokens replies from OpenRouter and Custom models used.
