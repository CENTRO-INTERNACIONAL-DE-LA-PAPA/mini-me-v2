# Mini-Me 0.8.3

## New

- Coder, a new Mini-Me, writes and runs Python on your files to answer a request. It shows you the code first and runs it only when you choose Run; in Settings → General you can let code run without asking. Its results show as tables and figures drawn with matplotlib, and the code it ran is folded under "Show code", after the results. Ask it to change a figure it drew, and it reuses that figure's code and data.
- New documents cite Mini-Me: each comes with a `references.bib` file, and the preview and PDF end with References listing Mini-Me.
- Mini-Mes can show an image file in their reply. Pin it to the Overview, copy it, or open it from its card, and find every image under the new Images tab in Files.
- Add images to a document with Insert image, and save a chart from a reply as an image with "Save to Files" to use it in a document.
- Replies, tables and charts now offer "Show logic" so you can see in plain language which files, searches or defaults a Mini-Me used to reach its answer. When a Mini-Me makes an assumption (such as picking the first Excel sheet, a left join or the largest reference group), click "Change" to pre-fill a follow-up message and pick another option.
- Predictive Analytics, with its Model and Predict Traits, now ships behind the Experimental Traits feature flag: it trains and validates predictive models in Python and predicts new rows with uncertainty intervals after you approve the code.

## Improved

- In a Conversation's Outline, files, tables and charts created by a Mini-Me are now tinted with that Mini-Me's colour, with a table or chart icon and its name on hover. File `#` chips and attachments created by a Mini-Me carry the same tint in the composer and messages, while files you upload stay neutral.
- Saving a Trait or a Mini-Me shows a short "Saved" confirmation under the Save button.
- Replies from Mini-Mes that run several Steps now show just their summary. Each Step's tables and charts appear when you select that Step, and the Workflow editor no longer has a "Show its results in the reply" switch.
- Each file in a Project has its own name. Adding a file whose name is taken asks whether to replace it or keep both, and copies get a number, like `data-1.csv`. A missing file shows "(Missing)" wherever it was used; click it to choose a new file.
- Tables saved to Files get tidy names, like `yield_by_variety.csv`.
- With a Custom provider, Mini-Me now gives a local server a few minutes to load its model before giving up, so testing the model, naming Conversations, summaries and drafts no longer fail while it loads.

## Fixed

- Back from a Trait you opened in a Mini-Me returns to that Mini-Me, even after duplicating the Trait, and keeps the Mini-Me's unsaved changes.
- Copying a message and pasting it into the composer keeps its @ and # references as pills instead of plain text.
- When other Mini-Mes have replied since a Mini-Me last answered, it now answers your newest message instead of picking up an earlier request.
- On macOS, AI models running on your local network can now be reached once Mini-Me is allowed Local Network access.
- Anthropic models with built-in reasoning now have a higher output token limit so longer replies and Python code runs no longer stop early with an empty answer.
