import { Hint } from "../shell/Hint";
import type { LucideIcon } from "lucide-react";
import type { ReactNode } from "react";
import { Badge } from "@/components/ui/badge";
import { cn } from "@/lib/utils";
import type { MiniMe } from "../../protocol/types";
import { surfaceStyle } from "../minime/miniMeColors";

/** A chip naming a file, table or chart, outlined so it reads on a bubble, a reply or the
 * composer alike; with `onOpen` it is a button. Mini-Mes use `MiniMePill` instead. */
export function ReferenceChip({
  icon: Icon,
  miniMe,
  title,
  onOpen,
  className,
  children,
}: {
  icon?: LucideIcon;
  miniMe?: MiniMe;
  /** The tooltip, such as "Open file". */
  title?: string;
  onOpen?: () => void;
  className?: string;
  children: ReactNode;
}) {
  const content =
    typeof children === "string" && miniMe && children.startsWith("#") ? (
      <span className="truncate">
        <span aria-hidden className="text-mm-ink">
          #
        </span>
        {children.slice(1)}
      </span>
    ) : (
      children
    );
  return (
    <Hint label={title}>
      <Badge
        variant="outline"
        style={surfaceStyle(miniMe?.colors)}
        className={cn(
          "align-middle",
          onOpen && "cursor-pointer",
          miniMe &&
            "border-edge bg-tint text-foreground [a]:hover:bg-edge/65 [button]:hover:bg-edge/65",
          className,
        )}
        render={onOpen ? <button type="button" onClick={onOpen} /> : undefined}
      >
        {Icon && <Icon aria-hidden className={cn("size-3.5", miniMe && "text-mm-ink")} />}
        {content}
      </Badge>
    </Hint>
  );
}
