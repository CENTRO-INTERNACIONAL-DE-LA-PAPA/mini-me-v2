import { Avatar, AvatarFallback } from "@/components/ui/avatar";
import { Button } from "@/components/ui/button";
import { Card, CardTitle } from "@/components/ui/card";
import { Input } from "@/components/ui/input";
import {
  Popover,
  PopoverContent,
  PopoverDescription,
  PopoverHeader,
  PopoverTitle,
  PopoverTrigger,
} from "@/components/ui/popover";
import { cn } from "@/lib/utils";
import { ChevronDownIcon, FileIcon, MoreHorizontalIcon, UserRoundIcon } from "lucide-react";
import { useEffect, useRef, useState, type FormEvent } from "react";
import { api, errorMessage } from "../../api";
import { announceFilesChanged } from "../../hooks/useFilesChanged";
import { useMiniMes } from "../../hooks/useMiniMes";
import { useUserProfile } from "../../hooks/useUserProfile";
import { count, formatRelative, formatSize } from "../../lib/format";
import { initials } from "../../lib/names";
import type { AssetVersion, AssetVersions, Author, MiniMe, Uuid } from "../../protocol/types";
import { MiniMeAvatar } from "../minime/MiniMeAvatar";
import { ConfirmActions } from "../shell/Confirm";
import { ErrorText } from "../shell/ErrorText";
import { Hint } from "../shell/Hint";
import { DOTS_HOVER } from "../shell/ItemMenu";
import { ListRow } from "../shell/ListRow";
import { ToolSheet } from "../shell/Sheet";

const MAX_VERSION_NAME_CHARS = 60;

interface Props {
  projectId: Uuid;
  assetId: Uuid;
  markedVersionId?: Uuid | null;
  /** Runs before restoring a version; returning false cancels the restore. */
  onBeforeRestore?: () => Promise<boolean>;
  onChanged?: () => void;
  onRestored?: () => void;
  onClose: () => void;
}

function versionLabel(number: number): string {
  return number === 1 ? "Original" : `Version ${number}`;
}

function authorName(author: Author | null, miniMes: MiniMe[]): string {
  if (!author) return "";
  if (author.kind === "user") return "You";
  if (author.kind === "mini_me") {
    return miniMes.find((m) => m.id === author.id)?.name ?? "Mini-Me";
  }
  return "Mini-Me";
}

function versionReasonText(version: AssetVersion, miniMes: MiniMe[]): string {
  const by = authorName(version.author, miniMes);
  let phrase: string;
  switch (version.reason) {
    case "added":
      phrase = by ? `added by ${by}` : "added";
      break;
    case "saved":
      phrase = by ? `saved by ${by}` : "saved";
      break;
    case "replaced":
      phrase = by ? `replaced by ${by}` : "replaced";
      break;
    case "changed_outside":
      phrase = "changed outside Mini-Me";
      break;
    case "restored":
      phrase =
        version.restored_from !== null
          ? `restored from Version ${version.restored_from}`
          : "restored";
      break;
  }
  if (version.name) return `${versionLabel(version.number)}, ${phrase}`;
  return phrase[0].toUpperCase() + phrase.slice(1);
}

type VersionItem =
  | { kind: "single"; version: AssetVersion }
  | { kind: "group"; id: Uuid; versions: AssetVersion[] };

function canFold(version: AssetVersion): boolean {
  return version.number !== 1 && !version.current && !version.name;
}

function sameAuthor(a: Author | null, b: Author | null): boolean {
  if (a === null || b === null) return a === b;
  return a.kind === b.kind && a.id === b.id;
}

function sameRun(a: AssetVersion, b: AssetVersion): boolean {
  return a.reason === b.reason && a.deleted === b.deleted && sameAuthor(a.author, b.author);
}

/** Folds runs of two or more neighbouring unnamed versions sharing reason, author and deleted
 * state; Original, current and named versions stay single rows. */
function groupVersions(versions: AssetVersion[]): VersionItem[] {
  const items: VersionItem[] = [];
  let run: AssetVersion[] = [];

  const flush = () => {
    if (run.length === 1) {
      items.push({ kind: "single", version: run[0] });
    } else if (run.length > 1) {
      items.push({ kind: "group", id: run[0].id, versions: run });
    }
    run = [];
  };

  for (const version of versions) {
    if (!canFold(version)) {
      flush();
      items.push({ kind: "single", version });
      continue;
    }
    if (run.length > 0 && !sameRun(run[0], version)) {
      flush();
    }
    run.push(version);
  }
  flush();
  return items;
}

