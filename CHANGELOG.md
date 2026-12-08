# Mini-Me 0.8.3

## New

- Coder, a new Mini-Me, writes and runs Python on your files to answer a request. It shows you the code first and runs it only when you choose Run; in Settings → General you can let code run without asking. Its results show as tables and figures drawn with matplotlib, and the code it ran is folded under "Show code", after the results. Ask it to change a figure it drew, and it reuses that figure's code and data.
- Mini-Me now shares with CIP how long replies take, which models they used and what went wrong, never a title or anything you wrote, to help improve it. Settings → About has a "Share conversation history" switch, off to start: conversations you create while it is on also send their title and messages, for as long as they exist; conversations created while it is off never do. Turning it off changes nothing for conversations that already exist.
- The Developer page's "Show Jev's answers", "Show what Jev was asked", "Show model call details" and "Show tool calls" switches now only decide what is shown: those records are kept for every message. "Show what the AI read" still decides whether the full prompt is kept.
- New documents cite Mini-Me: each comes with a `references.bib` file, and the preview and PDF end with References listing Mini-Me.
- Mini-Mes can show an image file in their reply. Pin it to the Overview, copy it, or open it from its card, and find every image under the new Images tab in Files.
- Add images to a document with Insert image, and save a chart from a reply as an image with "Save to Files" to use it in a document.

## Improved

- Each file in a Project has its own name. Adding a file whose name is taken asks whether to replace it or keep both, and copies get a number, like `data-1.csv`. A missing file shows "(Missing)" wherever it was used; click it to choose a new file.
- Tables saved to Files get tidy names, like `yield_by_variety.csv`.
- With a Custom provider, Mini-Me now gives a local server a few minutes to load its model before giving up, so testing the model, naming Conversations, summaries and drafts no longer fail while it loads.

## Fixed

- When other Mini-Mes have replied since a Mini-Me last answered, it now answers your newest message instead of picking up an earlier request.
- On macOS, AI models running on your local network can now be reached once Mini-Me is allowed Local Network access.
