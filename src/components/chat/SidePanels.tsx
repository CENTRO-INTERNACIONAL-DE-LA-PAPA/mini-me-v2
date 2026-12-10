import { ChartColumnIcon, Table2Icon } from "lucide-react";
import { ListRow } from "../shell/ListRow";
import { Empty, EmptyDescription } from "@/components/ui/empty";
import { cn } from "@/lib/utils";
import { useMemo, useState } from "react";
import type { MessageView } from "../../protocol/eventStore";
import type { FileEntry, MiniMe } from "../../protocol/types";
import type { Outline, OutlineEntry } from "./outline";
import { useProjectFiles } from "./existingFiles";
import { FileMark } from "../files/FileMark";
import { Markdown } from "./Markdown";
import { MiniMeAvatar } from "../minime/MiniMeAvatar";
import { surfaceStyle } from "../minime/miniMeColors";
import { ToolSheet, ToolSheetGroup } from "../shell/Sheet";
import { useMiniMes } from "../../hooks/useMiniMes";
import { ReplyLogicContext } from "../interactive/logic";
import {
  StepComponents,
  StepMark,
  WrittenAnswer,
  ANSWER_LABELS,
  approvalAnswers,
  approvalComponents,
  componentPlaces,
  stepState,
} from "./WorkflowProgress";
import { MetaParts } from "@/components/ui/meta-parts";

/** A panel docked to the right of a Conversation. */
export type Panel =
  | { kind: "outline" }
  | { kind: "report" }
  | { kind: "steps"; messageId: string };

type OutlineGroupKind = "mini-mes" | "files" | "components";

/** Resolves the Mini-Me that produced an Outline file or output; user-uploaded files stay neutral. */
function outlineProducer(
  kind: OutlineGroupKind,
  entry: OutlineEntry,
  projectFiles: ReadonlyMap<string, FileEntry> | null,
  miniMes: MiniMe[],
): MiniMe | undefined {
  if (kind === "mini-mes") return undefined;
  let producerId: string | undefined;
  if (kind === "files") {
    const projectFile = projectFiles?.get(entry.id);
    producerId =
      projectFile !== undefined
        ? projectFile.added_by?.kind === "mini_me"
          ? projectFile.added_by.id
          : undefined
        : entry.producerId;
  } else {
    producerId = entry.producerId;
  }
  return producerId ? miniMes.find((m) => m.id === producerId) : undefined;
}

function outlineLeading(
  kind: OutlineGroupKind,
  entry: OutlineEntry,
  miniMe: MiniMe | undefined,
  producer: MiniMe | undefined,
) {
  if (kind === "mini-mes") {
    return miniMe ? (
      <MiniMeAvatar miniMe={miniMe} size={22} />
    ) : (
      <span aria-hidden className="w-5.5 shrink-0 text-center text-muted-foreground">
        @
      </span>
    );
  }
  if (kind === "components") {
    return (
      <span className="flex w-5.5 shrink-0 items-center justify-center">
        <FileMark
          miniMe={producer}
          icon={entry.kind === "chart" ? ChartColumnIcon : Table2Icon}
        />
      </span>
    );
  }
  return (
    <span
      aria-hidden
      className={cn(
        "w-5.5 shrink-0 text-center",
        producer ? "text-mm-ink" : "text-muted-foreground",
      )}
    >
      #
    </span>
  );
}

/** What the Conversation uses: its Mini-Mes, files and tables and charts. Clicking an entry
 * scrolls to the next message it appears in, wrapping back to the first. */
