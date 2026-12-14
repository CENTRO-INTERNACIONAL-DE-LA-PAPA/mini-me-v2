import { Hint } from "../shell/Hint";
import { Button } from "@/components/ui/button";
import { Card, CardFooter, CardHeader, CardTitle } from "@/components/ui/card";
import { cn } from "@/lib/utils";
import { ChevronDownIcon, ChevronRightIcon } from "lucide-react";
import { createContext, useContext, useState, type ComponentProps, type ReactNode } from "react";

export const HeaderLines = createContext(true);

/** The white card every Interactive Component sits in. With a `title`, `actions` or a `footer`,
 * those sit in bands divided by hairlines and the body runs to the card's edges; otherwise the
 * card pads its content. */
export function ComponentCard({
  title,
  actions,
  footer,
  className,
  children,
  ...props
}: Omit<ComponentProps<typeof Card>, "title"> & {
  title?: ReactNode;
  actions?: ReactNode;
  footer?: ReactNode;
}) {
  const banded = title !== undefined || actions !== undefined || footer !== undefined;
  const headerLine = useContext(HeaderLines) && children;
  return (
    <Card
      variant="outline"
      size="sm"
      className={cn(
        "w-full min-w-0 [--mm-press-hover:var(--accent)]",
        banded && "gap-0 p-0",
        className,
      )}
      {...props}
    >
      {(title !== undefined || actions !== undefined) && (
        <CardHeader
          className={cn("flex-wrap gap-y-2 px-4 py-2", headerLine && "border-b border-border")}
        >
          <CardTitle className="mr-auto">{title}</CardTitle>
          {actions}
        </CardHeader>
      )}
      {children}
      {footer && <CardFooter className="border-t border-border px-4 py-2">{footer}</CardFooter>}
    </Card>
  );
}

export function useOpen(startOpen: boolean) {
  const [toggled, setToggled] = useState<boolean | null>(null);
  const open = toggled ?? startOpen;
  return { open, toggle: () => setToggled(!open) };
}

export function CollapseButton({ open, onToggle }: { open: boolean; onToggle: () => void }) {
  const label = open ? "Collapse" : "Expand";
  const Chevron = open ? ChevronDownIcon : ChevronRightIcon;
  return (
    <Hint label={label}>
      <Button
        variant="ghost"
        size="icon-xs"
        aria-expanded={open}
        aria-label={label}
        onClick={onToggle}
      >
        <Chevron />
      </Button>
    </Hint>
  );
}
