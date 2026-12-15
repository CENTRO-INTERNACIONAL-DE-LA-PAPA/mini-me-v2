# How Mini-Me works

A high-level tour of how Mini-Me is put together. The terms (Project, Conversation, Mini-Me,
Trait, Workflow, Step, Interactive Component, Asset) are defined in
[`openspec/config.yaml`](../openspec/config.yaml), and what each part must do is specified in
[`openspec/specs/`](../openspec/specs/).

## Three processes

```
 UI (React)            ⇄   Rust core                ⇄   Python sidecar
 shows what happens        keeps everything             runs Mini-Mes
 and sends what the        durable: Projects, files,    and their Traits;
 user does                 keys, the library            remembers nothing
```

- **The UI** only shows and asks. It never touches files, keys or the sidecar.
- **The Rust core** is the source of truth. It stores every Project, checks every request, holds the
  keys and starts, watches and restarts the sidecar.
- **The sidecar** runs the AI work. It gets everything a run needs from the core, asks the core
  for anything else, and keeps nothing once the run ends.

The two sides never do the same job: the core owns state, the sidecar writes what models read.

## Everything is an event

Every change in a Conversation (a message, a streamed word, a chart, a reaction, an approval) is an
event. The core saves each event before showing it, and never edits one: a change is a new event.
Replaying a Conversation's events rebuilds it exactly, which is how a reopened Conversation looks
as it did.

## Traits and Mini-Mes are data

A **Trait** is one capability: instructions plus the **adapter** (the engine) that runs it. Most
Traits share one adapter that sends their instructions to the model chosen in Settings, so adding
one needs no code. Others have their own adapter: Ai2's paper search and theorizer, CIP Dataverse
search, the data Traits, and the code Traits.

A **Mini-Me** is a set of Traits arranged in a **Workflow**. Most Workflows are a single Step. Larger
ones add approvals, conditions, loops and parallel branches, and end with a short summary of what
the Steps did. Built-in Traits and Mini-Mes ship with the app; users can duplicate and edit them
or make their own.

## Adapters, tools and what a Trait can do

- An **adapter** decides what a Trait always does.
- A **tool** is one action, such as reading a file, saving one, showing a table or handing work to
  another Mini-Me. An adapter calls tools itself, or offers them to its model to choose.
- Every tool goes through the core, so the core's checks always apply.

The **data Traits** never show the model a table's rows: the model picks from a fixed list of
checks, cleanups or charts, and pandas computes the results. The **code Traits** let the model write
Python, which the core runs in a separate folder per run. A guard there blocks the network, other
programs and writes outside that folder. It stops careless code, not hostile code.

## A message, from send to reply

1. **Send.** The user writes a message; the core checks what it references and stores it.
2. **Route.** If the user @-mentions a Mini-Me, it answers. Otherwise Typesafe's Jev picks one;
   when Jev is unsure or can't be reached, Assistant answers. Jev also suggests the file, table and
   tools the message is about. These are hints, never limits.
3. **Run.** The core starts a reply and sends the sidecar the Mini-Me's Workflow, its Traits, the
   model and the message.
4. **Show.** Everything the run produces (text, files, charts, questions) becomes an event that the
   core stores and the UI shows.
5. **End or hand off.** The run finishes, fails or is stopped. A reply may pass part of the request
   to another Mini-Me, which answers next.

A Workflow that reaches an approval pauses. The paused run is saved, survives closing the app, and
continues when the user approves.

## Interactive Components

Rich elements below a reply, such as tables, charts, paper cards, documents and approvals. Each
kind is hand-built in the UI; Traits only send the data. Every component also has a plain-text
version, shown when the app can't draw it. A kind's data shape is versioned, so old replies keep
showing after a kind changes.

## Storage and secrets

- Each Project is a folder holding one database and its files. Nothing a Trait does can reach
  outside that folder.
- Settings and the user profile live outside Projects, in the app's own folder.
- API keys and sign-ins live in the operating system's keychain, never in Projects, logs or events.
  The sidecar asks for a key each time it needs one, and only for its own provider.

## Debugging

The sidecar's log is `sidecar.log`, opened from Settings → Developer, which can also show what Jev
was asked and what each model saw. A Project's database can be opened read-only with `sqlite3` to
see its events and messages.
