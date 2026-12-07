import { useEffect, useState } from "react";
import { api } from "../api";

export function useImageUrl(
  projectId: string | undefined,
  assetId: string | undefined,
  mediaType: string,
) {
  const [url, setUrl] = useState<string | null>(null);
  const [failed, setFailed] = useState(false);

  useEffect(() => {
    if (!projectId || !assetId) return;
    let active = true;
    let created: string | null = null;
    api
      .readImageAsset(projectId, assetId)
      .then((bytes) => {
        if (!active) return;
        created = URL.createObjectURL(new Blob([bytes], { type: mediaType }));
        setUrl(created);
      })
      .catch(() => active && setFailed(true));
    return () => {
      active = false;
      if (created) URL.revokeObjectURL(created);
    };
  }, [projectId, assetId, mediaType]);

  return { url, failed };
}
