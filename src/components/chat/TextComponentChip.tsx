import type { ReactNode } from "react";
import type { MiniMe, TextComponent } from "../../protocol/types";
import { MiniMePill } from "../minime/MiniMePill";
import { ReferenceChip } from "./ReferenceChip";
import { useProjectFile } from "./existingFiles";
import { MissingFileChip } from "./MissingFileChip";

/** A Text Component: a Mini-Me's pill, or a file chip that opens it when `onOpenAsset` is given. */
export function TextComponentChip({
  component,
  miniMes,
  onOpenAsset,
  children,
}: {
  component: TextComponent;
  miniMes: MiniMe[];
  onOpenAsset?: (assetId: string) => void;
  children: ReactNode;
}) {
  return (
    <span
      data-type="reference"
      data-kind={component.kind}
      data-id={component.id}
      data-label={component.label}
    >
      <Chip component={component} miniMes={miniMes} onOpenAsset={onOpenAsset}>
        {children}
      </Chip>
    </span>
  );
}

function Chip({
  component,
  miniMes,
  onOpenAsset,
  children,
}: {
  component: TextComponent;
  miniMes: MiniMe[];
  onOpenAsset?: (assetId: string) => void;
  children: ReactNode;
}) {
  const current = useProjectFile(component.kind === "asset" ? component.id : null);
  if (component.kind === "mini_me") {
    return <MiniMePill miniMe={miniMes.find((m) => m.id === component.id)}>{children}</MiniMePill>;
  }
  if (!current.exists) {
    return <MissingFileChip relink={current.relink}>{children}</MissingFileChip>;
  }
  return (
    <ReferenceChip
      title={onOpenAsset && "Open file"}
      onOpen={onOpenAsset && (() => onOpenAsset(component.id))}
    >
      {current.file && component.label.startsWith("#") ? `#${current.file.name}` : children}
    </ReferenceChip>
  );
}
