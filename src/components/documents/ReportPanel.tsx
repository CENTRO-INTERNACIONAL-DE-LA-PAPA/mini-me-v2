import { ListRow } from "../shell/ListRow";
import { Empty, EmptyDescription } from "@/components/ui/empty";
import { Button } from "@/components/ui/button";
import { Card } from "@/components/ui/card";
import { ButtonGroup, ButtonGroupSeparator } from "@/components/ui/button-group";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
import { ChevronDownIcon, FilePlusIcon, FileTextIcon } from "lucide-react";
import { useEffect, useState, type ReactElement } from "react";
import { api, errorMessage } from "../../api";
import { useMiniMes } from "../../hooks/useMiniMes";
import { useQuarto } from "../../hooks/useQuarto";
import { formatRelative } from "../../lib/format";
import type { DocumentTemplate, FileEntry, MiniMe } from "../../protocol/types";
import type { MessageView } from "../../protocol/eventStore";
import { FileMark } from "../files/FileMark";
import { fileMaker } from "../chat/fileDetail";
import { isDocument } from "../files/files";
import { openLink } from "../interactive/links";
import { MiniMeAvatar } from "../minime/MiniMeAvatar";
import { ToolSheet, ToolSheetGroup } from "../shell/Sheet";
import { documentsBlocked, quartoNotice } from "./quarto";
import { ErrorText } from "../shell/ErrorText";

/** The Mini-Mes that replied in `messages`, in the order they first replied. */
function draftSources(messages: MessageView[], miniMes: MiniMe[]): MiniMe[] {
  const ids: string[] = [];
  for (const message of messages) {
    if (message.author.kind === "mini_me" && !ids.includes(message.author.id)) {
      ids.push(message.author.id);
    }
  }
  return ids.flatMap((id) => miniMes.filter((m) => m.id === id));
}

/** The Project's documents, most recently edited first. */
function documentsOf(files: FileEntry[]): FileEntry[] {
  return files
    .filter((file) => isDocument(file.name))
    .sort((a, b) => (b.modified_at ?? b.created_at) - (a.modified_at ?? a.created_at));
}

function TemplateMenu({
  templates,
  trigger,
  onPick,
}: {
  templates: DocumentTemplate[];
  trigger: ReactElement;
  onPick: (template: DocumentTemplate) => void;
}) {
  return (
    <DropdownMenu>
      <DropdownMenuTrigger render={trigger}>
        <ChevronDownIcon aria-hidden />
      </DropdownMenuTrigger>
      <DropdownMenuContent align="end">
        {templates.map((template) => (
          <DropdownMenuItem key={template.id} onClick={() => onPick(template)}>
            {template.name}
          </DropdownMenuItem>
        ))}
      </DropdownMenuContent>
    </DropdownMenu>
  );
}

/** The Report panel of a Conversation: drafting a document from it or starting a blank one, each
 * optionally from a template picked in its menu, or opening one of the Project's documents. */
