# Design

## Context

See `proposal.md` for motivation and scope. Mini-Me's existing `prompt` adapter already streams replies token-by-token, passes Conversation history, offers `read_file` and `read_component` to the model, renders offline KaTeX LaTeX math in the UI, and works across every configured AI provider (OpenAI, Anthropic, Google, OpenRouter, and Custom/open-source models). Per `docs/architecture.md`, adding a prompt-based Trait requires no code changes outside `src-tauri/library/builtin.json`.

## Goals / Non-Goals

**Goals:**
- Provide a BYOK-friendly, 100% on-demand **Explainer** Mini-Me that never wastes output tokens pre-generating unrequested depth levels.
- Default to clear, jargon-free plain language while adapting seamlessly on demand to worked examples or step-by-step technical/LaTeX derivations and multi-turn follow-ups.
- Keep UUIDs, colors, and avatar parts non-colliding with both `dev` and PR #324 (`feat/pdf-librarian`).

**Non-Goals:**
- Adding a dedicated Python adapter or custom Interactive Component.
- Gating Explainer behind a feature flag (user confirmed direct availability).
- Changing the database schema, event protocol, or sidecar link protocol.

## Process Ownership

| Responsibility | Owner | Location |
|---|---|---|
| Built-in *Explain* Trait (`5f0c8a2e-6d1b-4b7e-9a43-2c8e1f0d7a33`) and **Explainer** Mini-Me (`5f0c8a2e-6d1b-4b7e-9a43-2c8e1f0d7b23`) | Rust core | `src-tauri/library/builtin.json` |
| Execution, streaming, Conversation history, and `read_file`/`read_component` tool loop | Python sidecar (existing `prompt` adapter) | `sidecar/src/mini_me_sidecar/adapters/prompt.py` (unchanged) |
| Reply display and offline KaTeX LaTeX math rendering | React UI (existing) | `src/components/chat/Markdown.tsx` (unchanged) |

## Dependencies

No new dependencies in Rust, Python, or TypeScript.

## Decisions

### 1. On-demand `prompt` adapter instead of a multi-tab structured card
- **Decision (user-confirmed — Option A):** Use the built-in `prompt` adapter so Mini-Me only generates the exact depth level the user asks for in each turn, avoiding the ~3x output-token overhead of pre-generating `plain`, `example`, and `technical` tabs for every question under Mini-Me's bring-your-own-key model.
- **Instructions design:** Instruct *Explain* to:
  - match the user's language and requested depth without spending words on unrequested levels;
  - default to jargon-free plain language + a brief everyday analogy + one line on a common misconception;
  - switch directly to step-by-step derivations with LaTeX math when asked for technical/algebraic depth, or a concrete worked example when asked for an example;
  - read referenced files/components (`read_file`, `read_component`) and use Conversation history to deepen a specific step on follow-up without repeating what was already covered;
  - ask in one sentence what to explain if no term/concept is provided, and never invent numbers, references, or results.

### 2. Built-in library identity (non-colliding with PR #324)
- **Trait *Explain*:** `id: "5f0c8a2e-6d1b-4b7e-9a43-2c8e1f0d7a33"`, `adapter: "prompt"`, `icon: "notebook-pen"`, `color: "oklch(0.82 0.11 160)"`, no `feature_flag`.
- **Mini-Me **Explainer**:** `id: "5f0c8a2e-6d1b-4b7e-9a43-2c8e1f0d7b23"`, `group: "thinking"`, `colors: { "tint": "#E2F2E8", "solid": "#4E9A74", "ink": "#2A6949" }` (contrast 5.67:1 on tint, 6.54:1 on white; distinct from all existing Mini-Mes), `avatar: { "base": "amarilla", "eyes": "happy", "mouth": "smile", "accessory": "beret" }`, single-Step Workflow `{ "steps": [{ "id": "explain", "trait": "5f0c8a2e-6d1b-4b7e-9a43-2c8e1f0d7a33" }] }`, no `feature_flag`.

### 3. Testing strategy (`.claude/skills/testing/SKILL.md`)
- No new test is needed: `testing` explicitly excludes built-in library content and happy paths verified in the app, and existing `src-tauri/src/library.rs` consistency tests automatically check `builtin.json` (unique IDs, valid group, valid Workflow, non-placeholder Trait).

## Risks / Trade-offs

- **Merge overlap with PR #324 on `builtin.json`:** Both branches append to `traits` and `mini_mes` in `builtin.json`.
  → *Mitigation:* Non-overlapping UUIDs (`...7a33`, `...7b23`), distinct colors, and unused avatar parts keep any merge trivial.
