import { ListRow } from "../shell/ListRow";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Popover, PopoverContent, PopoverTrigger } from "@/components/ui/popover";
import { BackLink, HeaderActions } from "../shell/Sheet";
import { Card } from "@/components/ui/card";
import { cn } from "@/lib/utils";
import { ArrowRightIcon, ChevronRightIcon } from "lucide-react";
import { createElement, useEffect, useState, type ReactNode } from "react";
import type { MiniMe } from "../../protocol/types";
import { count } from "../../lib/format";
import { traitIcon } from "../../lib/traitIcons";
import { MiniMeAvatar } from "../minime/MiniMeAvatar";
import { MiniMeSurface } from "../minime/MiniMeSurface";

interface HeaderProps {
  title: string;
  /** What the header shows before the name: a Mini-Me's avatar or a Trait's mark. */
  icon?: ReactNode;
  /** A line under the title, such as a Mini-Me's description. */
  subtitle?: ReactNode;
  /** Where the back link returns to, such as "Mini-Mes". */
  back: string;
  /** Shown on the right before the actions, such as the editor's tab switch. */
  tabs?: ReactNode;
  actions: ReactNode;
  /** Why the last save or delete was refused, one problem per line. */
  problems: string | null;
  onBack: () => void;
}

/** An editor's header: back link, name, actions, and the last save's problems, which scroll
 * within a fixed height so a long list never pushes the editor out of view. */
export function EditorHeader({
  title,
  icon,
  subtitle,
  back,
  tabs,
  actions,
  problems,
  onBack,
}: HeaderProps) {
  return (
    <div className="flex flex-col gap-4 px-8 pt-6">
      <header className="flex min-w-0 flex-col gap-3">
        <BackLink label={back} onBack={onBack} />
        <div className="flex min-w-0 items-center gap-3">
          {icon && <span className="flex shrink-0 text-foreground">{icon}</span>}
          <div className="grid min-w-0 gap-1">
            <h1 className="truncate font-serif text-identity font-medium text-foreground">
              {title}
            </h1>
            {subtitle && <p className="truncate text-ui text-muted-foreground">{subtitle}</p>}
          </div>
          <HeaderActions>
            {tabs}
            {actions}
          </HeaderActions>
        </div>
      </header>
      {problems && (
        <Card
          render={<ul />}
          size="sm"
          className="max-h-32 gap-1 overflow-y-auto text-meta text-destructive"
        >
          {problems.split("\n").map((problem) => (
            <li key={problem}>{problem}</li>
          ))}
        </Card>
      )}
    </div>
  );
}

/** The padding of an editor's content under its header. */
export const EDITOR_BODY = "px-8 pt-6 pb-8";

/** An editor page that only has its header, such as one that could not load. */
export function EditorPage({ children, ...header }: HeaderProps & { children: ReactNode }) {
  return (
    <main className="flex w-full flex-col">
      <EditorHeader {...header} />
      <div className={cn(EDITOR_BODY, "grid gap-6")}>{children}</div>
    </main>
  );
}

export function OriginBadge({ builtIn }: { builtIn: boolean }) {
  return (
    <Badge variant="outline" className="text-(--mm-ink,var(--ink-2))">
      {builtIn ? "Built-in" : "Yours"}
    </Badge>
  );
}

export function List({ children }: { children: ReactNode }) {
  return <ul className="divide-y divide-border">{children}</ul>;
}

/** A Trait's mark, the same icon its Trait Steps show. */
export function TraitIcon({ icon }: { icon: string | null }) {
  return createElement(traitIcon(icon), {
    "aria-hidden": true,
    className: "size-4.5 shrink-0 text-ink-2",
  });
}

/** One Mini-Me or Trait in a list, opening its editor. */
export function Row({
  icon,
  name,
  description,
  details,
  onOpen,
}: {
  icon?: ReactNode;
  name: string;
  description: string;
  /** What is shown between the description and the arrow, such as the Mini-Mes using a Trait. */
  details?: ReactNode;
  onOpen: () => void;
}) {
  return (
    <li>
      <ListRow
        leading={icon}
        name={name}
        meta={description}
        trailing={
          <>
            {details}
            <ChevronRightIcon aria-hidden className="size-4 shrink-0 text-chev" />
          </>
        }
        onOpen={onOpen}
      />
    </li>
  );
}

/** A Mini-Me's library card: in its own wash when built in, neutral when it is yours. */
export function MiniMeCard({
  miniMe,
  traitCount,
  onOpen,
}: {
  miniMe: MiniMe;
  traitCount: number;
  onOpen: () => void;
}) {
  const coloured = miniMe.built_in ? miniMe : undefined;
  return (
    <li>
      <MiniMeSurface
        miniMe={coloured}
        render={<button type="button" onClick={onOpen} />}
        className={cn(
          "flex h-full w-full cursor-pointer flex-col gap-3 rounded-2xl p-5 text-left",
          "transition-colors duration-150 ease-out hover:bg-tint",
          "focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-ring",
        )}
      >
        <span className="flex items-start justify-between">
          <MiniMeAvatar miniMe={miniMe} size={56} />
          <OriginBadge builtIn={miniMe.built_in} />
        </span>
        <span className="flex flex-1 flex-col gap-1">
          <span className="font-serif text-tool-title font-medium text-foreground">
            {miniMe.name}
          </span>
          <span className="line-clamp-3 text-ui text-pretty text-ink-2">{miniMe.description}</span>
        </span>
        <span className="flex items-center justify-between text-meta text-mm-ink">
          {count(traitCount, "Trait")}
          <span className="flex items-center gap-1 font-medium">
            Open
            <ArrowRightIcon className="size-3.5" />
          </span>
        </span>
      </MiniMeSurface>
    </li>
  );
}

export function SaveButton({
  saved,
  savedAt,
  disabled,
  onSave,
}: {
  saved: string;
  savedAt?: number;
  disabled: boolean;
  onSave: () => void;
}) {
  const [open, setOpen] = useState(false);
  useEffect(() => {
    if (!savedAt) return;
    setOpen(true);
    const timer = window.setTimeout(() => setOpen(false), 3000);
    return () => window.clearTimeout(timer);
  }, [savedAt]);
  return (
    <Popover open={open} onOpenChange={(next) => !next && setOpen(false)}>
      <PopoverTrigger render={<Button disabled={disabled} />} onClick={onSave}>
        Save
      </PopoverTrigger>
      <PopoverContent align="end" className="w-auto">
        <p>{saved}</p>
      </PopoverContent>
    </Popover>
  );
}