function groupReasonText(versions: AssetVersion[], miniMes: MiniMe[]): string {
  const first = versions[0];
  if (
    first.reason === "restored" &&
    versions.some((v) => v.restored_from !== first.restored_from)
  ) {
    return "Restored";
  }
  return versionReasonText(first, miniMes);
}

/** A tool sheet listing an Asset's versions, newest first, with Open, Restore, Name and Delete. */
export function VersionsSheet({
  projectId,
  assetId,
  markedVersionId,
  onBeforeRestore,
  onChanged,
  onRestored,
  onClose,
}: Props) {
  const [data, setData] = useState<AssetVersions | null>(null);
  const [expanded, setExpanded] = useState<Set<Uuid>>(() => new Set());
  const [error, setError] = useState<string | null>(null);
  const miniMes = useMiniMes();
  const userName = useUserProfile()?.name ?? null;

  useEffect(() => {
    let active = true;
    setData(null);
    setExpanded(new Set());
    setError(null);
    const load = () => {
      api
        .assetVersions(projectId, assetId)
        .then((loaded) => {
          if (!active) return;
          setData(loaded);
          setError(null);
        })
        .catch((e) => active && setError(errorMessage(e)));
    };
    load();
    window.addEventListener("focus", load);
    return () => {
      active = false;
      window.removeEventListener("focus", load);
    };
  }, [projectId, assetId]);

  const activeCount = data ? data.versions.filter((v) => !v.deleted).length : 0;
  const hasNamed = data ? data.versions.some((v) => !v.deleted && Boolean(v.name)) : false;
  const currentNumber =
    data?.versions.find((v) => v.current)?.number ?? data?.versions[0]?.number ?? 1;
  const items = data ? groupVersions(data.versions) : [];

  function toggleGroup(id: Uuid) {
    setExpanded((current) => {
      const next = new Set(current);
      if (next.has(id)) next.delete(id);
      else next.add(id);
      return next;
    });
  }

  function handleUpdated(updated: AssetVersions) {
    setData(updated);
    setError(null);
  }

  return (
    <ToolSheet
      title={data?.asset_name ?? "Versions"}
      meta={data ? `${count(activeCount, "version")} (${formatSize(data.stored_bytes)})` : undefined}
      onClose={onClose}
    >
      {error && <ErrorText className="mb-3">{error}</ErrorText>}
      {data?.limit_due && (
        <VersionLimitCard
          key={assetId}
          projectId={projectId}
          assetId={assetId}
          activeCount={activeCount}
          hasNamed={hasNamed}
          onUpdated={handleUpdated}
          onChanged={onChanged}
        />
      )}
      {data && (
        <ul className="divide-y divide-border">
          {items.map((item) =>
            item.kind === "single" ? (
              <VersionRow
                key={item.version.id}
                projectId={projectId}
                assetId={assetId}
                assetName={data.asset_name}
                currentNumber={currentNumber}
                version={item.version}
                miniMes={miniMes}
                userName={userName}
                marked={markedVersionId === item.version.id}
                onBeforeRestore={onBeforeRestore}
                onUpdated={handleUpdated}
                onChanged={onChanged}
                onRestored={onRestored}
              />
            ) : (
              <FoldedVersionsRow
                key={item.id}
                projectId={projectId}
                assetId={assetId}
                assetName={data.asset_name}
                currentNumber={currentNumber}
                versions={item.versions}
                miniMes={miniMes}
                userName={userName}
                markedVersionId={markedVersionId}
                open={
                  expanded.has(item.id) ||
                  (Boolean(markedVersionId) &&
                    item.versions.some((v) => v.id === markedVersionId))
                }
                onToggle={() => toggleGroup(item.id)}
                onBeforeRestore={onBeforeRestore}
                onUpdated={handleUpdated}
                onChanged={onChanged}
                onRestored={onRestored}
              />
            ),
          )}
        </ul>
      )}
    </ToolSheet>
  );
}

