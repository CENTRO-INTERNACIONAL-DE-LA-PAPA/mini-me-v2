import { Badge } from "@/components/ui/badge";
import { Tooltip, TooltipContent, TooltipTrigger } from "@/components/ui/tooltip";
import { cn } from "@/lib/utils";
import { memo, useCallback, useMemo, useState } from "react";
import { errorMessage } from "../../api";
import type { MessageView, Reaction } from "../../protocol/eventStore";
import { segments } from "../../protocol/references";
import type { Component, LogicEntry, MessageStep, MiniMe, Uuid } from "../../protocol/types";
import { formatClock } from "../../lib/format";
import { approvalState } from "../interactive/approval";
import { ComponentCard } from "../interactive/ComponentCard";
import { LogicPanel, LogicToggle, ReplyLogicContext } from "../interactive/logic";
import { JevDebugBlock } from "./JevDebugBlock";
import { ReplyDebugBlock } from "./ReplyDebugBlock";
import { Markdown } from "./Markdown";
import { MiniMeAvatar } from "../minime/MiniMeAvatar";
import { MiniMePill } from "../minime/MiniMePill";
import { MiniMeSurface } from "../minime/MiniMeSurface";
import { FileCard, FileChip } from "./FileChip";
import { ReplyFileReadsProvider, useReplyStaleReads } from "./staleFileReads";
import { TextComponentChip } from "./TextComponentChip";
import { useDeveloperMode } from "../../hooks/useDeveloperMode";
import { useShowDebug } from "../../hooks/useShowDebug";
import { useMiniMes } from "../../hooks/useMiniMes";
import { useOpenFile } from "../documents/openDocument";
import { isDocument } from "../files/files";
import {
  StepComponents,
  WorkflowProgress,
  WrittenAnswer,
  approvalComponents,
  componentPlaces,
  showsProgress,
} from "./WorkflowProgress";
import { MetaParts } from "@/components/ui/meta-parts";
import { ErrorText } from "../shell/ErrorText";

const STATUS_LABEL: Record<string, string | undefined> = {
  streaming: "Replying…",
  paused: "Waiting for your approval",
  cancelled: "Stopped",
  failed: "Failed",
};

interface Props {
  projectId: string;
  message: MessageView;
  /** Opens or closes this reply's Workflow steps beside the Conversation. */
  onToggleSteps?: (messageId: string) => void;
  /** Whether those steps are open. */
  stepsShown?: boolean;
  /** In a comment thread's card: the user's comments without a bubble, and smaller replies. */
  compact?: boolean;
}

/** The author's name, and the Mini-Me when the author is a known one. */
function author(message: MessageView, miniMes: MiniMe[]): { name: string; miniMe?: MiniMe } {
  switch (message.author.kind) {
    case "user":
      return { name: "You" };
    case "system":
      return { name: message.author.id === "routing" ? "Mini-Me" : "System" };
    default: {
      const miniMe = miniMes.find((m) => m.id === message.author.id);
      return miniMe ? { name: miniMe.name, miniMe } : { name: "Mini-Me" };
    }
  }
}

/** Asset IDs already represented by a chip, card or component source inside this reply. */
function shownReadIds(message: MessageView, components: Component[]): Set<Uuid> {
  const ids = new Set<Uuid>();
  for (const asset of message.attachments) ids.add(asset.id);
  for (const component of message.text_components) {
    if (component.kind === "asset") ids.add(component.id);
  }
  for (const component of components) {
    if ((component.kind === "table" || component.kind === "chart") && component.source_asset_id) {
      ids.add(component.source_asset_id);
    }
    if (component.kind === "code-output") {
      const saved = (component.preview as { saved?: { asset_id?: string }[] } | null)?.saved ?? [];
      for (const file of saved) {
        if (file.asset_id) ids.add(file.asset_id);
      }
    }
  }
  return ids;
}

