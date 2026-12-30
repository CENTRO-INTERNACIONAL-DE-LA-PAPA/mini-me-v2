import { Hint } from "../shell/Hint";
import { ListRow } from "../shell/ListRow";
import { Empty, EmptyDescription } from "@/components/ui/empty";
import { Button } from "@/components/ui/button";
import { Card } from "@/components/ui/card";
import { cn } from "@/lib/utils";
import { RefreshCwIcon, XIcon } from "lucide-react";
import { useCallback, useEffect, useState } from "react";
import { api, errorMessage } from "../../api";
import type {
  AssetRef,
  FileEntry,
  MiniMe,
  Overview,
  OverviewOutput,
  ProjectSummary,
  Uuid,
} from "../../protocol/types";
import { TextComponentChip } from "../chat/TextComponentChip";
import { InteractiveComponent } from "../interactive/InteractiveComponent";
import { FileMark } from "../files/FileMark";
import { FileMenu } from "../files/FileMenu";
import { VersionsSheet } from "../files/VersionsSheet";
import { DOTS_HOVER } from "../shell/ItemMenu";
import { useOpenFile } from "../documents/openDocument";
import { isDocument, outputIcon } from "../files/files";
import { MiniMePill } from "../minime/MiniMePill";
import { ProjectMenu } from "../shell/ItemMenu";
import { MainSheet, SheetPage, SheetSection } from "../shell/Sheet";
import { findNamed, headerLine, relativeInSentence, shownOutputs, summaryParts } from "./overview";
import { useMiniMes } from "../../hooks/useMiniMes";
import { ErrorText } from "../shell/ErrorText";

interface Props {
  project: ProjectSummary;
  onOpenConversation: (conversationId: string, messageId: string) => void;
  /** Called after a file was renamed, copied or deleted, so counts elsewhere can refresh. */
  onChanged: () => void;
  onOpenDocument: (assetId: string) => void;
  onRenameProject: (name: string) => Promise<unknown>;
  onDeleteProject: () => Promise<unknown>;
}

/** The Project Overview: where the Project stands and what its Conversations produced. */
export function OverviewView({
  project,
  onOpenConversation,
  onChanged,
  onOpenDocument,
  onRenameProject,
  onDeleteProject,
}: Props) {
  const miniMes = useMiniMes();
  const [overview, setOverview] = useState<Overview | null>(null);
  // The Project's files, which the summary's links may name.
  const [files, setFiles] = useState<FileEntry[]>([]);
  const [writing, setWriting] = useState(false);
  const open = useOpenFile(project.id, { openDocument: onOpenDocument });
  const [all, setAll] = useState(false);
  const [versionsAssetId, setVersionsAssetId] = useState<Uuid | null>(null);
  const [error, setError] = useState<string | null>(null);

  const refresh = useCallback(async () => {
    try {
      setOverview(await api.getOverview(project.id));
      const listed = await api.listProjectFiles(project.id);
      setFiles(listed);
      setVersionsAssetId((open) => (open && listed.some((f) => f.id === open) ? open : null));
    } catch (e) {
      setError(errorMessage(e));
    }
  }, [project.id]);

  useEffect(() => {
    refresh();
  }, [refresh]);

  async function updateSummary() {
    setWriting(true);
    setError(null);
    try {
      setOverview(await api.updateOverviewSummary(project.id));
    } catch (e) {
      setError(errorMessage(e));
    } finally {
      setWriting(false);
    }
  }

  async function unfeature() {
    try {
      await api.featureComponent(project.id, null);
      await refresh();
    } catch (e) {
      setError(errorMessage(e));
    }
  }

  if (!overview) {
    return (
      <MainSheet>{error ? <ErrorText className="px-8 pt-6">{error}</ErrorText> : null}</MainSheet>
    );
  }

  const miniMeOf = (id: string) => miniMes.find((m) => m.id === id);
  const featured = overview.featured;
  const featuredBy = featured ? miniMeOf(featured.author.id) : undefined;
  const featuredName = featuredBy?.name ?? "Mini-Me";
  const openFile = (id: string, name: string) => open(id, isDocument(name));
  const handleFilesChanged = () => {
    void refresh();
    onChanged();
  };

  return (
    <>
      <MainSheet>
        <div className="flex min-h-0 flex-1 flex-col overflow-y-auto">
          <SheetPage
            title={project.name}
            titleAction={
              <ProjectMenu
                name={project.name}
                onRename={onRenameProject}
                onDelete={onDeleteProject}
              />
            }
            description={headerLine(overview)}
          >
            <div className="grid grid-cols-[minmax(0,1.5fr)_minmax(0,1fr)] items-start gap-4 max-lg:grid-cols-1">
              <div className="flex flex-col gap-4">
                <Card aria-label="Summary" className="gap-3">
                  <h2 className="text-ui font-medium text-foreground">Where things stand</h2>
                  {overview.summary ? (
                    <p className="text-body whitespace-pre-line text-document-ink">
                      {summaryParts(overview.summary).map((part, index) => {
                        const file = part.named ? findNamed(part.text, files) : undefined;
                        return (
                          <SummaryPart
                            key={index}
                            text={part.text}
                            file={file}
                            miniMes={miniMes}
                            onOpenFile={openFile}
                          />
                        );
                      })}
                    </p>
                  ) : (
                    <p className="text-body text-muted-foreground">
                      No summary yet. Mini-Me can write one from this Project's Conversations.
                    </p>
                  )}
                  <div className="mt-1 flex items-center gap-2">
                    <Hint
                      label="Sends the text of this Project's messages, not its files, to the AI model chosen in Settings."
                      disabled
                    >
                      <Button
                        variant="secondary"
                        size="sm"
                        disabled={writing || overview.conversations === 0}
                        onClick={updateSummary}
                      >
                        <RefreshCwIcon className={cn(writing && "animate-spin")} />
                        {writing ? "Writing summary…" : "Update summary"}
                      </Button>
                    </Hint>
                    {overview.summary_at !== null && !writing && (
                      <span className="text-meta text-muted-foreground">
                        Written {relativeInSentence(overview.summary_at)}
                      </span>
                    )}
                  </div>
                  {error && <ErrorText>{error}</ErrorText>}
                </Card>

                {featured && (
                  <SheetSection
                    title="Featured"
                    actions={
                      <span className="flex items-center gap-2">
                        <MiniMePill miniMe={featuredBy}>{featuredName}</MiniMePill>
                        <Hint label="Remove from Overview">
                          <Button
                            variant="secondary"
                            size="icon"
                            aria-label="Remove from Overview"
                            onClick={unfeature}
                          >
                            <XIcon />
                          </Button>
                        </Hint>
                      </span>
                    }
                  >
                    <InteractiveComponent
                      component={featured.component}
                      projectId={project.id}
                      messageId={featured.message_id}
                      replyStatus="complete"
                      color={featuredBy?.colors.solid}
                    />
                  </SheetSection>
                )}
              </div>

              <OutputsSection
                projectId={project.id}
                outputs={overview.outputs}
                files={files}
                all={all}
                miniMeOf={miniMeOf}
                onShowAll={() => setAll(true)}
                onOpenConversation={onOpenConversation}
                onOpenFile={openFile}
                onVersions={setVersionsAssetId}
                onChanged={handleFilesChanged}
              />
            </div>
          </SheetPage>
        </div>
      </MainSheet>
      {versionsAssetId && (
        <VersionsSheet
          projectId={project.id}
          assetId={versionsAssetId}
          onChanged={handleFilesChanged}
          onClose={() => setVersionsAssetId(null)}
        />
      )}
    </>
  );
}

