import { Hint } from "../shell/Hint";
import { Avatar, AvatarFallback } from "@/components/ui/avatar";
import { Badge } from "@/components/ui/badge";
import { Empty, EmptyDescription } from "@/components/ui/empty";
import { Button } from "@/components/ui/button";
import {
  Table,
  TableBody,
  TableCell,
  TableHead,
  TableHeader,
  TableRow,
} from "@/components/ui/table";
import { Tabs, TabsList, TabsTrigger } from "@/components/ui/tabs";
import { LibraryIcon, UploadIcon } from "lucide-react";
import { useCallback, useEffect, useRef, useState } from "react";
import { useTakenNames } from "./TakenNames";
import { DOTS_HOVER } from "../shell/ItemMenu";
import { useOpenFile } from "../documents/openDocument";
import { FileMenu } from "./FileMenu";
import { LibrarySheet } from "./LibrarySheet";
import { VersionsSheet } from "./VersionsSheet";
import { api, errorMessage } from "../../api";
import { useFeatureFlags } from "../../hooks/useFeatureFlags";
import { useUserProfile } from "../../hooks/useUserProfile";
import { initials } from "../../lib/names";
import type { FileEntry, LibraryDocument, ProjectSummary, Uuid } from "../../protocol/types";
import { fileIcon, fileKind, isDocument } from "./files";
import { count, formatRelative, formatSize } from "../../lib/format";
import { FileMark } from "./FileMark";
import { surfaceStyle } from "../minime/miniMeColors";
import { MiniMeAvatar } from "../minime/MiniMeAvatar";
import { openLink, webUrl } from "../interactive/links";
import { MainSheet, SheetPage } from "../shell/Sheet";
import { useMiniMes } from "../../hooks/useMiniMes";
import { ErrorText } from "../shell/ErrorText";
import { SearchInput } from "../shell/SearchInput";

type Tab = "all" | "data" | "document" | "image" | "script" | "outputs";

const TABS: { id: Tab; name: string }[] = [
  { id: "all", name: "All files" },
  { id: "data", name: "Data" },
  { id: "document", name: "Documents" },
  { id: "image", name: "Images" },
  { id: "script", name: "Scripts" },
  { id: "outputs", name: "Mini-Me outputs" },
];

interface Props {
  project: ProjectSummary;
  onOpenConversation: (id: string) => void;
  /** Opens a `.qmd` document in the document view. */
  onOpenDocument: (assetId: string) => void;
  /** Called after files were added, so counts elsewhere can refresh. */
  onChanged: () => void;
}

