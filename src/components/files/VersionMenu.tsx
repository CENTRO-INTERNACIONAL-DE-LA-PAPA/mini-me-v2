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
import { MoreHorizontalIcon } from "lucide-react";
import { useEffect, useRef, useState, type FormEvent } from "react";
import { api, errorMessage } from "../../api";
import { announceFilesChanged } from "../../hooks/useFilesChanged";
import type { AssetVersion, AssetVersions, Uuid } from "../../protocol/types";
import { ConfirmActions } from "../shell/Confirm";
import { ErrorText } from "../shell/ErrorText";
import { Hint } from "../shell/Hint";
import { DOTS_HOVER } from "../shell/ItemMenu";
import { MAX_VERSION_NAME_CHARS, versionLabel } from "./versions";

export interface VersionActionProps {
  projectId: Uuid;
  assetId: Uuid;
  assetName: string;
  currentNumber: number;
  onBeforeRestore?: () => Promise<boolean>;
  onUpdated: (updated: AssetVersions) => void;
  onChanged?: () => void;
  onRestored?: () => void;
}

type MenuView = "menu" | "restore" | "name" | "delete";

export function VersionMenu({
  projectId,
  assetId,
  assetName,
  currentNumber,
  version,
  onBeforeRestore,
  onUpdated,
  onChanged,
  onRestored,
}: VersionActionProps & { version: AssetVersion }) {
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
                <Button ref={cancel} variant="ghost" disabled={busy} onClick={() => setOpen(false)}>
                  Cancel
                </Button>
                <Button
                  disabled={busy}
                  onClick={() =>
                    void run(async () => {
                      if (onBeforeRestore && !(await onBeforeRestore())) return;
                      const updated = await api.restoreAssetVersion(projectId, assetId, version.id);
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
