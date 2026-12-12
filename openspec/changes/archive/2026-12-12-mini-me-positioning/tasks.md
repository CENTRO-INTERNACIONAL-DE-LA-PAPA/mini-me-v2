# Tasks

## 1. Prompts

- [x] 1.1 Replace `RESEARCH_CONTEXT` with `USER_CONTEXT` in `adapters/model_chat.py` and reword its comment (design decision 1). Verify with `cd sidecar && uv run pytest`.
- [x] 1.2 Reword the instructions of *Summarize*, *Assist*, *Scout*, *Run Python*, *Model*, *Predict*, *Validate Data*, *Clean Data*, *Join Data* and *Plot* in `builtin.json` (decision 2). Verify with `cd src-tauri && cargo test` and a search finding no "researcher" or "scientists" in Trait instructions outside the research-specific Traits.

## 2. Texts

- [x] 2.1 Update the About paragraph, the `Cargo.toml` description, and `openspec/config.yaml`'s context and glossary (decision 3). Verify with `npx tsc --noEmit`.
- [x] 2.2 Check in the app: Settings → About shows the new paragraph; "@Assistant what can you help me with?" answers without calling itself a research assistant for CIP; "@Scribe summarize #notes.txt" still summarizes as before.

## Workflow follow-up

- No CHANGELOG line: the About paragraph is the only change users see.
- Archive the change, syncing its deltas into `openspec/specs/`.
- Open the pull request into `dev`, closing #300.
