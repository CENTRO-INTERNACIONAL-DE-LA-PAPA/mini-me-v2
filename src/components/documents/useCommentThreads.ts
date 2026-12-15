import { EditorView } from "@codemirror/view";
import { useEffect, useEffectEvent, useRef, useState, type RefObject } from "react";
import { api, errorMessage } from "../../api";
import type { CommentThread, Uuid } from "../../protocol/types";
import { setThreadPlacements, threadPlacements, type Placement } from "./anchors";

export function useCommentThreads(
  view: RefObject<EditorView | null>,
  projectId: Uuid,
  assetId: Uuid,
  save: () => Promise<boolean>,
  setError: (error: string | null) => void,
) {
  const [showComments, setShowComments] = useState(false);
  const [threads, setThreads] = useState<CommentThread[]>([]);
  const [placements, setPlacementsShown] = useState<ReadonlyMap<Uuid, Placement>>(new Map());
  const [selected, setSelected] = useState<Uuid | null>(null);

  // A thread left before its first comment was never used, so it goes.
  const previous = useRef<Uuid | null>(null);
  const dropIfUnused = useEffectEvent((left: Uuid | null) => {
    const thread = threads.find((t) => t.conversation_id === left);
    if (left && left !== selected && thread?.comments === 0) void remove(left);
  });
  useEffect(() => {
    const left = previous.current;
    previous.current = selected;
    dropIfUnused(left);
  }, [selected]);

  const place = (next: Map<Uuid, Placement>) =>
    view.current?.dispatch({ effects: setThreadPlacements.of(next) });

  async function comment() {
    const editor = view.current;
    if (!editor || editor.state.selection.main.empty) return;
    const { from, to } = editor.state.selection.main;
    // Saved first, so the stored text matches the offsets the thread is created with.
    if (!(await save())) return;
    try {
      const thread = await api.createThread(
        projectId,
        assetId,
        from,
        to,
        editor.state.sliceDoc(from, to),
      );
      setThreads((current) => [...current, thread]);
      const placed = new Map(editor.state.field(threadPlacements));
      place(placed.set(thread.conversation_id, { from, to }));
      setSelected(thread.conversation_id);
      setShowComments(true);
    } catch (e) {
      setError(errorMessage(e));
    }
  }

  async function resolve(id: Uuid, resolved: boolean) {
    try {
      await api.setThreadResolved(projectId, id, resolved);
      setThreads((current) =>
        current.map((t) => (t.conversation_id === id ? { ...t, resolved } : t)),
      );
    } catch (e) {
      setError(errorMessage(e));
    }
  }

  async function remove(id: Uuid) {
    try {
      await api.deleteThread(projectId, id);
      setThreads((current) => current.filter((t) => t.conversation_id !== id));
      const rest = new Map(view.current?.state.field(threadPlacements));
      rest.delete(id);
      place(rest);
    } catch (e) {
      setError(errorMessage(e));
    }
  }

  /** Selects a thread's card, bringing its passage into view when it has one. */
  function selectThread(id: Uuid) {
    setSelected(id);
    const placement = placements.get(id);
    if (placement) {
      view.current?.dispatch({
        effects: EditorView.scrollIntoView(placement.from, { y: "center" }),
      });
    }
  }

  /** Hides the comments sheet, which leaves the selected thread. */
  function hideComments() {
    setSelected(null);
    setShowComments(false);
  }

  async function refreshThreads() {
    try {
      setThreads(await api.listThreads(projectId, assetId));
    } catch (e) {
      setError(errorMessage(e));
    }
  }

  return {
    threads,
    setThreads,
    placements,
    setPlacementsShown,
    selected,
    setSelected,
    showComments,
    setShowComments,
    comment,
    resolve,
    remove,
    selectThread,
    hideComments,
    refreshThreads,
  };
}