export function ReportPanel({
  projectId,
  messages,
  replying,
  onDraft,
  onStartBlank,
  onOpen,
  onClose,
}: {
  projectId: string;
  messages: MessageView[];
  /** A reply is running, so the Conversation is not finished enough to draft from. */
  replying: boolean;
  onDraft: (template: DocumentTemplate | null) => Promise<void>;
  onStartBlank: (template: DocumentTemplate | null) => Promise<void>;
  onOpen: (assetId: string) => void;
  onClose: () => void;
}) {
  const miniMes = useMiniMes();
  const [documents, setDocuments] = useState<FileEntry[]>([]);
  const [templates, setTemplates] = useState<DocumentTemplate[]>([]);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const sources = draftSources(messages, miniMes);
  const quarto = useQuarto();
  const blocked = documentsBlocked(quarto);
  const cannotDraft = busy || replying || sources.length === 0 || blocked;

  useEffect(() => {
    let active = true;
    api
      .listProjectFiles(projectId)
      .then((files) => active && setDocuments(documentsOf(files)))
      .catch((e) => active && setError(errorMessage(e)));
    api
      .listDocumentTemplates()
      .then((listed) => active && setTemplates(listed))
      .catch((e) => active && setError(errorMessage(e)));
    return () => {
      active = false;
    };
  }, [projectId]);

  const run = async (action: () => Promise<void>) => {
    setBusy(true);
    setError(null);
    try {
      await action();
    } catch (e) {
      setError(errorMessage(e));
      setBusy(false);
    }
  };

  return (
    <ToolSheet title="Report" meta="Choose how to start" onClose={onClose}>
      <div className="grid gap-3">
        <Card render={<section />} size="sm" className="gap-3">
          <div className="flex items-start gap-3">
            <h3 className="flex-1 text-ui font-medium text-foreground">
              Draft from this conversation
            </h3>
            {sources.length > 0 && (
              <span className="flex -space-x-1.5">
                {sources.slice(0, 4).map((miniMe) => (
                  <MiniMeAvatar key={miniMe.id} miniMe={miniMe} size={22} />
                ))}
              </span>
            )}
          </div>
          <p className="text-ui text-ink-2">
            Scribe turns the replies so far into a report with sections, noting which Mini-Me found
            what. You can edit it as it fills in.
          </p>
          <ButtonGroup>
            <Button disabled={cannotDraft} onClick={() => run(() => onDraft(null))}>
              Draft report
            </Button>
            {templates.length > 0 && (
              <>
                <ButtonGroupSeparator />
                <TemplateMenu
                  templates={templates}
                  trigger={
                    <Button
                      size="icon-lg"
                      aria-label="Draft from a template"
                      disabled={cannotDraft}
                    />
                  }
                  onPick={(template) => run(() => onDraft(template))}
                />
              </>
            )}
          </ButtonGroup>
          {sources.length === 0 && (
            <p className="text-meta text-muted-foreground">
              A Mini-Me has to reply here before there is anything to draft from.
            </p>
          )}
        </Card>
        <ButtonGroup>
          <Button
            variant="secondary"
            disabled={busy || blocked}
            onClick={() => run(() => onStartBlank(null))}
          >
            <FilePlusIcon aria-hidden />
            Start blank
          </Button>
          {templates.length > 0 && (
            <>
              <ButtonGroupSeparator />
              <TemplateMenu
                templates={templates}
                trigger={
                  <Button
                    variant="secondary"
                    size="icon-lg"
                    aria-label="Start from a template"
                    disabled={busy || blocked}
                  />
                }
                onPick={(template) => run(() => onStartBlank(template))}
              />
            </>
          )}
        </ButtonGroup>
        {blocked && quarto && (
          <p className="text-meta text-muted-foreground">
            {quartoNotice(quarto)}{" "}
            <Button
              variant="link"
              className="text-meta text-muted-foreground underline"
              onClick={() => openLink(quarto.install_url)}
            >
              Get Quarto
            </Button>
          </p>
        )}
        {error && <ErrorText>{error}</ErrorText>}
      </div>
      <ToolSheetGroup label="Open from Files">
        {documents.length === 0 ? (
          <Empty>
            <EmptyDescription>No documents in this Project yet.</EmptyDescription>
          </Empty>
        ) : (
          <ul className="grid gap-1">
            {documents.map((file) => {
              const maker = fileMaker(file, miniMes);
              return (
                <li key={file.id}>
                  <ListRow
                    leading={<FileMark miniMe={maker} icon={FileTextIcon} />}
                    name={file.name.replace(/\.qmd$/i, "")}
                    meta={formatRelative(file.modified_at ?? file.created_at)}
                    onOpen={() => onOpen(file.id)}
                  />
                </li>
              );
            })}
          </ul>
        )}
      </ToolSheetGroup>
    </ToolSheet>
  );
}
