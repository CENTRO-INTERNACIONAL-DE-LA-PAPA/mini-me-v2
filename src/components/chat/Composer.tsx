import { Hint } from "../shell/Hint";
import { Extension, type JSONContent } from "@tiptap/core";
import Document from "@tiptap/extension-document";
import HardBreak from "@tiptap/extension-hard-break";
import Paragraph from "@tiptap/extension-paragraph";
import Text from "@tiptap/extension-text";
import { Placeholder, UndoRedo } from "@tiptap/extensions";
import { EditorContent, useEditor, useEditorState } from "@tiptap/react";
import type { SuggestionOptions } from "@tiptap/suggestion";
import { useEffect, useImperativeHandle, useRef, useState, type Ref } from "react";
import { api, errorCode, errorMessage } from "../../api";
import {
  assetTarget,
  draftFromDoc,
  fold,
  miniMeSuggestions,
  miniMeTarget,
  unsigned,
  type ReferenceKind,
  type ReferenceTarget,
} from "../../protocol/references";
import type { AssetRef, FileEntry, Imported, Message, MiniMe } from "../../protocol/types";
import { useTakenNames } from "../files/TakenNames";
import { fileIcon } from "../files/files";
import { AttachmentTray } from "./AttachmentTray";
import { surfaceStyle } from "../minime/miniMeColors";
import { MiniMePill } from "../minime/MiniMePill";
import { ReferenceChip } from "./ReferenceChip";
import { ReferenceNode } from "./ReferenceNode";
import { sidecarReady, useSidecarStatus } from "../shell/SidecarStatusLine";
import { announceFilesChanged } from "../../hooks/useFilesChanged";
import { useMiniMes } from "../../hooks/useMiniMes";
import { fileDetail, fileMaker } from "./fileDetail";
import { Button } from "@/components/ui/button";
import {
  ArrowUpIcon,
  AtSignIcon,
  FileSearchIcon,
  PaperclipIcon,
  SquareIcon,
  type LucideIcon,
} from "lucide-react";
import { cn } from "@/lib/utils";
import { ErrorText } from "../shell/ErrorText";

interface Props {
  projectId: string;
  conversationId: string;
  /** A reply is streaming or paused; sending waits until it ends. */
  replying: boolean;
  /** Mini-Me is deciding who answers the last message; sending waits until it has. */
  choosing: boolean;
  onSent: (message: Message) => void;
  /** A tool sheet is open beside the Conversation, so the chat column is narrower. */
  narrow?: boolean;
  /** In a comment thread's card: placed in the card instead of floating over the sheet, and a
   * comment without an @-mention is a note. */
  thread?: boolean;
  ref?: Ref<ComposerHandle>;
}

/** The Conversation's chat column, centred in the sheet and narrower while a tool sheet is
 * open beside it. The composer spans it; the messages sit 20px inside it on each side. */
export function chatColumn(narrow: boolean, part: "composer" | "messages"): string {
  return cn(
    "mx-auto w-full",
    narrow ? "max-w-[752px]" : "max-w-[892px]",
    part === "composer" ? "px-9" : "px-14",
  );
}

/** What the rest of the Conversation can do to the composer. */
export interface ComposerHandle {
  /** Imports the files of a drop on the window and attaches them to the message. */
  attachDropped: (paths: string[]) => void;
  /** Replaces the draft with an optional `@Mini-Me` mention and editable text, focusing the
   * editor while keeping any prior draft on the undo stack. */
  prefill: (miniMe: MiniMe | undefined, text: string) => void;
}

/** An entry in the `@` or `#` list. */
interface Suggestion {
  target: ReferenceTarget;
  miniMe?: MiniMe;
  maker?: MiniMe;
  icon?: LucideIcon;
  /** For a `#` entry, when and by whom the file was added. */
  detail?: string;
}

/** The list being typed: its kind, the text after its sign, and how to insert a pick. */
interface Query {
  kind: ReferenceKind;
  query: string;
  pick: (target: ReferenceTarget) => void;
}

const SIGNS: Array<[string, ReferenceKind]> = [
  ["@", "mini_me"],
  ["#", "asset"],
];

/** A pasted image without the name browsers give any pasted bitmap (`image.png`), so the
 * core names it `pasted_image`; a copied file keeps its own name. */
function pastedFile(image: File): File {
  return /^image\.[a-z]+$/i.test(image.name) ? new File([image], "", { type: image.type }) : image;
}