function VersionLimitCard({
  projectId,
  assetId,
  activeCount,
  hasNamed,
  onUpdated,
  onChanged,
}: {
  projectId: Uuid;
  assetId: Uuid;
  activeCount: number;
  hasNamed: boolean;
  onUpdated: (updated: AssetVersions) => void;
  onChanged?: () => void;
}) {
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  async function answer(work: () => Promise<AssetVersions>) {
    if (busy) return;
    setBusy(true);
    setError(null);
    try {
      const updated = await work();
      onUpdated(updated);
      onChanged?.();
    } catch (e) {
      setError(errorMessage(e));
    } finally {
      setBusy(false);
    }
  }

  return (
    <Card size="sm" className="mb-4 gap-3">
      <div className="grid gap-1">
        <CardTitle>This file has {count(activeCount, "version")}</CardTitle>
        <p className="text-meta text-muted-foreground">
          {hasNamed
            ? "Deleting older versions keeps the Original, named versions and the latest 3."
            : "Deleting older versions keeps the Original and the latest 3."}
        </p>
      </div>
      {error && <ErrorText>{error}</ErrorText>}
      <div className="flex flex-wrap justify-end gap-2">
        <Button
          variant="ghost"
          size="sm"
          disabled={busy}
          onClick={() => void answer(() => api.keepAssetVersions(projectId, assetId))}
        >
          Keep all
        </Button>
        <Button
          size="sm"
          disabled={busy}
          onClick={() => void answer(() => api.deleteOlderAssetVersions(projectId, assetId))}
        >
          Delete older versions
        </Button>
      </div>
    </Card>
  );
}

function FoldedVersionsRow({
  projectId,
  assetId,
  assetName,
  currentNumber,
  versions,
  miniMes,
  userName,
  markedVersionId,
  open,
  onToggle,
  onBeforeRestore,
  onUpdated,
  onChanged,
  onRestored,
}: {
  projectId: Uuid;
  assetId: Uuid;
  assetName: string;
  currentNumber: number;
  versions: AssetVersion[];
  miniMes: MiniMe[];
  userName: string | null;
  markedVersionId?: Uuid | null;
  open: boolean;
  onToggle: () => void;
  onBeforeRestore?: () => Promise<boolean>;
  onUpdated: (updated: AssetVersions) => void;
  onChanged?: () => void;
  onRestored?: () => void;
}) {
  const newest = versions[0];
  const title = `${count(versions.length, "version")}${newest.deleted ? " (Deleted)" : ""}`;
  const reason = groupReasonText(versions, miniMes);

  return (
    <li className="min-w-0">
      <div className="-mx-2.5">
        <ListRow
          leading={
            <VersionLeading
              author={newest.author}
              miniMes={miniMes}
              userName={userName}
              muted={newest.deleted}
            />
          }
          name={newest.deleted ? <span className="text-muted-foreground">{title}</span> : title}
          meta={
            <span className="flex items-baseline justify-between gap-2">
              <span className="truncate">{reason}</span>
              <span className="shrink-0 tabular-nums">{formatRelative(newest.created_at)}</span>
            </span>
          }
          trailing={
            <span className="flex size-7 shrink-0 items-center justify-center">
              <ChevronDownIcon
                aria-hidden
                className={cn(
                  "size-4 shrink-0 text-muted-foreground transition-transform duration-150",
                  open && "rotate-180",
                )}
              />
            </span>
          }
          onOpen={onToggle}
        />
      </div>
      {open && (
        <ul className="divide-y divide-border border-t border-border pl-4">
          {versions.map((version) => (
            <VersionRow
              key={version.id}
              projectId={projectId}
              assetId={assetId}
              assetName={assetName}
              currentNumber={currentNumber}
              version={version}
              miniMes={miniMes}
              userName={userName}
              marked={markedVersionId === version.id}
              onBeforeRestore={onBeforeRestore}
              onUpdated={onUpdated}
              onChanged={onChanged}
              onRestored={onRestored}
            />
          ))}
        </ul>
      )}
    </li>
  );
}

function VersionLeading({
  author,
  miniMes,
  userName,
  muted,
}: {
  author: Author | null;
  miniMes: MiniMe[];
  userName: string | null;
  muted: boolean;
}) {
  const mark = (() => {
    if (author?.kind === "mini_me") {
      const miniMe = miniMes.find((m) => m.id === author.id);
      return <MiniMeAvatar miniMe={miniMe} size={22} />;
    }
    if (author?.kind === "user") {
      const letters = userName ? initials(userName) : "";
      return (
        <Avatar size="sm">
          <AvatarFallback>
            {letters || <UserRoundIcon aria-hidden className="size-3.5 text-muted-foreground" />}
          </AvatarFallback>
        </Avatar>
      );
    }
    return <FileIcon aria-hidden className="size-4 text-muted-foreground" />;
  })();
  return (
    <span
      className={cn("flex size-6 shrink-0 items-center justify-center", muted && "opacity-50")}
    >
      {mark}
    </span>
  );
}

