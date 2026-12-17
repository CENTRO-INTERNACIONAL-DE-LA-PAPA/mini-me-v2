import { Button } from "@/components/ui/button";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
import { ChevronDownIcon } from "lucide-react";
import { useState } from "react";
import { api, errorMessage } from "../../api";
import { useDeveloperMode } from "../../hooks/useDeveloperMode";
import { hexColor, pngOf } from "../../lib/canvas";
import type { MiniMeAvatar } from "../../protocol/types";
import { ErrorText } from "../shell/ErrorText";
import type { AvatarColor } from "./palette";
import { avatarSvg } from "./parts";

const DOWNLOAD_SIZE = 1024;

interface Props {
  avatar: MiniMeAvatar;
  color: AvatarColor | null;
  fileName: string;
}

export function DownloadAvatarMenu({ avatar, color, fileName }: Props) {
  const developer = useDeveloperMode();
  const [error, setError] = useState<string | null>(null);
  if (!developer) return null;

  const svg = () =>
    avatarSvg(
      avatar,
      color && { solid: hexColor(color.solid), ink: hexColor(color.ink) },
      DOWNLOAD_SIZE,
    );

  const download = async (format: "png" | "svg") => {
    setError(null);
    try {
      const file =
        format === "svg"
          ? new Blob([svg()])
          : await pngOf(`data:image/svg+xml,${encodeURIComponent(svg())}`);
      await api.saveFileAs(`${fileName}.${format}`, file);
    } catch (e) {
      setError(errorMessage(e));
    }
  };

  return (
    <>
      <DropdownMenu>
        <DropdownMenuTrigger render={<Button variant="secondary" />}>
          Download avatar
          <ChevronDownIcon />
        </DropdownMenuTrigger>
        <DropdownMenuContent>
          <DropdownMenuItem onClick={() => void download("png")}>PNG</DropdownMenuItem>
          <DropdownMenuItem onClick={() => void download("svg")}>SVG</DropdownMenuItem>
        </DropdownMenuContent>
      </DropdownMenu>
      {error && <ErrorText>{error}</ErrorText>}
    </>
  );
}
