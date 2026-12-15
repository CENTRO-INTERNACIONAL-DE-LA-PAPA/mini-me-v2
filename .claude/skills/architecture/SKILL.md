---
name: architecture
description: What Mini-Me's UI, Rust core and Python sidecar each own, the rules that hold across them, and where each feature's code lives in all three. Load before any code change or plan, and when looking for where something is.
---

# Architecture

Terms (Project, Conversation, Mini-Me, Trait, Adapter, Tool, Workflow, Step, Text Component,
Interactive Component, Asset) follow the glossary in `openspec/config.yaml`; never "agent" for a
user-facing concept. Specs: `openspec/specs/<capability>/spec.md`.

| Process | Folder | Owns |
|---|---|---|
| UI (React, Tauri webview) | `src/` | showing events, sending commands; never touches files, keys or the sidecar |
| Rust core | `src-tauri/src/` | everything durable: `project.sqlite`, events, Assets, secrets, the library, routing, paused runs |
| Python sidecar | `sidecar/src/mini_me_sidecar/` | running Workflows and Traits; no durable state |

UI to core: `src/api.ts` calls `src-tauri/src/ipc/<feature>.rs`. Core to sidecar: JSON lines on
stdin/stdout.

## Rules

- **Core and sidecar never do the same job.** If both format, validate or decide the same thing,
  pick one owner. Default: the core owns state and sends data; the sidecar writes every text a
  model reads. Check for overlap before coding a change that touches both; raise it with a
  single-owner proposal.
- **The sidecar reaches the core only through `ctx`** (`context.py`), and gets everything a run
  needs in `run.start`. It keeps no library of its own.
- **LangGraph stays inside `sidecar/.../workflow/`.** Its types never reach the protocol or the UI.
- **Dependencies point one way:** storage and Assets never call Conversations or commands.
- **Jev recommends, never decides.** Its answers are hints to the answering model. Models get every
  tool; a hint never removes an option.
- **Backward compatibility.** Other people have Projects and library files. Schema changes add a
  migration (`projects/db.rs`), events are never edited, component kinds add versions, protocol
  changes bump the version on both sides, library IDs stay stable. Anything else is a breaking
  change.
- **Confinement:** every Project path goes through `ProjectPaths::resolve` (`projects/paths.rs`).
  No file path is ever sent to the sidecar.
- **Secrets** stay in the OS keychain (`accounts/secrets.rs`); the sidecar asks per call with
  `secret.get`, only for providers its adapter declares. Never in Projects, logs or events.
- **Costs:** tell the user before any action with extra cost beyond normal model use; wait for a
  yes.
- **Model-written code** runs only through the core's code-run contract (`code_runs/`), never in the
  sidecar.

## Where each feature lives

| Feature | UI (`src/`) | Core (`src-tauri/src/`) | Sidecar (`sidecar/src/mini_me_sidecar/`) |
|---|---|---|---|
| Events | `protocol/` | `protocol.rs`, `projects/store/` | |
| Projects, Assets | `components/files/` | `projects.rs`, `projects/` | `tools/files.py`, `tools/reading.py` |
| Conversations, replies | `components/chat/` | `conversations/` | `runs.py` |
| Runs, pauses, hand-offs | `components/chat/WorkflowProgress.tsx` | `sidecar/runs.rs`, `sidecar/runs/` | `runs.py`, `workflow/`, `tools/hand_offs.py` |
| Routing (Jev) | | `sidecar/routing.rs`, `sidecar/runs/asks.rs` | `routing.py` |
| Library, Traits, Mini-Mes | `components/library/`, `components/workflow/` | `library.rs`, `library/`, `../library/builtin.json` | `adapters/` |
| Interactive Components | `components/interactive/` | `conversations/components.rs` | `tools/components.py`, `tools/tables.py`, `tools/images.py` |
| Documents | `components/documents/` | `documents/` | `tools/documents.py`, `documents.py` |
| Code runs | `interactive/code-run.tsx` | `code_runs/`, `sidecar/runs/code.rs`, `../runner/run_code.py` | `adapters/code.py` |
| Overview, summaries | `components/overview/` | `projects/overview.rs` | `summary.py` |
| Settings, accounts, keys | `components/settings/` | `accounts/`, `ipc/settings.rs` | `adapters/providers.py` |
| Feature flags | `hooks/useFeatureFlags.ts` | `app/features.rs` | `ctx.feature_on` |
| Debug records | `chat/JevDebugBlock.tsx`, `chat/ReplyDebugBlock.tsx` | `projects/store/debug_records.rs` | `debug.py` |
| Usage data | `hooks/useUsageSharing.ts` | `accounts/telemetry_*.rs`, `conversations/outbox.rs` | |

## Debugging

- `sidecar.log` in the app's log folder (macOS `~/Library/Logs/org.cipotato.mini-me/`, Windows
  `%LOCALAPPDATA%\org.cipotato.mini-me\logs\`). `MINI_ME_LOG_FRAMES=1` logs every frame, secrets
  redacted. Adapters log with a prefix (`[asta]`, `[prompt]`), never values.
- `sqlite3 -readonly <Project>/project.sqlite`: `events`, `messages`, `message_steps`, `paused_runs`,
  `debug_records`.
- Canary's data is in `Documents/Mini-Me Data (Canary)`.
