import type { ReactNode } from "react";
import type { MiniMe, TextComponent } from "../../protocol/types";
import { MiniMePill } from "../minime/MiniMePill";
import { unsigned } from "../../protocol/references";
import { FileChip } from "./FileChip";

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
  if (component.kind === "mini_me") {
    return <MiniMePill miniMe={miniMes.find((m) => m.id === component.id)}>{children}</MiniMePill>;
  }
  return (
    <FileChip
      id={component.id}
      name={unsigned(component.label)}
      onOpen={onOpenAsset && (() => onOpenAsset(component.id))}
    />
  );
}
