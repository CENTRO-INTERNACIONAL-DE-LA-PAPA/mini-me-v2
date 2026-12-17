import { Avatar, AvatarFallback } from "@/components/ui/avatar";
import { Button } from "@/components/ui/button";
import { Card, CardTitle } from "@/components/ui/card";
import { cn } from "@/lib/utils";
import { ChevronDownIcon, FileIcon, UserRoundIcon } from "lucide-react";
import { useEffect, useState } from "react";
import { api, errorMessage } from "../../api";
import { useMiniMes } from "../../hooks/useMiniMes";
import { useUserProfile } from "../../hooks/useUserProfile";
import { count, formatRelative, formatSize } from "../../lib/format";
import { initials } from "../../lib/names";
import type { AssetVersion, AssetVersions, Author, MiniMe, Uuid } from "../../protocol/types";
import { MiniMeAvatar } from "../minime/MiniMeAvatar";
import { ConfirmButton } from "../shell/Confirm";
import { ErrorText } from "../shell/ErrorText";
import { ListRow } from "../shell/ListRow";
import { ToolSheet } from "../shell/Sheet";
import { VersionMenu, type VersionActionProps } from "./VersionMenu";
import { groupReasonText, groupVersions, versionLabel, versionReasonText } from "./versions";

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

interface VersionListProps extends VersionActionProps {
  miniMes: MiniMe[];
  userName: string | null;
}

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

  const listProps: VersionListProps | null = data
    ? {
        projectId,
        assetId,
        assetName: data.asset_name,
        currentNumber,
        miniMes,
        userName,
        onBeforeRestore,
        onUpdated: handleUpdated,
        onChanged,
        onRestored,
      }
    : null;

  const meta = data
    ? `${count(activeCount, "version")} (${formatSize(data.stored_bytes)})`
    : undefined;

  return (
    <ToolSheet title={data?.asset_name ?? "Versions"} meta={meta} onClose={onClose}>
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
      {listProps && (
        <ul className="divide-y divide-border">
          {items.map((item) =>
            item.kind === "single" ? (
              <VersionRow
                key={item.version.id}
                {...listProps}
                version={item.version}
                marked={markedVersionId === item.version.id}
              />
            ) : (
              <FoldedVersionsRow
                key={item.id}
                {...listProps}
                versions={item.versions}
                markedVersionId={markedVersionId}
                open={expanded.has(item.id) || item.versions.some((v) => v.id === markedVersionId)}
                onToggle={() => toggleGroup(item.id)}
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
        <ConfirmButton
          trigger={<Button variant="destructive" size="sm" disabled={busy} />}
          question="Delete older versions? Their content is removed from the Project. This can't be undone."
          onConfirm={() => void answer(() => api.deleteOlderAssetVersions(projectId, assetId))}
        >
          Delete older versions
        </ConfirmButton>
      </div>
    </Card>
  );
}

function VersionMeta({ reason, createdAt }: { reason: string; createdAt: number }) {
  return (
    <span className="flex items-baseline justify-between gap-2">
      <span className="truncate">{reason}</span>
      <span className="shrink-0 tabular-nums">{formatRelative(createdAt)}</span>
    </span>
  );
}

function FoldedVersionsRow({
  versions,
  markedVersionId,
  open,
  onToggle,
  ...shared
}: VersionListProps & {
  versions: AssetVersion[];
  markedVersionId?: Uuid | null;
  open: boolean;
  onToggle: () => void;
}) {
  const newest = versions[0];
  const title = `${count(versions.length, "version")}${newest.deleted ? " (Deleted)" : ""}`;
  const reason = groupReasonText(versions, shared.miniMes);

  return (
    <li className="min-w-0">
      <div className="-mx-2.5">
        <ListRow
          leading={
            <VersionLeading
              author={newest.author}
              miniMes={shared.miniMes}
              userName={shared.userName}
              muted={newest.deleted}
            />
          }
          name={newest.deleted ? <span className="text-muted-foreground">{title}</span> : title}
          meta={<VersionMeta reason={reason} createdAt={newest.created_at} />}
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
              {...shared}
              version={version}
              marked={markedVersionId === version.id}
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
    <span className={cn("flex size-6 shrink-0 items-center justify-center", muted && "opacity-50")}>
      {mark}
    </span>
  );
}

function VersionRow({
  version,
  miniMes,
  userName,
  marked,
  ...actions
}: VersionListProps & { version: AssetVersion; marked: boolean }) {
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
        meta={<VersionMeta reason={reason} createdAt={version.created_at} />}
        trailing={
          version.deleted ? (
            <span className="size-7 shrink-0" aria-hidden />
          ) : (
            <VersionMenu {...actions} version={version} />
          )
        }
      />
    </li>
  );
}