// Memoised: the Conversation's state keeps each unchanged message the same object, so only
// the messages an event changed render again.
export const MessageItem = memo(function MessageItem({
  projectId,
  message,
  onToggleSteps,
  stepsShown = false,
  compact = false,
}: Props) {
  const [error, setError] = useState<string | null>(null);
  const miniMes = useMiniMes();
  const developer = useDeveloperMode();
  const showDebug = useShowDebug();
  const replyReads = useReplyStaleReads(message.id);
  const { name, miniMe: authorMiniMe } = author(message, miniMes);

  const miniMe = (id: string) => miniMes.find((m) => m.id === id);
  const [selected, setSelected] = useState<number | null>(null);
  const { own, byStep } = componentPlaces(message.steps, message.components, message.status);
  const selectedStep = selected === null ? undefined : message.steps[selected];
  const selectedApproval =
    selected === null ? undefined : approvalComponents(message.steps, message.components)[selected];
  const selectedComponents = selected === null ? [] : (byStep.get(selected) ?? []);
  // An approval shows only while it asks; once answered, the progress card shows its answer.
  const shown = own.filter(
    (c) => c.kind !== "approval" || approvalState(c.answer, message.status) === "asking",
  );
  const replyLogic = useMemo(
    () => ({ logic: message.logic, miniMe: authorMiniMe, miniMeName: name }),
    [message.logic, authorMiniMe, name],
  );
  const visibleLogic = useMemo(
    () =>
      selectedStep ? message.logic.filter((entry) => entry.step_index === selected) : message.logic,
    [message.logic, selectedStep, selected],
  );

  const openFile = useOpenFile(projectId, { onError: (e) => setError(errorMessage(e)) });
  const open = useCallback(
    (assetId: string) => {
      const name = message.attachments.find((a) => a.id === assetId)?.name;
      openFile(assetId, !!name && isDocument(name));
    },
    [message.attachments, openFile],
  );

  const status = STATUS_LABEL[message.status];
  const fromUser = message.author.kind === "user";
  // Jev is asked about a hand-off as about a message, and its record is kept on the reply.
  const handedOff = message.components.some((c) => c.kind === "hand-off");
  const time = formatClock(message.created_at);

  const text = (
    <p className="text-body wrap-anywhere whitespace-pre-wrap">
      {segments(message.content, message.text_components).map((segment, index) =>
        segment.component ? (
          <TextComponentChip
            key={index}
            component={segment.component}
            miniMes={miniMes}
            onOpenAsset={open}
          >
            {segment.text}
          </TextComponentChip>
        ) : (
          <span key={index}>{segment.text}</span>
        ),
      )}
    </p>
  );

  const attachments = message.attachments.length > 0 && (
    <div className="flex max-w-full gap-2 overflow-x-auto">
      {message.attachments.map((asset) => (
        <FileCard
          key={asset.id}
          id={asset.id}
          name={asset.name}
          sizeBytes={asset.size_bytes}
          onOpen={() => open(asset.id)}
        />
      ))}
    </div>
  );

  const notes = (
    <>
      {(fromUser || handedOff) && !compact && developer && showDebug && (
        <JevDebugBlock
          projectId={projectId}
          messageId={message.id}
          miniMeName={(id) => miniMe(id)?.name}
        />
      )}
      {message.failure && <ErrorText>{message.failure.message}</ErrorText>}
      {error && <ErrorText>{error}</ErrorText>}
    </>
  );

  if (fromUser && compact) {
    return (
      <article data-message-id={message.id} className="flex flex-col gap-1">
        <p className="text-meta text-muted-foreground">
          <MetaParts parts={[name, time]} />
        </p>
        {text}
        {attachments}
        {notes}
      </article>
    );
  }

  if (fromUser) {
    return (
      <article
        data-message-id={message.id}
        className="flex max-w-[520px] flex-col items-end gap-1 self-end"
      >
        <div className="relative flex flex-col gap-2 rounded-2xl rounded-br-sm bg-bubble px-4 py-3 text-foreground [--card-edge:transparent]">
          {text}
          {attachments}
          <ReactionPills reactions={message.reactions} miniMe={miniMe} />
        </div>
        <p
          className={cn("text-meta text-muted-foreground", message.reactions.length > 0 && "mt-2")}
        >
          {time}
        </p>
        {notes}
      </article>
    );
  }

  const debugged = !compact && developer && showDebug;
  const shownIds = shownReadIds(message, shown);
  const extraStaleReads = [...replyReads.values()].filter((read) => !shownIds.has(read.asset_id));

  return (
    <div className="flex flex-col gap-2">
      <ReplyLogicContext.Provider value={replyLogic}>
        <ReplyFileReadsProvider messageId={message.id}>
          <MiniMeSurface
            miniMe={authorMiniMe}
            render={<article />}
            data-message-id={message.id}
            className={cn(
              "relative flex flex-col text-foreground",
              compact ? "gap-3 p-3" : "gap-3 p-4",
            )}
          >
            <header className="flex items-center gap-3 text-meta">
              <MiniMeAvatar
                miniMe={authorMiniMe}
                size={compact ? 20 : 40}
                working={message.status === "streaming"}
              />
              <strong className="font-serif text-name font-medium text-foreground">{name}</strong>
              <span className="text-mm-ink">
                <MetaParts parts={[time, message.status !== "failed" && status]} />
              </span>
              {message.status === "failed" && <span className="text-destructive">{status}</span>}
            </header>
            {showsProgress(message.steps) && (
              <WorkflowProgress
                steps={message.steps}
                components={message.components}
                replyStatus={message.status}
                color={authorMiniMe?.colors.solid}
                onShowSteps={onToggleSteps && (() => onToggleSteps(message.id))}
                stepsShown={stepsShown}
                selected={selectedStep ? selected : null}
                onSelect={setSelected}
              />
            )}
            {selectedStep ? (
              selectedApproval ? (
                <WrittenAnswer approval={selectedApproval} />
              ) : (
                <>
                  {selectedStep.output && (
                    <Markdown content={selectedStep.output} miniMes={miniMes} onOpenAsset={open} />
                  )}
                  {selectedComponents.length > 0 && (
                    <div className="flex min-w-0 flex-col gap-3">
                      <StepComponents
                        components={selectedComponents}
                        projectId={projectId}
                        messageId={message.id}
                        replyStatus={message.status}
                        color={authorMiniMe?.colors.solid}
                      />
                    </div>
                  )}
                </>
              )
            ) : /* A reply with no text yet, or none at all, leaves no empty block to space around. */
            message.author.kind === "mini_me" ? (
              message.content.trim() !== "" && (
                <Markdown
                  content={message.content}
                  textComponents={message.text_components}
                  miniMes={miniMes}
                  onOpenAsset={open}
                />
              )
            ) : (
              text
            )}
            {!selectedStep && shown.length > 0 && (
              <div className="flex min-w-0 flex-col gap-3">
                <StepComponents
                  components={shown}
                  projectId={projectId}
                  messageId={message.id}
                  replyStatus={message.status}
                  color={authorMiniMe?.colors.solid}
                />
              </div>
            )}
            {message.status === "streaming" && message.progress && (
              <p role="status" className="text-meta text-muted-foreground">
                {message.progress.label}
                {message.progress.fraction !== null &&
                  ` (${Math.round(message.progress.fraction * 100)}%)`}
              </p>
            )}
            {!selectedStep && extraStaleReads.length > 0 && (
              <div className="flex flex-wrap gap-2">
                {extraStaleReads.map((read) => (
                  <FileChip key={read.asset_id} id={read.asset_id} name={read.asset_name} />
                ))}
              </div>
            )}
            {attachments}
            <ReplyLogicSection
              entries={visibleLogic}
              steps={selectedStep ? undefined : message.steps}
              miniMe={authorMiniMe}
              miniMeName={name}
            />
            <ReactionPills reactions={message.reactions} miniMe={miniMe} />
            {notes}
          </MiniMeSurface>
        </ReplyFileReadsProvider>
      </ReplyLogicContext.Provider>
      {/* Outside the reply's colours, where it reads as a developer note, not part of the reply. */}
      {debugged && <ReplyDebugBlock projectId={projectId} messageId={message.id} />}
    </div>
  );
});