/** The Project's files: every Asset, who added it, and the Conversations that use it. */
export function FilesView({ project, onOpenConversation, onOpenDocument, onChanged }: Props) {
  const { flags } = useFeatureFlags();
  const pdfLibrarian = flags.some((flag) => flag.id === "pdf-librarian" && flag.on);
  const [entries, setEntries] = useState<FileEntry[]>([]);
  const [versionLimit, setVersionLimit] = useState<number | null>(null);
  const [tab, setTab] = useState<Tab>("all");
  const [query, setQuery] = useState("");
  const [versionsAssetId, setVersionsAssetId] = useState<Uuid | null>(null);
  const [libraryOpen, setLibraryOpen] = useState(false);
  const [libraryDocuments, setLibraryDocuments] = useState<LibraryDocument[] | null>(null);
  const [libraryError, setLibraryError] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const open = useOpenFile(project.id, {
    openDocument: onOpenDocument,
    onError: (e) => setError(errorMessage(e)),
  });

  const refresh = useCallback(async () => {
    try {
      const [listed, settings] = await Promise.all([
        api.listProjectFiles(project.id),
        api.getFilesSettings(),
      ]);
      setEntries(listed);
      setVersionLimit(settings.version_limit);
      setVersionsAssetId((open) => (open && listed.some((f) => f.id === open) ? open : null));
    } catch (e) {
      setError(errorMessage(e));
    }
    if (pdfLibrarian) {
      try {
        const docs = await api.listLibraryDocuments(project.id);
        setLibraryDocuments(docs);
        setLibraryError(null);
      } catch (e) {
        setLibraryError(errorMessage(e));
      }
    } else {
      setLibraryDocuments(null);
      setLibraryError(null);
    }
  }, [project.id, pdfLibrarian]);

  useEffect(() => {
    void refresh();
    const onFocus = () => void refresh();
    window.addEventListener("focus", onFocus);
    return () => window.removeEventListener("focus", onFocus);
  }, [refresh]);

  const uploadButton = useRef<HTMLButtonElement>(null);
  const takenNames = useTakenNames({
    projectId: project.id,
    anchor: uploadButton,
    onAnswered: (_, asset) => {
      if (asset) void filesAdded();
    },
    onError: setError,
  });

  async function filesAdded() {
    await refresh();
    onChanged();
  }

  async function upload() {
    try {
      const imported = await api.importAssets(project.id);
      if (imported.assets.length > 0) await filesAdded();
      takenNames.ask(imported.taken);
    } catch (e) {
      setError(errorMessage(e));
    }
  }

  const needle = query.trim().toLowerCase();
  const shown = entries.filter(
    (entry) =>
      (tab === "all" ||
        (tab === "outputs"
          ? entry.source === "generated"
          : fileKind(entry.media_type, entry.name) === tab)) &&
      (!needle || entry.name.toLowerCase().includes(needle)),
  );
  const total = entries.reduce((sum, entry) => sum + entry.size_bytes, 0);
  const dueFiles = entries.filter((entry) => entry.version_limit_due);

  const handleFilesChanged = () => {
    void refresh();
    onChanged();
  };

  const openVersions = (assetId: Uuid) => {
    setLibraryOpen(false);
    setVersionsAssetId(assetId);
  };

  const toggleLibrary = () => {
    setLibraryOpen((open) => {
      if (!open) setVersionsAssetId(null);
      return !open;
    });
  };

  return (
    <>
      <MainSheet>
        <div className="flex min-h-0 flex-1 flex-col overflow-y-auto">
          <SheetPage
            title="Files"
            description={`${count(entries.length, "file")} (${formatSize(total)})`}
            notice={
              dueFiles.length > 0 &&
              versionLimit !== null && (
                <span className="inline-flex items-baseline gap-3">
                  <span>
                    {count(dueFiles.length, "file")} {dueFiles.length === 1 ? "has" : "have"}{" "}
                    reached {count(versionLimit, "version")}
                  </span>
                  <Button variant="link" onClick={() => openVersions(dueFiles[0].id)}>
                    Review
                  </Button>
                </span>
              )
            }
            actions={
              <>
                {pdfLibrarian && (
                  <Button variant="secondary" aria-pressed={libraryOpen} onClick={toggleLibrary}>
                    <LibraryIcon />
                    {libraryDocuments && libraryDocuments.length > 0
                      ? `PDF library (${libraryDocuments.length})`
                      : "PDF library"}
                  </Button>
                )}
                <Button ref={uploadButton} onClick={upload}>
                  <UploadIcon />
                  Upload
                </Button>
                {takenNames.question}
              </>
            }
          >
            <div className="flex flex-wrap items-center justify-between gap-4">
              <Tabs value={tab} onValueChange={(value) => setTab(value as Tab)}>
                <TabsList aria-label="Show">
                  {TABS.map((t) => (
                    <TabsTrigger key={t.id} value={t.id}>
                      {t.name}
                    </TabsTrigger>
                  ))}
                </TabsList>
              </Tabs>
              <SearchInput label="Search files" value={query} onChange={setQuery} />
            </div>

            {error && <ErrorText>{error}</ErrorText>}

            <div>
              <Table>
                <TableHeader>
                  <TableRow>
                    <TableHead>Name</TableHead>
                    <TableHead>Added by</TableHead>
                    <TableHead>Used in</TableHead>
                    <TableHead>Added</TableHead>
                    <TableHead className="text-right">Size</TableHead>
                    <TableHead className="w-10" />
                  </TableRow>
                </TableHeader>
                <TableBody>
                  {shown.map((entry) => (
                    <FileRow
                      key={entry.id}
                      projectId={project.id}
                      entry={entry}
                      onOpen={() => open(entry.id, isDocument(entry.name))}
                      onVersions={() => openVersions(entry.id)}
                      onChanged={handleFilesChanged}
                      onOpenConversation={onOpenConversation}
                    />
                  ))}
                  {shown.length === 0 && (
                    <TableRow>
                      <TableCell colSpan={6}>
                        <Empty>
                          <EmptyDescription>
                            {entries.length === 0
                              ? "No files yet. Upload one, or attach it to a message."
                              : "No files match."}
                          </EmptyDescription>
                        </Empty>
                      </TableCell>
                    </TableRow>
                  )}
                </TableBody>
              </Table>
            </div>
          </SheetPage>
        </div>
      </MainSheet>
      {versionsAssetId && (
        <VersionsSheet
          projectId={project.id}
          assetId={versionsAssetId}
          onChanged={handleFilesChanged}
          onClose={() => setVersionsAssetId(null)}
        />
      )}
      {pdfLibrarian && libraryOpen && (
        <LibrarySheet
          projectId={project.id}
          documents={libraryDocuments}
          error={libraryError}
          onClose={() => setLibraryOpen(false)}
        />
      )}
    </>
  );
}