function VersionRow({
  projectId,
  assetId,
  assetName,
  currentNumber,
  version,
  miniMes,
  userName,
  marked,
  onBeforeRestore,
  onUpdated,
  onChanged,
  onRestored,
}: {
  projectId: Uuid;
  assetId: Uuid;
  assetName: string;
  currentNumber: number;
  version: AssetVersion;
  miniMes: MiniMe[];
  userName: string | null;
  marked: boolean;
  onBeforeRestore?: () => Promise<boolean>;
  onUpdated: (updated: AssetVersions) => void;
  onChanged?: () => void;
  onRestored?: () => void;
}) {
  const base = version.name ?? versionLabel(version.number);
  const title = version.deleted
    ? `${base} (Deleted)`
    : version.current
      ? `${base} (Current)`
      : base;
  const reason = versionReasonText(version, miniMes);

  return (
    <li className={cn("min-w-0", marked && "-mx-2 rounded-lg bg-muted px-2")}>
      <ListRow
        leading={
          <VersionLeading
            author={version.author}
            miniMes={miniMes}
            userName={userName}
            muted={version.deleted}
          />
        }
        name={version.deleted ? <span className="text-muted-foreground">{title}</span> : title}
        meta={
          <span className="flex items-baseline justify-between gap-2">
            <span className="truncate">{reason}</span>
            <span className="shrink-0 tabular-nums">{formatRelative(version.created_at)}</span>
          </span>
        }
        trailing={
          version.deleted ? (
            <span className="size-7 shrink-0" aria-hidden />
          ) : (
            <VersionMenu
              projectId={projectId}
              assetId={assetId}
              assetName={assetName}
              currentNumber={currentNumber}
              version={version}
              onBeforeRestore={onBeforeRestore}
              onUpdated={onUpdated}
              onChanged={onChanged}
              onRestored={onRestored}
            />
          )
        }
      />
    </li>
  );
}

type MenuView = "menu" | "restore" | "name" | "delete";

