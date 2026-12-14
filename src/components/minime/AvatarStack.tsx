import { cn } from "@/lib/utils";

import { useMiniMes } from "../../hooks/useMiniMes";
import { MiniMeAvatar } from "./MiniMeAvatar";

/** Mini-Mes the stack shows, one per group, overlapping by about a third. */
const STACKED = ["Researcher", "Curator", "Planner"];

export function AvatarStack({
  size,
  overlap,
  limit = STACKED.length,
  className,
}: {
  size: number;
  overlap: string;
  limit?: number;
  className?: string;
}) {
  const miniMes = useMiniMes();
  const shown = STACKED.slice(0, limit)
    .map((name) => miniMes.find((m) => m.name === name))
    .filter((m) => m !== undefined);
  return (
    // Buttons size every svg as an icon; avatar bodies are svgs that fill their box.
    <span className={cn("flex shrink-0 [&_svg]:size-full!", className)}>
      {shown.map((m, i) => (
        <MiniMeAvatar key={m.id} miniMe={m} size={size} className={i > 0 ? overlap : undefined} />
      ))}
    </span>
  );
}
