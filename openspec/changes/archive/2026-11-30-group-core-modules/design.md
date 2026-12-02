# Design

## Context

See proposal.md - Why. `lib.rs` declares 32 private modules (`mod ai2; … mod user_profile;`);
modules reach each other as `crate::<module>`. Four modules load files with `include_str!`
relative to themselves (`link.rs`, `protocol.rs`, `library.rs`, `store.rs`). The source has
no folders yet.

## Goals / Non-Goals

**Goals:**
- Each folder holds one concept, and a module's path says where it lives.
- `git log --follow` keeps each file's history.

**Non-Goals:**
- Changing what any module contains, its visibility beyond what the move needs, or its name.
- Re-exporting from the crate root to keep old paths working.

## Decisions

**Parent module per folder.** Each folder `x/` has a parent file `x.rs` next to it, the same
style the `runs/` split will use, not `x/mod.rs`. Where a module already has the folder's name
(`projects`, `conversations`, `documents`, `library`, `sidecar`), that module is the parent: it
keeps its code and gains the `pub mod` lines of the others, so its own items keep their path
(`crate::projects::open`, `crate::sidecar::Sidecar`). `accounts.rs` and `app.rs` are new and
hold only `pub mod` lines. Alternative: `x/mod.rs` everywhere; rejected because a module named
like its folder would become `crate::projects::projects`.

**Folder names follow the existing module names**, plural where the module is
(`projects/`, `conversations/`), so the parent rule above applies without renames.

**Imports name the full path** (`use crate::projects::store::Project`). Nothing is re-exported
from parents or the crate root, so an import shows which folder an item lives in.

**Visibility.** Modules declared `pub mod` in their parent stay as private to the crate as
today, since the parents themselves are private (`mod projects;` in `lib.rs`). Items need no
new `pub(crate)`.

**Moves.** Each file moves with `git mv`, in one commit separate from the import edits, so
the move commit is pure renames and history follows it.

**`include_str!` paths** gain one `../` per folder level.

## Risks / Trade-offs

- [A large diff touching most files] → It is mechanical: renames, `use` lines, `mod` lines;
  `cargo test` and `cargo build` catch any path left behind. Reviewing the move commit and the
  import commit separately keeps each readable.
- [Open branches conflict] → No other branch is open; the `runs.rs` split starts after this
  merges.
- [Two small folders (`library/`, `app/`)] → Accepted as chosen; they give later modules of
  those concepts a place.

## Migration Plan

Code only; no data or protocol change. Rollback is reverting the merge.
