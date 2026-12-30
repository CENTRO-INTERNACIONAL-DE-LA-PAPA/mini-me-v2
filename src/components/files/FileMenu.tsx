import { api } from "../../api";
import { ItemMenu } from "../shell/ItemMenu";

/** A file's name split at its last dot, so a rename can keep the extension. */
function splitName(name: string): { stem: string; suffix: string } {
  const dot = name.lastIndexOf(".");
  return dot > 0
    ? { stem: name.slice(0, dot), suffix: name.slice(dot) }
    : { stem: name, suffix: "" };
}

/** A file's "…" menu; Rename keeps the extension, and `onChanged` runs after a rename, copy or
 * delete. */
export function FileMenu({
  projectId,
  file,
  onOpen,
  onVersions,
  onChanged,
  className,
}: {
  projectId: string;
  file: { id: string; name: string; version_count?: number; indexed?: boolean };
  onOpen: () => void;
  onVersions: () => void;
  onChanged: () => void;
  className?: string;
}) {
  const { stem, suffix } = splitName(file.name);
  const then = (work: Promise<unknown>) => work.then(onChanged);
  const warnings = [
    file.version_count && file.version_count > 1
      ? `All ${file.version_count} versions will be deleted too.`
      : null,
    file.indexed ? "It will also be removed from the PDF library." : null,
  ].filter(Boolean);
  return (
    <ItemMenu
      name={file.name}
      className={className}
      actions={[
        { label: "Open", onSelect: onOpen },
        { label: "Show in folder", onSelect: () => api.revealAsset(projectId, file.id) },
        { label: "Duplicate", onSelect: () => then(api.duplicateAsset(projectId, file.id)) },
        { label: "Versions", onSelect: onVersions },
      ]}
      rename={{
        current: stem,
        suffix,
        onRename: (typed) => then(api.renameAsset(projectId, file.id, typed)),
      }}
      remove={{
        question: `Delete ${file.name}? It is removed from the Project's folder. This can't be undone.`,
        warning: warnings.length > 0 ? warnings.join(" ") : undefined,
        onDelete: () => then(api.deleteAsset(projectId, file.id)),
      }}
    />
  );
}
