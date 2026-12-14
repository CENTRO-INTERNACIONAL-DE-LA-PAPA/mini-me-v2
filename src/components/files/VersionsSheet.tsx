import { Avatar, AvatarFallback } from "@/components/ui/avatar";
import { Button } from "@/components/ui/button";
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
import { FileIcon, MoreHorizontalIcon, UserRoundIcon } from "lucide-react";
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
  const [error, setError] = useState<string | null>(null);
  const miniMes = useMiniMes();
  const userName = useUserProfile()?.name ?? null;

  useEffect(() => {
    let active = true;
    setData(null);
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
  const currentNumber =
    data?.versions.find((v) => v.current)?.number ?? data?.versions[0]?.number ?? 1;

  return (
    <ToolSheet
      title={data?.asset_name ?? "Versions"}
      meta={data ? `${count(activeCount, "version")} (${formatSize(data.stored_bytes)})` : undefined}
      onClose={onClose}
    >
      {error && <ErrorText className="mb-3">{error}</ErrorText>}
      {data && (
        <ul className="divide-y divide-border">
          {data.versions.map((version) => (
            <VersionRow
              key={version.id}
              projectId={projectId}
              assetId={assetId}
              assetName={data.asset_name}
              currentNumber={currentNumber}
              version={version}
              miniMes={miniMes}
              userName={userName}
              marked={markedVersionId === version.id}
              onBeforeRestore={onBeforeRestore}
              onUpdated={(updated) => {
                setData(updated);
                setError(null);
              }}
              onChanged={onChanged}
              onRestored={onRestored}
            />
          ))}
        </ul>
      )}
    </ToolSheet>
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
