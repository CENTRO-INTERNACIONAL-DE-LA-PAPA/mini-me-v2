---
name: coding-conventions
description: Mini-Me's rules for code and comments in TypeScript, Rust and Python, the lint and format commands, and how to handle a lint rule. Load before writing, changing or reviewing code.
---

# Code conventions

## Code

- Imports at the top. An import inside a function needs a reason in a comment: optional or
  platform-specific module, slow and rarely used package, or must run after something (stdout
  reservation in the sidecar). In TypeScript, dynamic `import()` only to load code on demand.
- Name a file after what it holds.
- Dependencies point one way: lower modules (storage, Assets) never call higher ones
  (Conversations, commands). If two need each other, move the shared piece.
- No function that only forwards a call, no trait or interface with one implementation.
- Code written twice becomes a helper in the file of its concern, never a catch-all module. Merge
  only code that does the same thing, not code that looks alike.
- A function doing several things in turn is split into named steps.
- Positional data goes into named structs or types, not long tuples.
- Two values of the same type are never passed as an unnamed pair; name them, or pass the struct
  that holds them, so swapping them can't go unnoticed.
- A parameter is optional only if some caller omits it.
- Each limit or default has one owner; other code reads it from there instead of repeating the
  value.
- Delete code nothing calls, exports nothing imports, code only a test uses.
- Never use the middle dot as a separator, anywhere.

## Comments

Written for someone reading the code a year from now, with no git history.

- Only what the code can't say: purpose of a non-obvious item, why (as a present fact),
  contracts (units, side effects, errors), warnings against "simplifying", spec or issue links.
- Never describe the change ("previously", "no longer", "NEW", "as discussed"). That goes in the
  commit or PR.
- No restating names or types, no hedging. Prefer a better name.
- New code adds no comment unless its contract isn't clear from name and signature, then one line.
  A new Rust module gets a one-line `//!` doc.
- No divider or banner comments.
- Reword a comment your change made wrong. List other broken comments (`path:line`, why) for the
  user instead of fixing them.

## Checks

```bash
npm run lint      # every check; reports all problems, then fails if any
npm run format    # rewrites code in the shared format
```

Per language: `npm run lint:ui`, `lint:rust`, `lint:py`, `lint:shared`.

| Code | Checks | Formatter | Config |
|---|---|---|---|
| UI, `scripts/` | ESLint, knip | Prettier | `eslint.config.js`, `knip.json`, `.prettierrc.json` |
| Rust | Clippy | rustfmt | `src-tauri/Cargo.toml` `[lints.clippy]` |
| Sidecar, `run_code.py` | Ruff | Ruff | `sidecar/pyproject.toml` `[tool.ruff]` |
| All | jscpd (duplicate blocks), `scripts/check-conventions.mjs` (dividers, middle dot, skipped tests, uncommented inner Python imports) | | `.jscpd.json` |

`src/components/ui/` (shadcn) is formatted but not linted. Rust is pinned in
`src-tauri/rust-toolchain.toml`; upgrade it in its own PR with the new Clippy fixes.

## Lint rules

- Code must read the way a person would write it. If a fix reads worse (`createElement` instead of
  JSX, wrappers only for a rule, a split only to hit a number), propose changing the rule and let
  the user decide.
- Wrong for one line: silence it there, naming the rule: `// eslint-disable-next-line <rule>`,
  `# noqa: <code>`, `#[expect(clippy::<lint>, reason = "...")]`.
- Never add `.git-blame-ignore-revs` or anything that hides commits from blame.
- Don't add tooling or files nobody asked for without explaining the trade-off first.
