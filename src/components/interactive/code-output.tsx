import { ComponentCard } from "./ComponentCard";
import { Button } from "@/components/ui/button";
import { useState } from "react";
import { api, errorMessage } from "../../api";
import { CODE_BLOCK } from "../chat/Markdown";
import { ReferenceChip } from "../chat/ReferenceChip";
import { useOpenFile } from "../documents/openDocument";
import { isDocument } from "../files/files";
import { ErrorText } from "../shell/ErrorText";
import type { RendererProps, Renderers } from "./catalogue";

interface CodeOutputData {
  printed?: string;
  error?: { type?: string; message?: string; traceback?: string } | null;
  saved?: { asset_id?: string; name?: string }[];
  dropped?: { name?: string; reason?: string }[];
}

function CodeOutput({ preview, sourceAssetId, projectId }: RendererProps) {
  const {
    printed,
    error,
    saved = [],
    dropped = [],
  } = (preview ?? {}) as CodeOutputData;
  const openFile = useOpenFile(projectId);
  const [openError, setOpenError] = useState<string | null>(null);

  async function openFullOutput() {
    if (!projectId || !sourceAssetId) return;
    try {
      await api.openAsset(projectId, sourceAssetId);
    } catch (e) {
      setOpenError(errorMessage(e));
    }
  }

  return (
    <ComponentCard
      title="Output"
      footer={
        projectId &&
        sourceAssetId && (
          <Button
            variant="link"
            onClick={openFullOutput}
            className="text-meta font-medium text-ink-2"
          >
            Open the full output
          </Button>
        )
      }
    >
      <div className="grid gap-3 px-4 py-3">
        {printed ? (
          <pre className={`max-h-96 ${CODE_BLOCK}`}>{printed}</pre>
        ) : (
          !error && (
            <p className="text-meta text-muted-foreground">
              The code printed nothing.
            </p>
          )
        )}
        {error && (
          <>
            <ErrorText>
              {error.type}: {error.message}
            </ErrorText>
            {error.traceback && (
              <pre className={`max-h-96 ${CODE_BLOCK}`}>{error.traceback}</pre>
            )}
          </>
        )}
        {saved.length > 0 && (
          <div className="flex flex-wrap gap-2">
            {saved.map((file) => (
              <ReferenceChip
                key={file.asset_id}
                title="Open file"
                onOpen={() =>
                  file.asset_id &&
                  openFile(file.asset_id, !!file.name && isDocument(file.name))
                }
              >
                #{file.name}
              </ReferenceChip>
            ))}
          </div>
        )}
        {dropped.length > 0 && (
          <p className="text-meta text-muted-foreground">
            Not saved:{" "}
            {dropped.map((file) => `${file.name} (${file.reason})`).join(", ")}
          </p>
        )}
        {openError && <ErrorText>{openError}</ErrorText>}
      </div>
    </ComponentCard>
  );
}

export const renderers: Renderers = { 1: CodeOutput };