export function Composer({
  projectId,
  conversationId,
  replying,
  choosing,
  onSent,
  narrow = false,
  thread = false,
  ref,
}: Props) {
  const [attachments, setAttachments] = useState<AssetRef[]>([]);
  const [query, setQuery] = useState<Query | null>(null);
  const [files, setFiles] = useState<FileEntry[]>([]);
  const [highlight, setHighlight] = useState(0);
  const [error, setError] = useState<string | null>(null);
  const attachButton = useRef<HTMLButtonElement>(null);
  const takenNames = useTakenNames({
    projectId,
    anchor: attachButton,
    onAnswered: (_, asset) => {
      if (!asset) return;
      announceFilesChanged(projectId);
      setAttachments((current) => [...current, asset]);
    },
    onError: setError,
  });
  const attachImported = (imported: Imported) => {
    setAttachments((current) => [...current, ...imported.assets]);
    takenNames.ask(imported.taken);
  };
  const sidecar = useSidecarStatus();
  const ready = sidecarReady(sidecar);
  const miniMes = useMiniMes();
  // The editor's extensions are made once, so they reach the latest render through these.
  const listKeys = useRef<(event: KeyboardEvent) => boolean>(() => false);
  const enter = useRef<() => boolean>(() => false);
  const paste = useRef<(event: ClipboardEvent) => boolean>(() => false);

  const editor = useEditor({
    extensions: [
      Document,
      Paragraph,
      Text,
      HardBreak,
      UndoRedo,
      Placeholder.configure({
        placeholder: thread
          ? "Reply, or @ a Mini-Me…"
          : "Ask a Mini-Me, or type @ to choose one…",
      }),
      ReferenceNode.configure({
        suggestions: SIGNS.map(([char, kind]) => suggestion(char, kind)),
      }),
      Extension.create({
        name: "composerKeys",
        addKeyboardShortcuts: () => ({ Enter: () => enter.current() }),
      }),
    ],
    editorProps: {
      handlePaste: (_view, event) => paste.current(event),
      attributes: {
        "aria-label": "Message",
        class: cn(
          thread
            ? "max-h-32 min-h-7 overflow-y-auto px-2 py-1 text-ui outline-none"
            : "max-h-48 min-h-9 overflow-y-auto px-4 pt-3 pb-1 text-body outline-none",
          "wrap-break-word [scrollbar-gutter:stable]",
        ),
      },
    },
    onUpdate: () => setError(null),
  });

  /** One sign's list: its query and pick reach React state, and its keys go to the list. */
  function suggestion(char: string, kind: ReferenceKind): Partial<SuggestionOptions> {
    return {
      char,
      items: () => [],
      render: () => {
        const show = ({ query, command }: { query: string; command: (p: object) => void }) =>
          setQuery({ kind, query, pick: (target) => command(target) });
        return {
          onStart: show,
          onUpdate: show,
          onExit: () => setQuery(null),
          onKeyDown: ({ event }) => listKeys.current(event),
        };
      },
    };
  }

  const draft = useEditorState({
    editor,
    selector: ({ editor }) => (editor ? draftFromDoc(editor.getJSON()) : null),
  });
  // The first Mini-Me the draft mentions answers it; without one, Mini-Me picks who answers.
  const mentioned = draft?.text_components.find((c) => c.kind === "mini_me");
  const asked = mentioned && miniMes.find((m) => m.id === mentioned.id);
  const empty = !draft?.content.trim();

  useEffect(() => {
    if (query?.kind !== "asset") {
      setFiles([]);
      return;
    }
    // The Project's files are listed once while a `#` is being typed, and filtered as it grows.
    let current = true;
    api
      .listProjectFiles(projectId)
      .then((listed) => current && setFiles(listed))
      .catch(() => current && setFiles([]));
    return () => {
      current = false;
    };
  }, [projectId, query?.kind]);

  useEffect(() => setHighlight(0), [query?.kind, query?.query]);

  const assetSuggestions =
    query?.kind === "asset" ? files.filter((f) => fold(f.name).includes(fold(query.query))) : [];

  /** The list's sections: a heading (empty for files) and its entries. */
  const sections: Array<{ heading: string; entries: Suggestion[] }> =
    query?.kind === "mini_me"
      ? miniMeSuggestions(miniMes, query.query).map((section) => ({
          heading: section.label,
          entries: section.miniMes.map((m) => ({ target: miniMeTarget(m), miniMe: m })),
        }))
      : query?.kind === "asset" && assetSuggestions.length > 0
        ? [
            {
              heading: "",
              entries: assetSuggestions.map((a) => ({
                target: assetTarget(a),
                maker: fileMaker(a, miniMes),
                icon: fileIcon(a.media_type, a.name),
                detail: fileDetail(a, miniMes),
              })),
            },
          ]
        : [];
  const suggestions = sections.flatMap((section) => section.entries);

  listKeys.current = (event) => {
    if (!query || suggestions.length === 0) {
      return false;
    }
    if (event.key === "ArrowDown" || event.key === "ArrowUp") {
      const step = event.key === "ArrowDown" ? 1 : -1;
      setHighlight((current) => (current + step + suggestions.length) % suggestions.length);
      return true;
    }
    if (event.key === "Enter" || event.key === "Tab") {
      query.pick(suggestions[Math.min(highlight, suggestions.length - 1)].target);
      return true;
    }
    return false;
  };

  enter.current = () => {
    // While an input method is composing, Enter confirms its text.
    if (editor?.view.composing) {
      return false;
    }
    send();
    return true;
  };

  paste.current = (event) => {
    const images = [...(event.clipboardData?.files ?? [])].filter((file) =>
      file.type.startsWith("image/"),
    );
    if (images.length === 0) {
      return false;
    }
    Promise.all(images.map((image) => api.importPastedImage(projectId, pastedFile(image))))
      .then((imported) => setAttachments((current) => [...current, ...imported]))
      .catch((e) => setError(errorMessage(e)));
    return true;
  };

  useImperativeHandle(
    ref,
    () => ({
      attachDropped(paths) {
        api
          .importDropped(projectId, paths)
          .then(attachImported)
          .catch((e) => setError(errorMessage(e)));
      },
      prefill(miniMe, text) {
        if (!editor) return;
        const body = miniMe ? ` ${text.trimStart()}` : text;
        const nodes: JSONContent[] = miniMe
          ? [
              { type: "reference", attrs: miniMeTarget(miniMe) },
              { type: "text", text: body },
            ]
          : body.length > 0
            ? [{ type: "text", text: body }]
            : [];
        if (nodes.length === 0) {
          editor.chain().focus().selectAll().deleteSelection().run();
          return;
        }
        // Replacing the selection via `insertContent` keeps any prior draft on TipTap's undo stack.
        editor.chain().focus().selectAll().insertContent(nodes).run();
      },
    }),
    [editor, projectId],
  );

  async function attach() {
    try {
      attachImported(await api.importAssets(projectId));
    } catch (e) {
      setError(errorMessage(e));
    }
  }

  async function send() {
    if (!editor || replying || choosing || !ready) {
      return;
    }
    const message = draftFromDoc(editor.getJSON());
    if (!message.content.trim()) {
      return;
    }
    try {
      const sent = await api.sendMessage(projectId, conversationId, {
        ...message,
        attachments: attachments.map((a) => a.id),
      });
      editor.commands.clearContent(true);
      setAttachments([]);
      onSent(sent);
    } catch (e) {
      setError(
        errorCode(e) === "reply_in_progress"
          ? "A reply is still in progress. Stop it to send a new message."
          : errorMessage(e),
      );
    }
  }

  /** Types `sign` at the caret, with a space before it when needed, to open its list. */
  function startReference(sign: "@" | "#") {
    if (!editor) return;
    const { from } = editor.state.selection;
    // A reference before the caret counts as a word, so the sign gets a space after it.
    const before = editor.state.doc.textBetween(Math.max(0, from - 1), from, "\n", "x");
    const spaced = before !== "" && !/\s/.test(before);
    editor.chain().focus().insertContent(spaced ? ` ${sign}` : sign).run();
  }

  async function stop() {
    try {
      await api.stopReply(projectId, conversationId);
    } catch (e) {
      setError(errorMessage(e));
    }
  }

  const size = thread ? "size-7" : "size-8.5";
  const action = replying ? (
    <Hint label="Stop the reply">
      <Button
        size="icon"
        className={cn(size, "shrink-0 rounded-full", asked && "bg-(--mm-ink)")}
        aria-label="Stop the reply"
        onClick={stop}
      >
        <SquareIcon className="size-3 fill-current" />
      </Button>
    </Hint>
  ) : (
    <Hint label="Send">
      <Button
        size="icon"
        className={cn(size, "shrink-0 rounded-full", asked && "bg-(--mm-ink)")}
        aria-label="Send"
        onClick={send}
        disabled={empty || !ready || choosing}
      >
        <ArrowUpIcon />
      </Button>
    </Hint>
  );

  return (
    // In a Conversation it floats over the bottom of the sheet, centred on the chat column; in a
    // comment thread's card it sits in place.
    <div
      className={cn(
        thread ? "relative" : "absolute inset-x-0 bottom-5.5 z-20",
        !thread && chatColumn(narrow, "composer"),
      )}
    >
      {suggestions.length > 0 && (
        <div
          role="listbox"
          aria-label={
            query?.kind === "mini_me" ? "Mini-Mes" : "Files"
          }
          className={cn(
            "absolute bottom-full left-9 mb-2 max-h-80 w-80 overflow-y-auto rounded-xl border",
            "border-border bg-popover p-1 text-popover-foreground",
          )}
        >
          {sections.map((section, index) => (
            <div key={index} role="group" aria-label={section.heading || undefined}>
              {section.heading && (
                <p className="px-2.5 pt-2 pb-1 text-meta text-muted-foreground">
                  {section.heading}
                </p>
              )}
              {section.entries.map((entry) => (
                <SuggestionRow
                  key={entry.target.id}
                  suggestion={entry}
                  selected={suggestions[highlight] === entry}
                  onPick={() => query?.pick(entry.target)}
                />
              ))}
            </div>
          ))}
        </div>
      )}
      {error && <ErrorText className="mb-2">{error}</ErrorText>}
      {takenNames.question}
      {!ready && sidecar && (
        <p role="status" className="mb-2 text-meta text-muted-foreground">
          {sidecar.detail}
        </p>
      )}
      {/* Addressed to a Mini-Me, the box is outlined in its edge colour and sends in its ink. */}
      {thread ? (
        <div
          style={surfaceStyle(asked?.colors)}
          className="rounded-lg border border-edge bg-card p-1"
        >
          <AttachmentTray
            projectId={projectId}
            attachments={attachments}
            onRemove={(asset) => setAttachments((current) => current.filter((a) => a !== asset))}
          />
          <div className="flex items-end gap-1">
            <EditorContent editor={editor} className="composer-editor min-w-0 flex-1" />
            {action}
          </div>
        </div>
      ) : (
        <div
          style={surfaceStyle(asked?.colors)}
          className="rounded-2xl border border-edge bg-card px-1.5 pt-1"
        >
          <AttachmentTray
            projectId={projectId}
            attachments={attachments}
            onRemove={(asset) => setAttachments((current) => current.filter((a) => a !== asset))}
          />
          <EditorContent editor={editor} className="composer-editor" />
          <div className="flex items-center gap-1 px-1 pb-2.5">
            <Hint label="Mention a Mini-Me">
              <Button
                variant="ghost"
                size="icon"
                aria-label="Mention a Mini-Me"
                onClick={() => startReference("@")}
              >
                <AtSignIcon />
              </Button>
            </Hint>
            <Hint label="Reference a file">
              <Button
                variant="ghost"
                size="icon"
                aria-label="Reference a file"
                onClick={() => startReference("#")}
              >
                <FileSearchIcon />
              </Button>
            </Hint>
            <Hint label="Attach files">
              <Button
                ref={attachButton}
                variant="ghost"
                size="icon"
                aria-label="Attach files"
                onClick={attach}
              >
                <PaperclipIcon />
              </Button>
            </Hint>
            <span className="ml-2 flex-1 truncate text-meta text-muted-foreground">
              {asked ? (
                <span className="flex items-center gap-2">
                  Asking <MiniMePill miniMe={asked}>{asked.name}</MiniMePill>
                </span>
              ) : (
                "Auto-pick Mini-Me"
              )}
            </span>
            {action}
          </div>
        </div>
      )}
    </div>
  );
}