export function OutlinePanel({ outline, onClose }: { outline: Outline; onClose: () => void }) {
  const miniMes = useMiniMes();
  const projectFiles = useProjectFiles();
  // Per entry, the position in its `messageIds` of the message it last scrolled to.
  const [visited, setVisited] = useState<Map<string, number>>(new Map());

  function jump(entry: OutlineEntry) {
    const last = visited.get(entry.id);
    const next = last === undefined ? 0 : (last + 1) % entry.messageIds.length;
    setVisited(new Map(visited).set(entry.id, next));
    document
      .querySelector(`[data-message-id="${entry.messageIds[next]}"]`)
      ?.scrollIntoView({ block: "center", behavior: "smooth" });
  }

  const allGroups: Array<{ kind: OutlineGroupKind; label: string; entries: OutlineEntry[] }> = [
    { kind: "mini-mes", label: "Mini-Mes", entries: outline.miniMes },
    { kind: "files", label: "Files", entries: outline.files },
    { kind: "components", label: "Tables and charts", entries: outline.components },
  ];
  const groups = allGroups.filter((group) => group.entries.length > 0);
  const total = groups.reduce((sum, group) => sum + group.entries.length, 0);

  return (
    <ToolSheet title="Outline" meta={`${total} used`} onClose={onClose}>
      {groups.length === 0 && (
        <Empty>
          <EmptyDescription>Nothing has been used yet.</EmptyDescription>
        </Empty>
      )}
      {groups.map((group) => (
        <ToolSheetGroup key={group.label} label={group.label}>
          {/* `grid-cols-1` lets rows shrink below their content, so long names truncate. */}
          <ul className="grid grid-cols-1 gap-1">
            {group.entries.map((entry) => {
              const miniMe =
                group.kind === "mini-mes" ? miniMes.find((m) => m.id === entry.id) : undefined;
              const producer = outlineProducer(group.kind, entry, projectFiles, miniMes);
              const name = miniMe?.name ?? entry.label;
              return (
                <li key={entry.id} className="min-w-0">
                  <ListRow
                    title={producer ? `${name} (${producer.name})` : name}
                    style={surfaceStyle(producer?.colors)}
                    className={
                      producer
                        ? "bg-tint hover:bg-edge/65 focus-visible:bg-edge/65"
                        : undefined
                    }
                    leading={outlineLeading(group.kind, entry, miniMe, producer)}
                    name={name}
                    trailing={
                      <span
                        aria-label={`in ${entry.messageIds.length} messages`}
                        className={cn(
                          "shrink-0 text-meta tabular-nums",
                          producer ? "text-mm-ink" : "text-muted-foreground",
                        )}
                      >
                        {entry.messageIds.length}
                      </span>
                    }
                    onOpen={() => jump(entry)}
                  />
                </li>
              );
            })}
          </ul>
        </ToolSheetGroup>
      ))}
    </ToolSheet>
  );
}

const REPLY_STATE: Record<string, string> = {
  streaming: "Running…",
  paused: "Waiting for your approval",
  complete: "Done",
  failed: "Failed",
  cancelled: "Stopped",
};

/** A reply's Workflow as a vertical timeline: each Step, its outcome, its output and the
 * components it added. */
export function StepsPanel({ message, onClose }: { message: MessageView; onClose: () => void }) {
  const miniMes = useMiniMes();
  const miniMe = miniMes.find((m) => m.id === message.author.id);
  const replyLogic = useMemo(
    () => ({ logic: message.logic, miniMe, miniMeName: miniMe?.name ?? "Mini-Me" }),
    [message.logic, miniMe],
  );
  const answers = approvalAnswers(message.steps, message.components);
  const asked = approvalComponents(message.steps, message.components);
  const { byStep } = componentPlaces(message.steps, message.components, message.status);
  const done = message.steps.filter((s) => s.done).length;

  return (
    <ToolSheet
      title={miniMe ? `${miniMe.name}'s Workflow` : "Workflow"}
      meta={
        <MetaParts
          parts={[
            REPLY_STATE[message.status] ?? message.status,
            `${done} of ${message.steps.length} steps done`,
          ]}
        />
      }
      onClose={onClose}
    >
      <ReplyLogicContext.Provider value={replyLogic}>
      <ol aria-label="Workflow steps">
        {message.steps.map((step, index) => {
          const state = stepState(step, message.status);
          const decision = step.type === "condition" || step.type === "loop";
          const answer = answers[index];
          const outcome = step.done ? (decision ? step.output : answer && ANSWER_LABELS[answer]) : undefined;
          const last = index === message.steps.length - 1;
          return (
            <li key={index} className="relative flex gap-3 pb-5 last:pb-0">
              {!last && (
                <span
                  aria-hidden
                  className={cn(
                    "absolute top-5 bottom-0 left-[8.5px] w-px",
                    step.done ? "bg-primary" : "bg-border",
                  )}
                />
              )}
              <StepMark state={state} color={miniMe?.colors.solid} />
              <div className="grid min-w-0 flex-1 gap-1">
                <span className={cn("font-semibold", state === "pending" && "text-muted-foreground")}>
                  {step.name}
                  {outcome && (
                    <span className="ms-2 font-normal text-muted-foreground">{outcome}</span>
                  )}
                </span>
                {state === "running" && message.progress && (
                  <span className="text-meta" style={{ color: miniMe?.colors.ink }}>
                    {message.progress.label}
                  </span>
                )}
                {answer === "answered" && asked[index] && (
                  <WrittenAnswer approval={asked[index]} />
                )}
                {step.type === "trait" && step.done && step.output && (
                  <div className="text-ink-2">
                    <Markdown content={step.output} size="ui" />
                  </div>
                )}
                {byStep.has(index) && (
                  <div className="mt-2 flex min-w-0 flex-col gap-3">
                    <StepComponents
                      components={byStep.get(index) ?? []}
                      messageId={message.id}
                      replyStatus={message.status}
                      color={miniMe?.colors.solid}
                    />
                  </div>
                )}
              </div>
            </li>
          );
        })}
      </ol>
      </ReplyLogicContext.Provider>
    </ToolSheet>
  );
}
