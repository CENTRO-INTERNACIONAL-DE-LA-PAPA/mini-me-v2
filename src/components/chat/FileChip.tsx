import type { LucideIcon } from "lucide-react";
import type { ReactElement, ReactNode } from "react";
import { Card } from "@/components/ui/card";
import { MetaParts } from "@/components/ui/meta-parts";
import { cn } from "@/lib/utils";
import type { MiniMe } from "../../protocol/types";
import { formatSize } from "../../lib/format";
import { useMiniMes } from "../../hooks/useMiniMes";
import { FileMark } from "../files/FileMark";
import { fileIcon } from "../files/files";
import { Hint } from "../shell/Hint";
import { ReferenceChip } from "./ReferenceChip";
import { useProjectFile } from "./existingFiles";
import { fileMaker } from "./fileDetail";
import { MissingFileChip } from "./MissingFileChip";

function useShownFile(id: string | null, name: string, sizeBytes: number | undefined) {
  const current = useProjectFile(id);
  const miniMes = useMiniMes();
  if (!current.exists) return { missing: true as const, relink: current.relink };
  const file = current.file;
  const maker = fileMaker(file, miniMes);
  const shownName = file?.name ?? name;
  return {
    missing: false as const,
    name: shownName,
    size: file?.size_bytes ?? sizeBytes,
    icon: fileIcon(file?.media_type ?? "", shownName),
    maker,
    openTitle: maker ? `Open file (${maker.name})` : "Open file",
  };
}

export function FileChip({
  id,
  name,
  sizeBytes,
  onOpen,
}: {
  id: string | null;
  name: string;
  sizeBytes?: number;
  onOpen?: () => void;
}) {
  const shown = useShownFile(id, name, sizeBytes);
  if (shown.missing) return <MissingFileChip relink={shown.relink}>{name}</MissingFileChip>;
  return (
    <ReferenceChip
      icon={shown.icon}
      miniMe={shown.maker}
      title={onOpen ? shown.openTitle : shown.maker?.name}
      onOpen={onOpen}
    >
      <span className="min-w-0 truncate">
        {sizeBytes === undefined || shown.size === undefined
          ? shown.name
          : `${shown.name} (${formatSize(shown.size)})`}
      </span>
    </ReferenceChip>
  );
}

export function FileCard({
  id,
  name,
  sizeBytes,
  onOpen,
}: {
  id: string;
  name: string;
  sizeBytes: number;
  onOpen: () => void;
}) {
  const shown = useShownFile(id, name, sizeBytes);
  if (shown.missing) return <MissingFileChip relink={shown.relink}>{name}</MissingFileChip>;
  return (
    <Hint label={shown.openTitle}>
      <FileCardView
        icon={shown.icon}
        maker={shown.maker}
        name={shown.name}
        sizeBytes={shown.size}
        render={<button type="button" onClick={onOpen} />}
        className="cursor-pointer text-left transition-colors duration-150 ease-out hover:bg-press-hover focus-visible:outline-2 focus-visible:outline-ring"
      />
    </Hint>
  );
}

export function FileCardView({
  icon,
  leading,
  maker,
  name,
  sizeBytes,
  render,
  className,
  trailing,
}: {
  icon: LucideIcon;
  leading?: ReactNode;
  maker?: MiniMe;
  name: string;
  sizeBytes?: number;
  render?: ReactElement;
  className?: string;
  trailing?: ReactNode;
}) {
  const extension = name.includes(".") ? name.split(".").pop()?.toUpperCase() : undefined;
  return (
    <Card
      variant="outline"
      size="sm"
      render={render}
      className={cn("w-64 max-w-full shrink-0 flex-row items-center gap-3 px-3 py-2.5", className)}
    >
      {leading ?? <FileMark miniMe={maker} icon={icon} className="size-4.5" />}
      <span className="grid min-w-0 flex-1">
        <span className="truncate font-medium text-foreground">{name}</span>
        <span className="text-meta text-muted-foreground">
          <MetaParts
            parts={[sizeBytes === undefined ? undefined : formatSize(sizeBytes), extension]}
          />
        </span>
      </span>
      {trailing}
    </Card>
  );
}