function ReplyLogicSection({
  entries,
  steps,
  miniMe,
  miniMeName,
}: {
  entries: LogicEntry[];
  steps?: MessageStep[];
  miniMe?: MiniMe;
  miniMeName: string;
}) {
  const [open, setOpen] = useState(false);
  if (entries.length === 0) return null;
  return (
    <div className="flex flex-col items-start gap-2">
      <LogicToggle open={open} onToggle={() => setOpen((current) => !current)} />
      {open && (
        <ComponentCard>
          <LogicPanel entries={entries} steps={steps} miniMe={miniMe} miniMeName={miniMeName} />
        </ComponentCard>
      )}
    </div>
  );
}

function ReactionPills({
  reactions,
  miniMe,
}: {
  reactions: Reaction[];
  miniMe: (id: string) => MiniMe | undefined;
}) {
  const counts = new Map<string, number>();
  for (const reaction of reactions) {
    counts.set(reaction.emoji, (counts.get(reaction.emoji) ?? 0) + 1);
  }
  const reactors = (emoji: string) => reactions.filter((r) => r.emoji === emoji);
  if (counts.size === 0) return null;
  return (
    <ul aria-label="Reactions" className="pointer-events-none absolute -bottom-3 left-3 flex gap-1">
      {[...counts].map(([emoji, count]) => {
        const byMiniMes = reactors(emoji).filter((r) => r.by.kind === "mini_me");
        return (
          <li key={emoji} className="pointer-events-auto">
            <Tooltip>
              <TooltipTrigger
                render={<Badge variant="outline" className="gap-1 px-1.5 text-meta" />}
              >
                {byMiniMes.slice(0, 3).map((reaction, index) => (
                  <MiniMeAvatar
                    key={index}
                    miniMe={miniMe(reaction.by.id)}
                    size={16}
                    className={index > 0 ? "-ml-2" : undefined}
                  />
                ))}
                {emoji}
                {count > 1 && ` ${count}`}
              </TooltipTrigger>
              <TooltipContent>
                {reactors(emoji).map((reaction, index) =>
                  reaction.by.kind === "mini_me" ? (
                    <MiniMePill key={index} miniMe={miniMe(reaction.by.id)}>
                      {miniMe(reaction.by.id)?.name ?? "Mini-Me"}
                    </MiniMePill>
                  ) : (
                    <span key={index}>You</span>
                  ),
                )}
              </TooltipContent>
            </Tooltip>
          </li>
        );
      })}
    </ul>
  );
}
