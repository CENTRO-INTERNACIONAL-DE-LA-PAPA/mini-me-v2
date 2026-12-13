import { Hint } from "../shell/Hint";
import { Button } from "@/components/ui/button";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
import { ImageIcon } from "lucide-react";
import { useState } from "react";
import { api } from "../../api";
import type { AssetRef, Uuid } from "../../protocol/types";

const IMAGE_TYPES = ["image/png", "image/jpeg", "image/gif", "image/svg+xml"];

export function InsertImage({
  projectId,
  disabled,
  onPick,
}: {
  projectId: Uuid;
  disabled?: boolean;
  onPick: (name: string) => void;
}) {
  const [images, setImages] = useState<AssetRef[] | null>(null);
  return (
    <DropdownMenu
      onOpenChange={(open) => {
        if (!open) return;
        api
          .listAssets(projectId, "")
          .then((assets) => setImages(assets.filter((a) => IMAGE_TYPES.includes(a.media_type))))
          .catch(() => setImages([]));
      }}
    >
      <Hint label="Insert image">
        <DropdownMenuTrigger
          render={
            <Button
              variant="ghost"
              size="icon-sm"
              aria-label="Insert image"
              disabled={disabled}
              className="text-ink-2"
            />
          }
        >
          <ImageIcon />
        </DropdownMenuTrigger>
      </Hint>
      <DropdownMenuContent className="w-64" finalFocus={false}>
        {images?.map((image) => (
          <DropdownMenuItem key={image.id} onClick={() => onPick(image.name)}>
            <span className="truncate">{image.name}</span>
          </DropdownMenuItem>
        ))}
        {images?.length === 0 && (
          <p className="px-2.5 py-2 text-ui text-muted-foreground">No images in Files yet.</p>
        )}
      </DropdownMenuContent>
    </DropdownMenu>
  );
}