/** One entry in the `@` or `#` list: a Mini-Me's pill and description, or a file name. */
function SuggestionRow({
  suggestion,
  selected,
  onPick,
}: {
  suggestion: Suggestion;
  selected: boolean;
  onPick: () => void;
}) {
  const row = useRef<HTMLButtonElement>(null);
  useEffect(() => {
    if (selected) row.current?.scrollIntoView({ block: "nearest" });
  }, [selected]);
  return (
    <button
      role="option"
      aria-selected={selected}
      ref={row}
      className={cn(
        "flex w-full cursor-pointer flex-col items-start gap-0.5 rounded-lg px-2.5 py-2",
        "text-left",
        selected ? "bg-accent" : "hover:bg-accent",
      )}
      onMouseDown={(e) => e.preventDefault()}
      onClick={onPick}
    >
      {suggestion.miniMe ? (
        <>
          <MiniMePill miniMe={suggestion.miniMe}>{suggestion.target.label}</MiniMePill>
          <span
            className={cn(
              "line-clamp-1 text-meta",
              "text-muted-foreground",
            )}
          >
            {suggestion.miniMe.description}
          </span>
        </>
      ) : (
        <>
          <ReferenceChip icon={suggestion.icon} miniMe={suggestion.maker}>
            <span className="min-w-0 truncate">{unsigned(suggestion.target.label)}</span>
          </ReferenceChip>
          {suggestion.detail && (
            <span className="text-meta text-muted-foreground">{suggestion.detail}</span>
          )}
        </>
      )}
    </button>
  );
}
