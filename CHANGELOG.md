# Mini-Me 0.8.3

## New

- Coder, a new Mini-Me, writes and runs Python on your files to answer a request. It shows you the code first and runs it only when you choose Run; in Settings → General you can let code run without asking.
- New documents cite Mini-Me: each comes with a `references.bib` file, and the preview and PDF end with References listing Mini-Me.
- Add images to a document with Insert image, and save a chart from a reply as an image with "Save to Files" to use it in a document.
- Predictive Analytics, with its Model and Predict Traits, now ships behind the Experimental Traits feature flag: it trains and validates predictive models in Python and predicts new rows with uncertainty intervals after you approve the code.

## Improved

- Each file in a Project has its own name. Adding a file whose name is taken asks whether to replace it or keep both, and copies get a number, like `data-1.csv`. A missing file shows "(Missing)" wherever it was used; click it to choose a new file.
- Tables saved to Files get tidy names, like `yield_by_variety.csv`.
- With a Custom provider, Mini-Me now gives a local server a few minutes to load its model before giving up, so testing the model, naming Conversations, summaries and drafts no longer fail while it loads.

## Fixed

- On macOS, AI models running on your local network can now be reached once Mini-Me is allowed Local Network access.
- Anthropic models with built-in reasoning now have a higher output token limit so longer replies and Python code runs no longer stop early with an empty answer.
