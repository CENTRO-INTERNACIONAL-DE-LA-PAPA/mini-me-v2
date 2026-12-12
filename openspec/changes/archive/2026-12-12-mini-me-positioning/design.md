# Design

## Context

The prompt adapter (`adapters/model_chat.py`) puts `RESEARCH_CONTEXT` into the system prompt of
every prompt-based Trait, before the Trait's instructions. Built-in Traits' instructions live in
`src-tauri/library/builtin.json`, owned by the Rust core and sent to the sidecar in `run.start`.

## Goals / Non-Goals

**Goals:**
- No prompt or built-in instruction assumes the user is a scientist or works at CIP.

**Non-Goals:**
- Telling the model the user's actual role or field (a later onboarding, #90).

## Decisions

### 1. The system prompt's context
`RESEARCH_CONTEXT` becomes `USER_CONTEXT`: "You work for the person using Mini-Me, who built
this Mini-Me to work the way they do. Their work can be in any field: when a request belongs to
a specialised one, such as agriculture or plant health, answer with that field's expertise."
Its comment keeps its first sentence (why the context exists) and drops the one about getting
past safety filters, which described the CIP text.

### 2. Trait instructions
"for a researcher" becomes "for the user", and "a researcher's request" becomes "the user's
request". *Assist* opens "You are a general assistant." with the rest unchanged.

### 3. Texts outside the prompts
- About: "Mini-Me is a local-first desktop app for building Mini-Mes: small versions of yourself
  that work the way you do. Instead of asking you to adopt a new way of working, it lets you
  build Mini-Mes around yours, from your first ideas to your finished results."
- `Cargo.toml`: "Local-first desktop app for building Mini-Mes: small versions of yourself that
  work the way you do".
- `openspec/config.yaml`: the context opens "Mini-Me is a local-first desktop app, made at the
  International Potato Center (CIP), for building Mini-Mes: small versions of the user that work
  the way they do, in any field." The glossary's Mini-Me is "a user-buildable mini version of
  the user".

## Risks / Trade-offs

- [Without the agricultural hint, a provider may decline more plant-pathogen requests] → The
  user's request still names its field; the context invites answering with that field's
  expertise.
