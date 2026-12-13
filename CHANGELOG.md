# Mini-Me 0.8.3

## New

- The first time you open Mini-Me, it asks your name and shows whether usage data is shared with CIP, so you can choose before you start. You can change both later in Settings.
- Coder, a new Mini-Me, writes and runs Python on your files to answer a request. It shows you the code first and runs it only when you choose Run; in Settings → General you can let code run without asking. Its results show as tables and figures drawn with matplotlib, and the code it ran is folded under "Show code", after the results. Ask it to change a figure it drew, and it reuses that figure's code and data.
- Mini-Me can share your conversations with CIP, with how their replies performed (time, tokens, errors), to help improve it. Settings → About has a "Share usage data with CIP" switch, on to start. Only conversations you start while it is on are sent; turning it off stops sending anything new. Everything stays saved on your computer either way.
- The Developer page has one "Show debug" switch in place of five. It shows what Jev and each AI model did under every message; those records are now kept for every message, so turning it on also shows earlier ones.
- New documents cite Mini-Me: each comes with a `references.bib` file, and the preview and PDF end with References listing Mini-Me.
- Mini-Mes can show an image file in their reply. Pin it to the Overview, copy it, or open it from its card, and find every image under the new Images tab in Files.
- Add images to a document with Insert image, and save a chart from a reply as an image with "Save to Files" to use it in a document.
- Replies, tables and charts now offer "Show logic" so you can see in plain language which files, searches or defaults a Mini-Me used to reach its answer. When a Mini-Me makes an assumption (such as picking the first Excel sheet or a left join), click "Change" to pre-fill a follow-up message and pick another option.
- Exploratory Data Analysis, Diagnostic Analytics and Predictive Analytics are now available to everyone. They analyse your tables by writing and running Python, as Coder does, and draw their own figures; Predictive Analytics trains and validates predictive models and predicts new rows with uncertainty intervals. Each run shows you its code first, as Coder's do.

## Improved

- Files, tables and charts show which Mini-Me made them the same way everywhere: their icon is in that Mini-Me's colour, in the Outline, in file chips and in the `#` list, and hovering one names it. Files you upload keep a grey icon.
- Attached files show as small cards with their icon, size and type, in the composer and in messages, and a row of them scrolls sideways. Images show a small preview.
- "Show logic" has a brain icon and an arrow, and looks the same under a reply and on a table or chart.
- Inside a Mini-Me's reply, code and the hover on buttons take that Mini-Me's colour instead of grey.
- Avatars have eight new potato bodies and three new glasses (cat-eye, rectangle and square), many bodies, eyes and accessories are redrawn, and part names in the avatar picker start each word with a capital.
- Saving a Trait or a Mini-Me shows a short "Saved" confirmation under the Save button.
- Replies from Mini-Mes that run several Steps now show just their summary. Each Step's tables and charts appear when you select that Step, and the Workflow editor no longer has a "Show its results in the reply" switch.
- Each file in a Project has its own name. Adding a file whose name is taken asks whether to replace it or keep both, and copies get a number, like `data-1.csv`. A missing file shows "(Missing)" wherever it was used; click it to choose a new file.
- Tables saved to Files get tidy names, like `yield_by_variety.csv`.
- With a Custom provider, Mini-Me now gives a local server a few minutes to load its model before giving up, so testing the model, naming Conversations, summaries and drafts no longer fail while it loads.

## Fixed

- On some Linux computers Mini-Me closed right after opening, with "Could not create GBM EGL display". It now opens.
- Back from a Trait you opened in a Mini-Me returns to that Mini-Me, even after duplicating the Trait, and keeps the Mini-Me's unsaved changes.
- Copying a message and pasting it into the composer keeps its @ and # references as pills instead of plain text.
- When other Mini-Mes have replied since a Mini-Me last answered, it now answers your newest message instead of picking up an earlier request.
- On macOS, AI models running on your local network can now be reached once Mini-Me is allowed Local Network access.
- Anthropic models with built-in reasoning now have a higher output token limit so longer replies and Python code runs no longer stop early with an empty answer.