function VersionMenu({
  projectId,
  assetId,
  assetName,
  currentNumber,
  version,
  onBeforeRestore,
  onUpdated,
  onChanged,
  onRestored,
}: {
  projectId: Uuid;
  assetId: Uuid;
  assetName: string;
  currentNumber: number;
  version: AssetVersion;
  onBeforeRestore?: () => Promise<boolean>;
  onUpdated: (updated: AssetVersions) => void;
  onChanged?: () => void;
  onRestored?: () => void;
}) {
  const [open, setOpen] = useState(false);
  const [view, setView] = useState<MenuView>("menu");
  const [typed, setTyped] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const cancel = useRef<HTMLButtonElement>(null);
  const keep = useRef<HTMLButtonElement>(null);

  const label = versionLabel(version.number);
  const trimmed = typed.trim();
  // Count Unicode scalar values to match the Rust core's `.chars().count()` limit.
  const tooLong = [...trimmed].length > MAX_VERSION_NAME_CHARS;
  const unchanged = trimmed === (version.name ?? "");
  const canDelete = version.number !== 1 && !version.current;

  useEffect(() => {
    if (view === "restore") cancel.current?.focus();
    else if (view === "delete") keep.current?.focus();
  }, [view]);

  function show(next: boolean) {
    setOpen(next);
    if (next) {
      setView("menu");
      setError(null);
    }
  }

  async function run(work: () => Promise<void>) {
    if (busy) return;
    setBusy(true);
    setError(null);
    try {
      await work();
      setOpen(false);
    } catch (e) {
      setError(errorMessage(e));
    } finally {
      setBusy(false);
    }
  }

  function submitName(event: FormEvent) {
    event.preventDefault();
    if (busy || tooLong || unchanged) return;
    void run(async () => {
      const updated = await api.nameAssetVersion(projectId, assetId, version.id, trimmed);
      onUpdated(updated);
      onChanged?.();
    });
  }

  return (
    <Popover open={open} onOpenChange={show}>
      <Hint label="Actions">
        <PopoverTrigger
          render={
            <Button
              variant="ghost"
              size="icon-sm"
              aria-label={`Actions for ${version.name ?? label}`}
              className={DOTS_HOVER}
              onClick={(event) => event.stopPropagation()}
            />
          }
        >
          <MoreHorizontalIcon />
        </PopoverTrigger>
      </Hint>
      <PopoverContent
        align="end"
        className={view === "menu" ? "w-40 gap-0 p-1" : view === "restore" ? "w-72" : "w-64"}
        initialFocus={view === "restore" ? cancel : view === "delete" ? keep : undefined}
      >
        <div className="grid gap-2" onClick={(event) => event.stopPropagation()}>
          {view === "menu" && (
            <div className="grid gap-0.5">
              {!version.current && (
                <>
                  <Button
                    variant="ghost"
                    size="sm"
                    className="justify-start"
                    disabled={busy}
                    onClick={() =>
                      void run(() => api.openAssetVersion(projectId, assetId, version.id))
                    }
                  >
                    Open
                  </Button>
                  <Button
                    variant="ghost"
                    size="sm"
                    className="justify-start"
                    disabled={busy}
                    onClick={() => {
                      setError(null);
                      setView("restore");
                    }}
                  >
                    Restore
                  </Button>
                </>
              )}
              <Button
                variant="ghost"
                size="sm"
                className="justify-start"
                disabled={busy}
                onClick={() => {
                  setTyped(version.name ?? "");
                  setError(null);
                  setView("name");
                }}
              >
                Name
              </Button>
              {canDelete && (
                <Button
                  variant="ghost"
                  size="sm"
                  className="justify-start text-destructive"
                  disabled={busy}
                  onClick={() => {
                    setError(null);
                    setView("delete");
                  }}
                >
                  Delete
                </Button>
              )}
            </div>
          )}
          {view === "restore" && (
            <>
              <PopoverHeader>
                <PopoverTitle>Restore {label}?</PopoverTitle>
                <PopoverDescription>
                  Every message that uses {assetName} shows this content. Today's content stays as
                  Version {currentNumber}.
                </PopoverDescription>
              </PopoverHeader>
              <div className="flex justify-end gap-2">
                <Button
                  ref={cancel}
                  variant="ghost"
                  disabled={busy}
                  onClick={() => setOpen(false)}
                >
                  Cancel
                </Button>
                <Button
                  disabled={busy}
                  onClick={() =>
                    void run(async () => {
                      if (onBeforeRestore && !(await onBeforeRestore())) return;
                      const updated = await api.restoreAssetVersion(
                        projectId,
                        assetId,
                        version.id,
                      );
                      onUpdated(updated);
                      announceFilesChanged(projectId);
                      onChanged?.();
                      onRestored?.();
                    })
                  }
                >
                  Restore
                </Button>
              </div>
            </>
          )}
          {view === "name" && (
            <form onSubmit={submitName} className="grid gap-2">
              <Input
                autoFocus
                aria-label="Version name"
                aria-invalid={tooLong}
                placeholder="Version name"
                value={typed}
                onChange={(e) => {
                  setTyped(e.target.value);
                  setError(null);
                }}
              />
              {tooLong && (
                <ErrorText>
                  A version name can be at most {MAX_VERSION_NAME_CHARS} characters. Choose a
                  shorter name.
                </ErrorText>
              )}
              <div className="flex justify-end gap-2">
                <Button
                  type="button"
                  variant="ghost"
                  disabled={busy}
                  onClick={() => setView("menu")}
                >
                  Cancel
                </Button>
                <Button type="submit" disabled={busy || tooLong || unchanged}>
                  Save
                </Button>
              </div>
            </form>
          )}
          {view === "delete" && canDelete && (
            <ConfirmActions
              question={`Delete ${label}? Its content is removed from the Project. This can't be undone.`}
              action="Delete"
              keepRef={keep}
              onKeep={() => setOpen(false)}
              onConfirm={() =>
                void run(async () => {
                  const updated = await api.deleteAssetVersion(projectId, assetId, version.id);
                  onUpdated(updated);
                  onChanged?.();
                })
              }
            />
          )}
          {error && <ErrorText>{error}</ErrorText>}
        </div>
      </PopoverContent>
    </Popover>
  );
}
