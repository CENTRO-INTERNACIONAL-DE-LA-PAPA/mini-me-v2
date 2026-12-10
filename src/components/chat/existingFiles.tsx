import { createContext, useCallback, useContext, useEffect, useState, type ReactNode } from "react";
import { api } from "../../api";
import { announceFilesChanged } from "../../hooks/useFilesChanged";
import type { FileEntry } from "../../protocol/types";

const ExistingFiles = createContext<{
  files: ReadonlyMap<string, FileEntry> | null;
  relink: (id: string) => Promise<void>;
} | null>(null);

/** Tells the chips inside which Project files still exist, rereading when `refreshKey` changes;
 * until reread, every file counts as existing, so a new file never shows as removed. */
export function ExistingFilesProvider({
  projectId,
  refreshKey,
  children,
}: {
  projectId: string;
  refreshKey: unknown;
  children: ReactNode;
}) {
  const [files, setFiles] = useState<ReadonlyMap<string, FileEntry> | null>(null);
  useEffect(() => {
    let current = true;
    setFiles(null);
    api
      .listProjectFiles(projectId)
      .then((listed) => current && setFiles(new Map(listed.map((f) => [f.id, f]))))
      .catch(() => {});
    return () => {
      current = false;
    };
  }, [projectId, refreshKey]);
  const relink = useCallback(
    async (id: string) => {
      if (await api.relinkAsset(projectId, id)) announceFilesChanged(projectId);
    },
    [projectId],
  );
  return <ExistingFiles.Provider value={{ files, relink }}>{children}</ExistingFiles.Provider>;
}

/** The file `id` as the Project holds it now, or a way to choose a new file when it is missing.
 * It counts as existing until the Project's files are known, and for `null`, which is not a file. */
export function useProjectFile(
  id: string | null,
): { exists: true; file?: FileEntry } | { exists: false; relink: () => Promise<void> } {
  const context = useContext(ExistingFiles);
  if (id === null || !context?.files) return { exists: true };
  const file = context.files.get(id);
  return file ? { exists: true, file } : { exists: false, relink: () => context.relink(id) };
}

/** The open Project's files keyed by Asset ID, or null while loading. */
export function useProjectFiles(): ReadonlyMap<string, FileEntry> | null {
  return useContext(ExistingFiles)?.files ?? null;
}
