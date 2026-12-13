import type { LucideIcon } from "lucide-react";
import { cn } from "@/lib/utils";
import type { MiniMe } from "../../protocol/types";
import { surfaceStyle } from "../minime/miniMeColors";

/** A file's or output's icon, in the ink of the Mini-Me that made it, or neutral for your own. */
export function FileMark({
  miniMe,
  icon: Icon,
  className,
}: {
  miniMe?: MiniMe;
  icon: LucideIcon;
  className?: string;
}) {
  return (
    <Icon
      aria-hidden
      style={surfaceStyle(miniMe?.colors)}
      className={cn("size-4 shrink-0", miniMe ? "text-mm-ink" : "text-ink-2", className)}
    />
  );
}
