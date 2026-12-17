import { Button } from "@/components/ui/button";
import type { Uuid } from "../../protocol/types";
import { useProjectFile } from "../chat/existingFiles";
import { useStaleFileRead } from "../chat/staleFileReads";

/** The file a component was made from. `openVersions` is set when the reply read an earlier
 * version of it; a missing file keeps `savedName`. */
export function useSourceFile(
  assetId: Uuid | null | undefined,
  savedName?: string,
): { name?: string; openVersions?: () => void } {
  const file = useProjectFile(assetId ?? null);
  const stale = useStaleFileRead(assetId);
  if (!file.exists) return { name: savedName };
  return {
    name: file.file?.name ?? savedName ?? stale?.read.asset_name,
    openVersions: stale?.openVersions,
  };
}

export function SourceLink({ name, onOpen }: { name?: string; onOpen: () => void }) {
  return (
    <Button variant="link" onClick={onOpen} className="text-meta font-medium text-ink-2">
      {name}
    </Button>
  );
}

export function EarlierVersionLink({ name, onOpen }: { name?: string; onOpen: () => void }) {
  return <SourceLink name={`${name} (Earlier version)`} onOpen={onOpen} />;
}

export function EarlierVersionNote({ name, onOpen }: { name?: string; onOpen: () => void }) {
  return (
    <p>
      From <EarlierVersionLink name={name} onOpen={onOpen} />
    </p>
  );
}
