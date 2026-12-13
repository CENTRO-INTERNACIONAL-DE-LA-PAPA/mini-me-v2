import { Button } from "@/components/ui/button";
import { BrainIcon, ChevronDownIcon, ChevronRightIcon } from "lucide-react";
import { createContext, useContext } from "react";
import type { LogicEntry, MessageStep, MiniMe } from "../../protocol/types";
import { surfaceStyle } from "../minime/miniMeColors";

interface ReplyLogic {
  logic: LogicEntry[];
  miniMe?: MiniMe;
  miniMeName: string;
}

// Provided where a composer can accept a follow-up draft; null on read-only views such as Overview.
export const ComposerDraftContext = createContext<
  ((miniMe: MiniMe | undefined, text: string) => void) | null
>(null);

// Provided around a reply's components; null outside a Conversation (such as on Overview).
export const ReplyLogicContext = createContext<ReplyLogic | null>(null);

interface LogicGroup {
  key: string;
  label?: string;
  entries: LogicEntry[];
}

function groupByStep(entries: LogicEntry[], steps?: MessageStep[]): LogicGroup[] {
  if (!steps || steps.length <= 1 || !entries.some((entry) => entry.step_index != null)) {
    return [{ key: "all", entries }];
  }
  const byIndex = new Map<number | null, LogicEntry[]>();
  for (const entry of entries) {
    const key = entry.step_index ?? null;
    const list = byIndex.get(key);
    if (list) list.push(entry);
    else byIndex.set(key, [entry]);
  }
  const keys = [...byIndex.keys()].sort((a, b) => {
    if (a === null) return 1;
    if (b === null) return -1;
    return a - b;
  });
  return keys.map((stepIndex) => ({
    key: stepIndex === null ? "unscoped" : `step-${stepIndex}`,
    label: stepIndex === null ? undefined : steps[stepIndex]?.name,
    entries: byIndex.get(stepIndex) ?? [],
  }));
}

function correctionText(entry: LogicEntry): string {
  if (entry.correction && entry.correction.trim().length > 0) {
    return entry.correction;
  }
  return `Instead of "${entry.text}", `;
}

function LogicEntries({ entries, miniMe }: { entries: LogicEntry[]; miniMe?: MiniMe }) {
  const prefill = useContext(ComposerDraftContext);
  const actions = entries.filter((entry) => entry.kind === "action");
  const assumptions = entries.filter((entry) => entry.kind === "assumption");

  return (
    <div className="flex flex-col gap-3">
      {actions.length > 0 && (
        <ol className="flex flex-col gap-2 text-ui text-ink-2">
          {actions.map((entry, index) => (
            <li key={index} className="flex gap-2">
              <span className="shrink-0 text-muted-foreground tabular-nums">{index + 1}.</span>
              <span className="min-w-0 wrap-anywhere">{entry.text}</span>
            </li>
          ))}
        </ol>
      )}
      {assumptions.length > 0 && (
        <div className="flex flex-col gap-2">
          {assumptions.map((entry, index) => (
            <div
              key={index}
              style={surfaceStyle(miniMe?.colors)}
              className="flex items-start justify-between gap-3 rounded-xl bg-tint [--card-edge:transparent] px-3 py-2 text-ui text-mm-ink"
            >
              <div className="flex min-w-0 flex-col gap-1">
                <span className="text-meta font-medium">Assumed</span>
                <p className="wrap-anywhere">{entry.text}</p>
              </div>
              {prefill && (
                <Button
                  variant="secondary"
                  size="xs"
                  className="shrink-0"
                  onClick={() => prefill(miniMe, correctionText(entry))}
                >
                  Change
                </Button>
              )}
            </div>
          ))}
        </div>
      )}
    </div>
  );
}

/** Plain-language summary of how a Mini-Me produced a reply or Interactive Component. */
export function LogicPanel({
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
  if (entries.length === 0) return null;
  const groups = groupByStep(entries, steps);

  return (
    <div className="flex flex-col gap-3">
      <h4 className="text-ui font-medium text-foreground">How {miniMeName} got here</h4>
      {groups.map((group) => (
        <div key={group.key} className="flex flex-col gap-2">
          {group.label && (
            <h5 className="text-meta font-medium text-muted-foreground">{group.label}</h5>
          )}
          <LogicEntries entries={group.entries} miniMe={miniMe} />
        </div>
      ))}
    </div>
  );
}

/** Toggles a `table` or `chart` card's logic band; omitted when no entries link to the card. */
export function ComponentLogicToggle({
  componentId,
  open,
  onToggle,
}: {
  componentId?: string;
  open: boolean;
  onToggle: () => void;
}) {
  const reply = useContext(ReplyLogicContext);
  if (!reply || !componentId) return null;
  if (!reply.logic.some((entry) => entry.component_ids.includes(componentId))) return null;
  return <LogicToggle open={open} onToggle={onToggle} />;
}

export function LogicToggle({ open, onToggle }: { open: boolean; onToggle: () => void }) {
  const Chevron = open ? ChevronDownIcon : ChevronRightIcon;
  return (
    <Button variant="ghost" size="xs" aria-expanded={open} onClick={onToggle}>
      <BrainIcon aria-hidden />
      {open ? "Hide logic" : "Show logic"}
      <Chevron aria-hidden />
    </Button>
  );
}

/** The expanded logic band placed directly below a `table` or `chart` card's header. */
export function ComponentLogicBand({ componentId }: { componentId?: string }) {
  const reply = useContext(ReplyLogicContext);
  if (!reply || !componentId) return null;
  const entries = reply.logic.filter((entry) => entry.component_ids.includes(componentId));
  if (entries.length === 0) return null;
  return (
    <div className="border-b border-border px-4 py-3">
      <LogicPanel entries={entries} miniMe={reply.miniMe} miniMeName={reply.miniMeName} />
    </div>
  );
}