function FileRow({
  projectId,
  entry,
  onOpen,
  onVersions,
  onChanged,
  onOpenConversation,
}: {
  entry: FileEntry;
  projectId: string;
  onOpen: () => void;
  onVersions: () => void;
  onChanged: () => void;
  onOpenConversation: (id: string) => void;
}) {
  const miniMes = useMiniMes();
  const name = useUserProfile()?.name;
  const Icon = fileIcon(entry.media_type, entry.name);
  const by = entry.added_by;
  const miniMe = by?.kind === "mini_me" ? miniMes.find((m) => m.id === by.id) : undefined;

  return (
    <TableRow className="cursor-pointer" onClick={onOpen}>
      <TableCell className="max-w-80">
        <span className="flex items-center gap-2">
          <FileMark miniMe={miniMe} icon={Icon} />
          <span className="truncate font-medium">{entry.name}</span>
          {entry.version_count > 1 && (
            <Hint label={count(entry.version_count, "version")}>
              <Badge
                variant="outline"
                className="shrink-0 cursor-pointer tabular-nums"
                aria-label={`${count(entry.version_count, "version")} of ${entry.name}`}
                render={
                  <button
                    type="button"
                    onClick={(e) => {
                      e.stopPropagation();
                      onVersions();
                    }}
                  />
                }
              >
                V{entry.current_version}
              </Badge>
            </Hint>
          )}
        </span>
      </TableCell>
      <TableCell>
        {entry.origin?.kind === "dataverse" ? (
          <Hint label={entry.origin.title}>
            <Button
              variant="link"
              className="max-w-full"
              onClick={(e) => {
                e.stopPropagation();
                const url = webUrl(entry.origin?.url);
                if (url) openLink(url);
              }}
            >
              <span className="truncate">From Dataverse</span>
            </Button>
          </Hint>
        ) : by?.kind === "user" ? (
          <span className="flex items-center gap-2">
            {name && (
              <Avatar size="sm">
                <AvatarFallback>{initials(name)}</AvatarFallback>
              </Avatar>
            )}
            You
          </span>
        ) : by?.kind === "mini_me" ? (
          <span
            style={surfaceStyle(miniMe?.colors)}
            className="flex items-center gap-2 text-(--mm-ink,var(--foreground))"
          >
            <MiniMeAvatar miniMe={miniMe} size={16} />
            {miniMe?.name ?? "Mini-Me"}
          </span>
        ) : (
          <span className="text-muted-foreground">—</span>
        )}
      </TableCell>
      <TableCell>
        {entry.used_in.length === 0 ? (
          <span className="text-muted-foreground">—</span>
        ) : entry.used_in.length === 1 ? (
          <Button
            variant="link"
            className="max-w-full"
            onClick={(e) => {
              e.stopPropagation();
              onOpenConversation(entry.used_in[0].id);
            }}
          >
            <span className="truncate">{entry.used_in[0].title}</span>
          </Button>
        ) : (
          <Hint label={entry.used_in.map((c) => c.title).join(", ")}>
            <span>{entry.used_in.length} conversations</span>
          </Hint>
        )}
      </TableCell>
      <TableCell className="text-muted-foreground">{formatRelative(entry.created_at)}</TableCell>
      <TableCell className="text-right text-muted-foreground">
        {formatSize(entry.size_bytes)}
      </TableCell>
      <TableCell className="text-right">
        <FileMenu
          projectId={projectId}
          file={entry}
          className={DOTS_HOVER}
          onOpen={onOpen}
          onVersions={onVersions}
          onChanged={onChanged}
        />
      </TableCell>
    </TableRow>
  );
}
