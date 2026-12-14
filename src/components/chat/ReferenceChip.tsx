import { Hint } from "../shell/Hint";
import type { LucideIcon } from "lucide-react";
import type { ReactNode } from "react";
import { Badge } from "@/components/ui/badge";
import { cn } from "@/lib/utils";
import type { MiniMe } from "../../protocol/types";
import { FileMark } from "../files/FileMark";

/** A chip naming a file, table or chart, outlined so it reads on a bubble, a reply or the
 * composer alike; with `onOpen` it is a button. Mini-Mes use `MiniMePill` instead. */
export function ReferenceChip({
  icon,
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
  return (
    <Hint label={title}>
      <Badge
        variant="outline"
        className={cn(
          "max-w-full justify-start align-middle",
          onOpen && "cursor-pointer",
          className,
        )}
        render={onOpen ? <button type="button" onClick={onOpen} /> : undefined}
      >
        {icon && <FileMark miniMe={miniMe} icon={icon} />}
        {children}
      </Badge>
    </Hint>
  );
}
