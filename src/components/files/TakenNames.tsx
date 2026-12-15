import { Button } from "@/components/ui/button";
import {
  Popover,
  PopoverContent,
  PopoverDescription,
  PopoverHeader,
  PopoverTitle,
} from "@/components/ui/popover";
import { useRef, useState, type ReactNode, type RefObject } from "react";
import { api, errorMessage } from "../../api";
import type { AssetRef, TakenChoice, TakenName, Uuid } from "../../protocol/types";

export function useTakenNames({
  projectId,
  anchor,
  onAnswered,
  onError,
}: {
  projectId: Uuid;
  anchor: RefObject<HTMLElement | null>;
  onAnswered: (taken: TakenName, asset: AssetRef | null) => void;
  onError: (message: string) => void;
}): { ask: (taken: TakenName[]) => void; question: ReactNode } {
  const [queue, setQueue] = useState<TakenName[]>([]);
  const cancel = useRef<HTMLButtonElement>(null);
  const current = queue[0];

  async function answer(choice: TakenChoice) {
    if (!current) return;
    setQueue((waiting) => waiting.slice(1));
    try {
      onAnswered(current, await api.resolveImport(projectId, current.pending_id, choice));
    } catch (e) {
      onError(errorMessage(e));
    }
  }

  const question = (
    <Popover
      open={current !== undefined}
      onOpenChange={(open) => {
        if (!open) void answer("cancel");
      }}
    >
      <PopoverContent anchor={anchor} align="end" initialFocus={cancel} className="w-sm">
        {current && (
          <>
            <PopoverHeader>
              <PopoverTitle>{current.name} already exists</PopoverTitle>
              <PopoverDescription>
                Replacing it updates every message that uses it. Its current content stays as an
                earlier version.
              </PopoverDescription>
            </PopoverHeader>
            <div className="flex justify-end gap-2">
              <Button ref={cancel} variant="ghost" onClick={() => void answer("cancel")}>
                Cancel
              </Button>
              <Button variant="secondary" onClick={() => void answer("keep_both")}>
                Keep both
              </Button>
              <Button onClick={() => void answer("replace")}>Replace</Button>
            </div>
          </>
        )}
      </PopoverContent>
    </Popover>
  );

  return { ask: (taken) => setQueue((waiting) => [...waiting, ...taken]), question };
}
