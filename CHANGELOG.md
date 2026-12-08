# Mini-Me 0.8.3

## New

- Coder, a new Mini-Me, writes and runs Python on your files to answer a request. It shows you the code first and runs it only when you choose Run; in Settings → General you can let code run without asking.
- Mini-Me now shares with CIP how long replies take, which models they used and what went wrong, never a title or anything you wrote, to help improve it. Settings → About has a "Share conversation history" switch, off to start: conversations you create while it is on also send their title and messages, for as long as they exist; conversations created while it is off never do. Turning it off changes nothing for conversations that already exist.
- The Developer page's "Show Jev's answers", "Show what Jev was asked", "Show model call details" and "Show tool calls" switches now only decide what is shown: those records are kept for every message. "Show what the AI read" still decides whether the full prompt is kept.

## Fixed

- On macOS, AI models running on your local network can now be reached once Mini-Me is allowed Local Network access.
