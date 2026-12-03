# Mini-Me 0.8.3

## New

- Coder, a new Mini-Me, writes and runs Python on your files to answer a request. It shows you the code first and runs it only when you choose Run; in Settings → General you can let code run without asking.

## Improved

- Each file in a Project has its own name. Adding a file whose name is taken asks whether to replace it or keep both, and copies get a number, like `data-1.csv`. A missing file shows "(Missing)" wherever it was used; click it to choose a new file.
- With a Custom provider, Mini-Me now gives a local server a few minutes to load its model before giving up, so testing the model, naming Conversations, summaries and drafts no longer fail while it loads.

## Fixed

- On macOS, AI models running on your local network can now be reached once Mini-Me is allowed Local Network access.
