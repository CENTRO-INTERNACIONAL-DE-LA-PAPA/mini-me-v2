# Proposal

## Why

Scientists and other users frequently encounter unfamiliar terms, concepts, and technical methods in papers or replies from other Mini-Mes. Mini-Me has no dedicated Mini-Me focused on explaining a term as plainly as possible without jargon while adapting on demand when the user asks for a worked example or step-by-step technical derivation (second half of issue #202).

## What Changes

- Add the built-in *Explain* Trait (`5f0c8a2e-6d1b-4b7e-9a43-2c8e1f0d7a33`, `adapter: "prompt"`, icon `notebook-pen`) and the predefined **Explainer** Mini-Me (`5f0c8a2e-6d1b-4b7e-9a43-2c8e1f0d7b23`) in the `thinking` group, enabled directly with no feature flag.
- Keep explanations 100% on-demand and token-efficient (BYOK-friendly): by default *Explain* gives a concise plain-language explanation without jargon, a brief everyday analogy, and a common misconception; when the user asks for technical depth (e.g., matrix algebra or formulas) or a concrete example, it delivers that requested depth directly with offline LaTeX math and step-by-step detail, using Conversation history, `read_file`, and `read_component` for follow-ups.

### Out of Scope

- **PDF Librarian** (first half of issue #202, tracked separately in PR #324).
- **Custom sidecar adapter or Interactive Component** (not needed: using the existing `prompt` adapter avoids pre-generating unused explanation levels and keeps streaming, tool use, and open-source model support out of the box).
- **In-app PDF citation highlighting** (#319).
- **Changes to the database schema, event protocol, or core–sidecar link protocol.**

### External Services, Credentials, and Cost

- Uses only the user's configured AI model (`ctx.model`), with no new external services, credentials, or extra costs beyond normal LLM usage.

## Capabilities

### New Capabilities
<!-- None; this extends existing Mini-Me and Trait execution capabilities. -->

### Modified Capabilities
- `mini-mes`: Add the built-in *Explain* Trait (`adapter: "prompt"`) and the predefined **Explainer** Mini-Me in the `thinking` group (enabled directly, no feature flag).
- `trait-execution`: Specify the *Explain* Trait behavior (plain-language default, on-demand worked examples and technical/LaTeX step-by-step depth, follow-up refinement, and referenced file/component reading).

## Impact

- **Rust core (`src-tauri/`):** `library/builtin.json` only (1 Trait + 1 Mini-Me; no Rust code, schema, or protocol changes).
- **Python sidecar (`sidecar/`):** no code changes (reuses the existing `prompt` adapter).
- **UI (`src/`):** no code changes (reuses existing streaming Markdown + offline KaTeX LaTeX rendering).
