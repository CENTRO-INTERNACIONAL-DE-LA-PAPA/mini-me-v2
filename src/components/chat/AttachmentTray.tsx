import { Hint } from "../shell/Hint";
import { Button } from "@/components/ui/button";
import { XIcon } from "lucide-react";
import { useImageUrl } from "../../hooks/useImageUrl";
import type { AssetRef } from "../../protocol/types";
import { FileCardView } from "./FileChip";
import { fileIcon } from "../files/files";

/** Media types the core reads for a thumbnail, as every webview the app runs in draws them. */
const THUMBNAIL_TYPES = ["image/png", "image/jpeg", "image/gif", "image/webp"];

/** The files attached to the message being written, each with a button that removes it. */
export function AttachmentTray({
  projectId,
  attachments,
  onRemove,
}: {
  projectId: string;
  attachments: AssetRef[];
  onRemove: (asset: AssetRef) => void;
}) {
  if (attachments.length === 0) return null;
  return (
    <ul aria-label="Attachments" className="flex gap-2 overflow-x-auto px-3 pt-3">
      {attachments.map((asset) => (
        <li key={asset.id} className="shrink-0">
          <FileCardView
            icon={fileIcon(asset.media_type, asset.name)}
            leading={
              THUMBNAIL_TYPES.includes(asset.media_type) ? (
                <Thumbnail projectId={projectId} asset={asset} />
              ) : undefined
            }
            name={asset.name}
            sizeBytes={asset.size_bytes}
            trailing={<RemoveButton asset={asset} onRemove={onRemove} />}
          />
        </li>
      ))}
    </ul>
  );
}

function Thumbnail({ projectId, asset }: { projectId: string; asset: AssetRef }) {
  const { url } = useImageUrl(projectId, asset.id, asset.media_type);
  return (
    <span className="size-9 shrink-0 overflow-hidden rounded-md bg-muted">
      {url && <img src={url} alt="" className="size-full object-cover" />}
    </span>
  );
}

function RemoveButton({
  asset,
  onRemove,
}: {
  asset: AssetRef;
  onRemove: (asset: AssetRef) => void;
}) {
  return (
    <Hint label={`Remove ${asset.name}`}>
      <Button
        variant="ghost"
        size="icon-xs"
        aria-label={`Remove ${asset.name}`}
        onClick={() => onRemove(asset)}
      >
        <XIcon aria-hidden />
      </Button>
    </Hint>
  );
}
