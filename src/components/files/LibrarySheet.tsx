import { Empty, EmptyDescription } from "@/components/ui/empty";
import { FileTextIcon } from "lucide-react";
import { useState } from "react";
import { errorMessage } from "../../api";
import { count } from "../../lib/format";
import type { LibraryDocument, Uuid } from "../../protocol/types";
import { ReferenceChip } from "../chat/ReferenceChip";
import { useOpenFile } from "../documents/openDocument";
import { LibraryDocumentMeta } from "../interactive/library-documents";
import { doiUrl, openLink, webUrl } from "../interactive/links";
import { ErrorText } from "../shell/ErrorText";
import { Hint } from "../shell/Hint";
import { SearchInput } from "../shell/SearchInput";
import { ToolSheet } from "../shell/Sheet";

interface Props {
  projectId: Uuid;
  documents: LibraryDocument[] | null;
  error: string | null;
  onClose: () => void;
}

function matchesFilter(doc: LibraryDocument, needle: string): boolean {
  if (!needle) return true;
  return (
    doc.title.toLowerCase().includes(needle) ||
    doc.summary.toLowerCase().includes(needle) ||
    doc.asset_name.toLowerCase().includes(needle) ||
    doc.tags.some((tag) => tag.toLowerCase().includes(needle))
  );
}

/** Right-hand Tool sheet listing the Project's indexed PDFs directly from SQLite (zero LLM calls). */
export function LibrarySheet({ projectId, documents, error, onClose }: Props) {
  const [query, setQuery] = useState("");
  const [openError, setOpenError] = useState<string | null>(null);
  const openFile = useOpenFile(projectId, {
    onError: (e) => setOpenError(errorMessage(e)),
  });

  const needle = query.trim().toLowerCase();
  const shown = documents ? documents.filter((doc) => matchesFilter(doc, needle)) : [];
  const meta = documents ? count(documents.length, "indexed PDF") : undefined;
  const shownError = error ?? openError;

  return (
    <ToolSheet title="PDF library" meta={meta} onClose={onClose}>
      <SearchInput
        label="Filter PDF library"
        placeholder="Filter by title, summary or tag"
        value={query}
        onChange={setQuery}
        className="mb-4 w-full"
      />
      {shownError && <ErrorText className="mb-3">{shownError}</ErrorText>}
      {documents && documents.length === 0 && (
        <Empty>
          <EmptyDescription>
            No PDFs indexed yet. Ask PDF Librarian to index a PDF in a Conversation.
          </EmptyDescription>
        </Empty>
      )}
      {documents && documents.length > 0 && shown.length === 0 && (
        <Empty>
          <EmptyDescription>No indexed PDFs match.</EmptyDescription>
        </Empty>
      )}
      {shown.length > 0 && (
        <ul className="flex flex-col">
          {shown.map((doc) => {
            const url = webUrl(doc.source_url) ?? doiUrl(doc.doi);
            return (
              <li
                key={doc.id}
                className="flex flex-col gap-1 border-t border-border py-3 first:border-t-0 first:pt-0"
              >
                {url ? (
                  <Hint label={url}>
                    <button
                      type="button"
                      className="cursor-pointer text-left text-ui font-medium text-foreground underline-offset-2 hover:underline"
                      onClick={() => openLink(url)}
                    >
                      {doc.title}
                    </button>
                  </Hint>
                ) : (
                  <p className="text-ui font-medium text-foreground">{doc.title}</p>
                )}
                <LibraryDocumentMeta pageCount={doc.page_count} doi={doc.doi} tags={doc.tags} />
                {doc.summary && <p className="line-clamp-3 text-meta text-ink-2">{doc.summary}</p>}
                <div className="pt-1">
                  <ReferenceChip
                    icon={FileTextIcon}
                    title={`Open ${doc.asset_name}`}
                    onOpen={() => {
                      setOpenError(null);
                      openFile(doc.asset_id, false);
                    }}
                  >
                    <span className="truncate">{doc.asset_name}</span>
                  </ReferenceChip>
                </div>
              </li>
            );
          })}
        </ul>
      )}
    </ToolSheet>
  );
}
