# Using Mini-Me

How to set Mini-Me up, ask Mini-Mes for help and what to expect from them. Where your work is
stored and which services Mini-Me talks to is described in the README's
[How it works](../README.md#how-it-works).

## Setting up

You bring your own API key, and every AI call goes straight from your computer to the
provider you choose, billed to your account there. Typesafe is billed to your Typesafe
account the same way; Asta's documentation lists no charges for Paper Finder or the
Theorizer. Mini-Me always asks before an action that would cost extra.

1. Open **Settings** with the gear at the bottom of the sidebar.
2. On **Models & keys**, click **Add key** next to your provider (OpenAI, Anthropic, Google,
   OpenRouter or Custom), paste the key and click **Save**. The row then shows **Connected**; the
   key is never shown again. Use **Edit** to replace or remove it.
3. Under **AI model**, choose the provider and type the model ID exactly as the provider
   lists it, then click **Save**.

   To use your own server, such as LM Studio, Ollama or vLLM, choose **Custom**. Under
   **Custom endpoint**, choose the API it speaks and type its address, for example
   `http://localhost:1234/v1` for an OpenAI-compatible server or `http://localhost:8080` for
   an Anthropic-compatible one (without `/v1`). Add a Custom key only if your server asks for
   one. Your messages and files go to that server, so use one you trust; Settings warns you
   when the address is on another computer and does not use `https`.
4. On **Accounts**, under **Choosing a Mini-Me**, add your [Typesafe](https://typesafe.ai)
   key the same way. Without it, Mini-Me cannot choose for you and you mention a Mini-Me
   yourself.
5. Under **Ai2**, click **Sign in** and confirm the code shown in Mini-Me on the Ai2 page
   that opens in your browser. The row then reads **Signed in as** your email; the sign-in
   is renewed automatically, and **Sign out** removes it. Researcher and Theorist need it.

## A Project's Overview

Opening a Project shows its **Overview**: when it was last active, how many Conversations it
has, a summary, a featured output and the latest outputs. **Update summary** asks the AI
model chosen in Settings for a short summary of what the Project has found and what is still
open. It sends the text of the Project's messages, newest Conversations first, to that
model's provider, never file contents, and only when you click it; the summary then stays
until you update it again. To feature a chart or table, click the pin in its header in a
reply; the Overview shows it large, and the pin or the × on the Overview removes it. Latest
outputs lists the tables, charts, papers, theories and files Mini-Mes made, six at first
and all with **Show all**; a card opens the reply it came from.

## Asking a Mini-Me

Type `@` in the message box to pick a Mini-Me; the one you mention first answers. Mini-Me
comes with predefined Mini-Mes, and typing `@` lists them under Thinking, Literature and
Data, each with a short description. Keep typing to narrow the list by name, move through
it with the arrow keys, and press Enter or Tab to pick one. A picked Mini-Me shows in its
colour in the message box and acts as one block: the arrow keys step over it, and Backspace
removes it whole. Most Mini-Mes use the AI model chosen in Settings, so they need
an API key and a model. Those built on Asta, Researcher and Theorist, need an Ai2 account
instead.

When you don't mention a Mini-Me, Typesafe's Jev chooses the most suitable one. If Jev isn't
confident enough (see **Confidence threshold** in Settings, 0.5 by default) or can't be
reached, Assistant answers; mention a Mini-Me with `@` to choose one yourself. Jev also
decides whether the Mini-Me reacts to your message with an emoji.

## Formatting

Mini-Mes' replies are formatted: bold and italic text, headings, lists, quotes, code and
tables. Links open in your browser. HTML in a reply is shown as text, and images are shown
as links, so a reply never loads anything from the internet by itself. Your own messages
are shown exactly as you typed them.

## Files

Reference a file with `#` or attach it to a message. Mini-Mes read text files, and the data
Mini-Mes read CSV, TSV and Excel (`.xlsx`) tables; PDFs and images are not read yet. A
document (`.qmd`) opens in Mini-Me's document view rather than another app.

Each file has a **…** menu, in Files and in the Overview's outputs, to **Open** it, **Show in
folder**, **Duplicate** it ("<name> copy"), view its **Versions**, **Rename** it (the extension
stays) or **Delete** it, which asks first and removes it and its versions from the Project's folder.
Messages that mentioned a deleted file show "(Deleted)" after its name.

Every file keeps its **Original** and earlier versions whenever it is replaced, edited outside
Mini-Me, exported again as PDF, or closed after editing in the document view. Click a file's
version badge in Files, pick **Versions** from its **…** menu, or click **Versions** in an open
document to open a read-only copy of an earlier version, name it, restore it (adding a new version)
or delete older versions; the Original is always kept, and you can change when Mini-Me asks to
clean up older versions in **Settings → General → Files**. Replies and tables or charts that read
a file before it changed show "(Earlier version)" and open its Versions sheet at that version.

## Conversations and Projects

A new Conversation is named after your first message, with the AI model chosen in Settings, while
the reply is still being written. It is named once, a name you set yourself is never replaced, and
without a model or key it keeps its default name.

Each Conversation has a **…** menu, in its sidebar row and in its header, to **Rename** it or
**Delete** it, which asks first and removes its messages; files its replies saved stay in Files. The
open Project has a **…** menu on its name in the sidebar to **Rename** it or **Delete** it, which
warns that its Conversations and files are removed for good. A Project's name is kept inside the
Project, so renaming never moves its folder; new Projects are folders named by an ID.

## Documents

A **document** is a report you edit in Mini-Me and keep in the Project's Files, as a Quarto
(`.qmd`) file that Quarto, RStudio and other editors also open. Editing documents needs
[Quarto](https://quarto.org/docs/download/) version 1.10 or later on your computer: Mini-Me
finds it by itself when it starts, and if it is somewhere unusual, set where it is in
**Settings → General → Documents**. If you install Quarto while Mini-Me is running, click
**Check again** there or in the notice a document shows. Without Quarto, Mini-Me shows how to get
it and does not create, open, edit or export documents; they stay in Files as files. To start
one, pick **Report** next to Outline in a Conversation:

- **Draft from this conversation** creates a document titled after the Conversation and opens
  it while Scribe writes a report from the Conversation's messages, which appears in the
  source as it is written. **Stop** keeps what was written so far. Drafting sends the
  Conversation's messages, never file contents, to the provider of the AI model chosen in
  Settings, and adds nothing to the Conversation.
- **Start blank** creates an empty document, with your name as author when you have set it.
- **Open from Files** lists the Project's documents, most recently edited first.

Documents also open from Files and from the card below a reply in which Assistant or Scribe
wrote one; ask them for a report or a document.

The document view shows the document's Quarto source beside a preview of its pages. Edit the
source as text, including
the title and author in its header; the buttons add bold, italic, headings, quotes and lists,
and changes are saved as you type. The preview shows the pages exactly as **Export PDF** will
make them, rendered by Quarto, which takes a few seconds; click **Render** to update it after
editing. Files in the Project that the document names, such as figures, are included. For safety,
Mini-Me does not render a document that includes other files (`{{< include >}}`, `{{< embed >}}`),
reads environment variables (`{{< env >}}`), refers to a file outside its own folder with `../`, or
sets `filters`, `shortcodes`, `template` or the `include-` header keys; it says which.
**Export PDF** saves a PDF of the document next to it in Files and offers to open it; both are
made on your computer, and code in the document is shown, never run.

### Comments and suggestions

Select text in the source and click the comment button by the formatting buttons to start a
thread on it. **Comments** shows the document's threads beside it, under **Open** and
**Resolved**, numbered in the order their passages appear; in the source, each passage is
underlined and followed by its number, and clicking either opens the thread. Threads follow
their passages as you edit. One whose passage can no longer be found, for example after the
file was changed in another editor, is listed under **Detached**. Comments are kept in the
Project, not in the `.qmd` file.

Every comment gets a reply, as a message in a Conversation does: from the Mini-Me you
@-mention, or else the one Mini-Me picks, or else Assistant. The Mini-Me answers in the thread
with the passage, the document's name and the thread's earlier comments, and can hand the
comment to another Mini-Me as it would in a Conversation.

**Resolve** moves a thread to Resolved and **Reopen** brings it back. **Delete** removes the
thread and its comments.

### Suggestions

A Mini-Me asked to change a document, in a comment or in a Conversation ("@Scribe tighten the
methods in #Trial report"), suggests its changes; the document itself is unchanged until you
accept them. In the source, each suggested passage is struck through with the new text after
it, in the Mini-Me's colour. Click either to see:

- **Accept**: puts the suggestion in the document. If you have edited the passage since, your
  edits are kept and combined with the suggestion; when both changed the same words, nothing is
  applied, and you can discard it or ask again.
- **Discard**: leaves the document as it is.

A new suggestion on a passage that already has one replaces it. A suggestion whose passage can
no longer be found is listed above the source and can only be discarded. A reply in a
Conversation that suggested changes shows a card for the document; **Open** shows it with its
suggestions.

## Follow-ups

When a message follows up on earlier ones ("make it shorter", "what about the second
point?"), the Mini-Me also sees the Conversation's earlier messages, including other
Mini-Mes' replies. Files from earlier messages are known by name only, so reference a file
again to have it read.

## Interactive Components

Cards, theories, tables, charts and similar rich results are **Interactive Components**,
shown below a reply's text. You can sort a table, hover over a chart to see exact values,
hide a series or switch the chart to another type.

Mini-Mes that read the Conversation, such as Assistant, can refer to them in a follow-up
("@Assistant summarize the third paper"). Researcher and Theorist only search, so ask them
for new papers or theories, not about earlier results.

## Data Mini-Mes

Profiler, Validator, Curator, Linker and Plotter work on your tables on your computer.
pandas and pointblank compute every number, check and chart; the AI model only chooses what
to run. Cleaned and joined tables are saved as new files, and every file keeps its Original and
earlier versions in Versions.
Without a `#`, they use the file your message seems to mean, also when it points to a table or
chart made from that file ("@Plotter make that chart a bar chart"), and the reply names the
file it used.

## Datasets from CIP's Dataverse

Ask CIP's Archivist for datasets ("@CIP's Archivist late blight trials in Peru since 2020"). The
AI model turns your message into a search of CIP's Dataverse, and the reply lists the datasets
it finds, 20 at a time with **Show more**. Open a dataset's **Files** to see them with their
sizes, tick the ones you want and click **Download**: they are saved straight into the
Project's Files, without the AI model, and show "From Dataverse" there, which opens the dataset.
Files already in the Project show **In Files**. Public datasets need nothing more; for
restricted files, add your Dataverse API token in Settings → Accounts.

## Mini-Mes with several Steps

Some Mini-Mes work in several Steps. Investigator explores a question, plans, tests its plan
against criticism and then asks for your approval before designing an experiment. Its reply
shows each Step's progress, and while it waits it shows **Approve** and **Reject**; the wait
survives closing the app. **Stop** ends it at any time.

## Checking answers

Answers come from AI models, so check them before relying on them. Theories and paper
summaries come from Ai2's AI: check them against the cited papers.
