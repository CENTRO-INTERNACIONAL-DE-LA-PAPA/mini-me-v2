import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { MetaParts } from "@/components/ui/meta-parts";
import { cn } from "@/lib/utils";
import { ChevronDownIcon, ChevronRightIcon, FileTextIcon } from "lucide-react";
import { useState } from "react";
import { count } from "../../lib/format";
import { ReferenceChip } from "../chat/ReferenceChip";
import { useOpenFile } from "../documents/openDocument";
import { doiUrl, webUrl } from "./links";
import { ResultCard } from "./ResultCard";
import type { RendererProps, Renderers } from "./types";

/** A document in `library-documents` version 1 preview. */
interface LibraryPreviewDocument {
  id: string;
  title: string;
  summary: string;
  tags: string[];
  asset_id: string;
  asset_name: string;
  page_count?: number | null;
  doi?: string | null;
  source_url?: string | null;
  reason?: string | null;
}

interface LibraryDocumentsPreview {
  action: "index" | "search" | "list";
  total_count: number;
  query?: string | null;
  documents: LibraryPreviewDocument[];
}

/** How many documents show before "Show all documents". */
const SHOWN_DOCUMENTS = 5;

/** Summaries longer than this show a toggle when displayed directly without a search reason. */
const SUMMARY_TOGGLE_CHARS = 220;

export function LibraryDocumentMeta({
  pageCount,
  doi,
  tags,
}: {
  pageCount?: number | null;
  doi?: string | null;
  tags?: string[];
}) {
  const details = [pageCount ? count(pageCount, "page") : null, doi ? `DOI ${doi}` : null].filter(
    Boolean,
  );
  const tagList = tags ?? [];
  if (details.length === 0 && tagList.length === 0) return null;
  return (
    <div className="flex flex-wrap items-center gap-x-2 gap-y-1 text-meta text-muted-foreground">
      {details.length > 0 && (
        <span className="tabular-nums">
          <MetaParts parts={details} />
        </span>
      )}
      {tagList.map((tag) => (
        <Badge key={tag} variant="secondary">
          {tag}
        </Badge>
      ))}
    </div>
  );
}

function headerParts(
  action: LibraryDocumentsPreview["action"],
  shownCount: number,
  totalCount: number,
): string[] {
  const inLibrary = `${totalCount} in library`;
  if (action === "search") return [count(shownCount, "match", "matches"), inLibrary];
  if (action === "index") return [`${shownCount} indexed`, inLibrary];
  return shownCount < totalCount ? [`Showing ${shownCount}`, inLibrary] : [inLibrary];
}

function LibraryDocumentCard({
  doc,
  projectId,
  onOpenFile,
}: {
  doc: LibraryPreviewDocument;
  projectId?: string;
  onOpenFile: (assetId: string) => void;
}) {
  const [summaryOpen, setSummaryOpen] = useState(false);
  const url = webUrl(doc.source_url) ?? doiUrl(doc.doi);
  const reason = doc.reason?.trim() || null;
  const summary = doc.summary?.trim() || "";
  const canToggleSummary = Boolean(
    summary && (reason !== null || summary.length > SUMMARY_TOGGLE_CHARS),
  );
  const byline =
    doc.page_count || doc.doi || (doc.tags && doc.tags.length > 0) ? (
      <LibraryDocumentMeta pageCount={doc.page_count} doi={doc.doi} tags={doc.tags} />
    ) : undefined;
  const Chevron = summaryOpen ? ChevronDownIcon : ChevronRightIcon;

  return (
    <ResultCard title={doc.title} url={url} byline={byline} description={reason}>
      {!reason && summary && (
        <p className={cn("text-meta text-ink-2", !summaryOpen && "line-clamp-3")}>{summary}</p>
      )}
      {(doc.asset_name || canToggleSummary) && (
        <div className="mt-1 flex flex-wrap items-center gap-2">
          {doc.asset_name && (
            <ReferenceChip
              icon={FileTextIcon}
              title={projectId && doc.asset_id ? `Open ${doc.asset_name}` : undefined}
              onOpen={projectId && doc.asset_id ? () => onOpenFile(doc.asset_id) : undefined}
            >
              <span className="truncate">{doc.asset_name}</span>
            </ReferenceChip>
          )}
          {canToggleSummary && (
            <Button
              variant="ghost"
              size="xs"
              aria-expanded={summaryOpen}
              onClick={() => setSummaryOpen(!summaryOpen)}
            >
              <Chevron />
              {summaryOpen ? "Hide summary" : "Show summary"}
            </Button>
          )}
        </div>
      )}
      {reason && summaryOpen && summary && <p className="pt-1 text-meta text-ink-2">{summary}</p>}
    </ResultCard>
  );
}

function LibraryDocuments({ preview, projectId }: RendererProps) {
  const data = (preview ?? {}) as Partial<LibraryDocumentsPreview>;
  const documents = Array.isArray(data.documents) ? data.documents : [];
  const totalCount = typeof data.total_count === "number" ? data.total_count : documents.length;
  const action = data.action ?? "list";
  const [all, setAll] = useState(false);
  const openFile = useOpenFile(projectId);
  const shown = all ? documents : documents.slice(0, SHOWN_DOCUMENTS);

  return (
    <section aria-label="PDF library documents" className="flex flex-col gap-2">
      <p className="text-meta text-muted-foreground tabular-nums">
        <MetaParts parts={headerParts(action, documents.length, totalCount)} />
      </p>
      {shown.map((doc, index) => (
        <LibraryDocumentCard
          key={doc.id || index}
          doc={doc}
          projectId={projectId}
          onOpenFile={(assetId) => openFile(assetId, false)}
        />
      ))}
      {documents.length > SHOWN_DOCUMENTS && (
        <Button variant="secondary" className="self-start" onClick={() => setAll(!all)}>
          {all ? "Show fewer" : `Show all documents (${documents.length})`}
        </Button>
      )}
    </section>
  );
}

export const renderers: Renderers = {
  1: LibraryDocuments,
};
