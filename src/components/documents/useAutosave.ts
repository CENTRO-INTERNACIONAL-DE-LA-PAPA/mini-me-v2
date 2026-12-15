import { EditorView } from "@codemirror/view";
import { useCallback, useRef, useState, type RefObject } from "react";
import { api, errorMessage } from "../../api";
import type { Uuid } from "../../protocol/types";
import { savedAnchors } from "./anchors";

/** How long typing must pause before a document is saved. */
const SAVE_DELAY_MS = 1000;

export function useAutosave(
  view: RefObject<EditorView | null>,
  projectId: Uuid,
  assetId: Uuid,
  setError: (error: string | null) => void,
) {
  const [editedAt, setEditedAt] = useState<number | null>(null);
  const pending = useRef<number | null>(null);

  /** Saves the source; resolves false when the save failed, which the view then reports. */
  const save = useCallback(async () => {
    if (pending.current !== null) {
      window.clearTimeout(pending.current);
      pending.current = null;
    }
    const editor = view.current;
    if (!editor || !editor.state.facet(EditorView.editable)) return true;
    try {
      const text = editor.state.doc.toString();
      await api.saveDocument(projectId, assetId, text, savedAnchors(editor.state));
      setEditedAt(Date.now());
      setError(null);
      return true;
    } catch (e) {
      setError(`Not saved: ${errorMessage(e)}`);
      return false;
    }
  }, [view, projectId, assetId, setError]);
  const saveRef = useRef(save);
  saveRef.current = save;

  const schedule = useCallback(() => {
    if (pending.current !== null) window.clearTimeout(pending.current);
    pending.current = window.setTimeout(() => void saveRef.current(), SAVE_DELAY_MS);
  }, []);

  const flush = useCallback(() => {
    if (pending.current !== null) void saveRef.current();
  }, []);

  return { editedAt, setEditedAt, save, schedule, flush };
}
