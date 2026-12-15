import {
  createContext,
  useContext,
  useEffect,
  useMemo,
  useState,
  type ReactNode,
} from "react";
import { api } from "../../api";
import type { StaleFileRead, Uuid } from "../../protocol/types";

type StaleReadMap = ReadonlyMap<Uuid, StaleFileRead>;
type StaleReadsByMessage = ReadonlyMap<Uuid, StaleReadMap>;

const EMPTY_READS: StaleReadMap = new Map();
const EMPTY_BY_MESSAGE: StaleReadsByMessage = new Map();

interface StaleFileReadsValue {
  byMessage: StaleReadsByMessage;
  openVersion: (assetId: Uuid, versionId: Uuid) => void;
}

interface ReplyFileReadsValue {
  reads: StaleReadMap;
  openVersion?: (assetId: Uuid, versionId: Uuid) => void;
}

const StaleFileReadsContext = createContext<StaleFileReadsValue | null>(null);
const ReplyFileReadsContext = createContext<ReplyFileReadsValue | null>(null);

function indexStaleReads(rows: StaleFileRead[]): StaleReadsByMessage {
  if (rows.length === 0) return EMPTY_BY_MESSAGE;
  const byMessage = new Map<Uuid, Map<Uuid, StaleFileRead>>();
  for (const row of rows) {
    let forMessage = byMessage.get(row.message_id);
    if (!forMessage) {
      forMessage = new Map();
      byMessage.set(row.message_id, forMessage);
    }
    forMessage.set(row.asset_id, row);
  }
  return byMessage;
}

function sameStaleReads(a: StaleReadsByMessage, b: StaleReadsByMessage): boolean {
  if (a.size !== b.size) return false;
  for (const [messageId, readsA] of a) {
    const readsB = b.get(messageId);
    if (!readsB || readsA.size !== readsB.size) return false;
    for (const [assetId, readA] of readsA) {
      const readB = readsB.get(assetId);
      if (
        !readB ||
        readA.version_id !== readB.version_id ||
        readA.version_number !== readB.version_number ||
        readA.asset_name !== readB.asset_name
      ) {
        return false;
      }
    }
  }
  return true;
}

/** Tracks which files each reply in a Conversation read at an earlier version, refreshing on
 * `refreshKey` changes and window focus without clearing between refreshes of the same
 * Conversation. */
export function StaleFileReadsProvider({
  projectId,
  conversationId,
  refreshKey,
  onOpenVersion,
  children,
}: {
  projectId: Uuid;
  conversationId: Uuid;
  refreshKey: unknown;
  onOpenVersion: (assetId: Uuid, versionId: Uuid) => void;
  children: ReactNode;
}) {
  const [byMessage, setByMessage] = useState<StaleReadsByMessage>(EMPTY_BY_MESSAGE);

  useEffect(() => {
    setByMessage(EMPTY_BY_MESSAGE);
  }, [projectId, conversationId]);

  useEffect(() => {
    let active = true;
    let requestId = 0;
    const load = () => {
      const id = ++requestId;
      api
        .conversationFileVersions(projectId, conversationId)
        .then((rows) => {
          if (!active || id !== requestId) return;
          const next = indexStaleReads(rows);
          setByMessage((current) => (sameStaleReads(current, next) ? current : next));
        })
        .catch(() => {});
    };
    load();
    window.addEventListener("focus", load);
    return () => {
      active = false;
      window.removeEventListener("focus", load);
    };
  }, [projectId, conversationId, refreshKey]);

  const value = useMemo(
    () => ({ byMessage, openVersion: onOpenVersion }),
    [byMessage, onOpenVersion],
  );
  return (
    <StaleFileReadsContext.Provider value={value}>{children}</StaleFileReadsContext.Provider>
  );
}

/** Provides one reply's stale file reads through context so chips and components inside memoised
 * Markdown pick them up directly. */
export function ReplyFileReadsProvider({
  messageId,
  children,
}: {
  messageId: Uuid;
  children: ReactNode;
}) {
  const context = useContext(StaleFileReadsContext);
  const reads = context?.byMessage.get(messageId) ?? EMPTY_READS;
  const openVersion = context?.openVersion;
  const value = useMemo(() => ({ reads, openVersion }), [reads, openVersion]);
  return (
    <ReplyFileReadsContext.Provider value={value}>{children}</ReplyFileReadsContext.Provider>
  );
}

/** The stale file reads recorded against `messageId`, keyed by Asset ID. */
export function useReplyStaleReads(messageId: Uuid): StaleReadMap {
  return useContext(StaleFileReadsContext)?.byMessage.get(messageId) ?? EMPTY_READS;
}

/** The stale read for `assetId` within the enclosing reply, and a callback opening its Versions
 * sheet with that version marked, or null when current or outside a reply. */
export function useStaleFileRead(
  assetId: Uuid | null | undefined,
): { read: StaleFileRead; openVersions: () => void } | null {
  const context = useContext(ReplyFileReadsContext);
  const read = assetId ? context?.reads.get(assetId) : undefined;
  const openVersion = context?.openVersion;
  return useMemo(
    () =>
      read && openVersion
        ? { read, openVersions: () => openVersion(read.asset_id, read.version_id) }
        : null,
    [read, openVersion],
  );
}
