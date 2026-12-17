import { ComponentCard } from "./ComponentCard";
import { useOpenFile } from "../documents/openDocument";
import { useImageUrl } from "../../hooks/useImageUrl";
import { ErrorText } from "../shell/ErrorText";
import { ItemMenu, type MenuAction } from "../shell/ItemMenu";
import { api, errorMessage } from "../../api";
import { pngOf } from "../../lib/canvas";
import type { RendererProps, Renderers } from "./types";
import { FeatureButton } from "./featuring";
import { useHeaderNotice } from "./HeaderNotice";

interface ImageData {
  name?: string;
  media_type?: string;
}

function ImageView({ preview, sourceAssetId, componentId, projectId }: RendererProps) {
  const { name, media_type = "" } = (preview ?? {}) as ImageData;
  const label = name || "Image";
  const { url, failed } = useImageUrl(projectId, sourceAssetId ?? undefined, media_type);
  const openFile = useOpenFile(projectId);
  const notice = useHeaderNotice();

  const actions: MenuAction[] = [];
  if (projectId && sourceAssetId) {
    actions.push(
      { label: "Open", onSelect: () => openFile(sourceAssetId, false) },
      {
        label: "Show in folder",
        onSelect: () => api.revealAsset(projectId, sourceAssetId),
      },
    );
  }
  if (url) {
    actions.push({
      label: "Copy image",
      onSelect: async () => {
        try {
          const png = await pngOf(url);
          await navigator.clipboard.write([new ClipboardItem({ "image/png": png })]);
          notice.tell("Copied");
        } catch (e) {
          notice.tell(errorMessage(e));
        }
      },
    });
  }

  return (
    <ComponentCard
      render={<section />}
      aria-label={label}
      title={label}
      actions={
        <>
          {notice.shown}
          <FeatureButton componentId={componentId} />
          {actions.length > 0 && <ItemMenu name={label} actions={actions} />}
        </>
      }
    >
      <div className="px-4 py-3">
        {failed ? (
          <ErrorText>I couldn't show this image.</ErrorText>
        ) : (
          url && (
            <button
              type="button"
              className="block max-w-full cursor-zoom-in"
              aria-label={`Open ${label}`}
              onClick={() => sourceAssetId && openFile(sourceAssetId, false)}
            >
              <img src={url} alt={label} className="max-w-full" />
            </button>
          )
        )}
      </div>
    </ComponentCard>
  );
}

export const renderers: Renderers = { 1: ImageView };