function OutputsSection({
  projectId,
  outputs,
  files,
  all,
  miniMeOf,
  onShowAll,
  onOpenConversation,
  onOpenFile,
  onVersions,
  onChanged,
}: {
  projectId: string;
  outputs: OverviewOutput[];
  files: FileEntry[];
  all: boolean;
  miniMeOf: (id: string) => MiniMe | undefined;
  onShowAll: () => void;
  onOpenConversation: (conversationId: string, messageId: string) => void;
  onOpenFile: (id: string, name: string) => void;
  onVersions: (assetId: Uuid) => void;
  onChanged: () => void;
}) {
  const shown = shownOutputs(outputs, all);
  return (
    <SheetSection title="Latest outputs">
      {shown.length === 0 ? (
        <Empty>
          <EmptyDescription>
            Tables, charts, papers and files that Mini-Mes make in this Project will appear here.
          </EmptyDescription>
        </Empty>
      ) : (
        <ul className="grid gap-0.5">
          {shown.map((output) => {
            const file = output.kind === "file" ? files.find((f) => f.id === output.id) : undefined;
            return (
              <li key={`${output.kind}-${output.id}`} className="group/output relative">
                <OutputRow
                  output={output}
                  miniMe={miniMeOf(output.author.id)}
                  onOpen={() => onOpenConversation(output.conversation_id, output.message_id)}
                />
                {output.kind === "file" && (
                  <FileMenu
                    projectId={projectId}
                    file={{
                      id: output.id,
                      name: output.title,
                      version_count: file?.version_count,
                      indexed: file?.indexed,
                    }}
                    className={cn(
                      "absolute top-1/2 right-1.5 -translate-y-1/2 opacity-0 group-focus-within/output:opacity-100 group-hover/output:opacity-100 aria-expanded:opacity-100",
                      DOTS_HOVER,
                    )}
                    onOpen={() => onOpenFile(output.id, output.title)}
                    onVersions={() => onVersions(output.id)}
                    onChanged={onChanged}
                  />
                )}
              </li>
            );
          })}
        </ul>
      )}
      {!all && outputs.length > shown.length && (
        <Button variant="secondary" size="sm" className="self-start" onClick={onShowAll}>
          Show all {outputs.length}
        </Button>
      )}
    </SheetSection>
  );
}

/** An output's row: its icon in its maker's ink, its title, and the Conversation it came from. */
function OutputRow({
  output,
  miniMe,
  onOpen,
}: {
  output: OverviewOutput;
  miniMe?: MiniMe;
  onOpen: () => void;
}) {
  const Icon = outputIcon(output.kind);
  return (
    <ListRow
      leading={<FileMark miniMe={miniMe} icon={Icon} />}
      name={output.title}
      meta={`From ${output.conversation_title}`}
      onOpen={onOpen}
    />
  );
}

/** A piece of the summary: the same `#` chip as in messages for a name of a file of the
 * Project, else plain text, such as a name of one deleted since. */
function SummaryPart({
  text,
  file,
  miniMes,
  onOpenFile,
}: {
  text: string;
  file?: AssetRef;
  miniMes: MiniMe[];
  onOpenFile: (id: string, name: string) => void;
}) {
  if (!file) return <>{text}</>;
  const label = `#${text.replace(/^#/, "")}`;
  return (
    <TextComponentChip
      component={{ kind: "asset", id: file.id, label, start: 0, end: 0 }}
      miniMes={miniMes}
      onOpenAsset={() => onOpenFile(file.id, file.name)}
    >
      {label}
    </TextComponentChip>
  );
}
