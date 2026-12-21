import { ComponentCard } from "./ComponentCard";
import { Button } from "@/components/ui/button";
import { useState } from "react";
import { api, errorMessage } from "../../api";
import { CODE_BLOCK } from "../chat/Markdown";
import { ErrorText } from "../shell/ErrorText";
import { ItemMenu, type MenuAction } from "../shell/ItemMenu";
import { announceFilesChanged } from "../../hooks/useFilesChanged";
import { useHeaderNotice } from "./HeaderNotice";
import type { RendererProps, Renderers } from "./types";

interface CodeRunData {
  code?: string;
  approval?: "ask" | "automatic";
}

function codeRunState(
  data: CodeRunData,
  answer: unknown,
  replyStatus: RendererProps["replyStatus"],
): "automatic" | "approved" | "declined" | "asking" | "ended" {
  if (data.approval === "automatic") return "automatic";
  if (answer && typeof answer === "object" && "approved" in answer) {
    return answer.approved === true ? "approved" : "declined";
  }
  return replyStatus === "streaming" ? "asking" : "ended";
}

const STATE_LABELS = { approved: "Approved", declined: "Not run" } as const;

function CodeRun({
  preview,
  answer,
  projectId,
  messageId,
  componentId,
  replyStatus,
}: RendererProps) {
  const data = (preview ?? {}) as CodeRunData;
  const [sending, setSending] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const state = codeRunState(data, answer, replyStatus);
  const label = state === "approved" || state === "declined" ? STATE_LABELS[state] : null;
  const notice = useHeaderNotice();

  const actions: MenuAction[] = projectId
    ? [
        {
          label: "Save to Files",
          onSelect: async () => {
            const saved = await api.saveRunCode(projectId, data.code ?? "");
            announceFilesChanged(projectId);
            notice.tell(`Saved as ${saved.name}`);
          },
        },
      ]
    : [];

  async function respond(approved: boolean) {
    if (!projectId || !messageId || !componentId) return;
    setSending(true);
    setError(null);
    try {
      await api.answerCodeRun(projectId, messageId, componentId, approved);
    } catch (e) {
      setError(errorMessage(e));
    } finally {
      setSending(false);
    }
  }

  return (
    <ComponentCard
      title="Python"
      actions={
        <>
          {notice.shown}
          {label && <span className="text-meta text-muted-foreground">{label}</span>}
          {actions.length > 0 && <ItemMenu name="this code" actions={actions} />}
        </>
      }
    >
      <div className="grid gap-3 px-4 py-3">
        <pre className={CODE_BLOCK}>{data.code}</pre>
        {state === "asking" && (
          <div className="flex gap-2">
            <Button onClick={() => respond(true)} disabled={sending}>
              Run
            </Button>
            <Button variant="secondary" onClick={() => respond(false)} disabled={sending}>
              Don't run
            </Button>
          </div>
        )}
        {error && <ErrorText>{error}</ErrorText>}
      </div>
    </ComponentCard>
  );
}

export const renderers: Renderers = { 1: CodeRun };
