import { CollapseButton, ComponentCard, HeaderLines, useOpen } from "./ComponentCard";
import { MetaParts } from "@/components/ui/meta-parts";
import { Separator } from "@/components/ui/separator";
import { Fragment } from "react";
import type { Component, MessageStatus } from "../../protocol/types";
import { InteractiveComponent } from "./InteractiveComponent";

export function ShowCode({
  components,
  projectId,
  messageId,
  replyStatus,
  color,
}: {
  components: Component[];
  projectId?: string;
  messageId?: string;
  replyStatus: MessageStatus;
  color?: string;
}) {
  const runs = components.filter((c) => c.kind === "code-run").length;
  const outputs = components.filter((c) => c.kind === "code-output");
  const lastOutput = outputs[outputs.length - 1];
  const lastFailed = !!(lastOutput?.preview as { error?: unknown } | null)?.error;
  const { open, toggle } = useOpen(lastFailed);
  return (
    <ComponentCard
      title={
        <MetaParts
          parts={[
            "Show code",
            <span className="text-meta font-normal text-muted-foreground">
              {runs === 1 ? "1 run" : `${runs} runs`}
            </span>,
          ]}
        />
      }
      actions={<CollapseButton open={open} onToggle={toggle} />}
    >
      {open && (
        <HeaderLines.Provider value={false}>
          <div className="flex min-w-0 flex-col gap-3 px-4 py-3">
            {byRun(components).map((run, i) => (
              <Fragment key={run[0].id}>
                {i > 0 && <Separator />}
                <div className="flex min-w-0 flex-col gap-2">
                  {run.map((component) => (
                    <InteractiveComponent
                      key={component.id}
                      component={component}
                      projectId={projectId}
                      messageId={messageId}
                      replyStatus={replyStatus}
                      color={color}
                    />
                  ))}
                </div>
              </Fragment>
            ))}
          </div>
        </HeaderLines.Provider>
      )}
    </ComponentCard>
  );
}

function byRun(components: Component[]): Component[][] {
  const runs: Component[][] = [];
  for (const component of components) {
    if (component.kind === "code-run" || runs.length === 0) runs.push([component]);
    else runs[runs.length - 1].push(component);
  }
  return runs;
}
