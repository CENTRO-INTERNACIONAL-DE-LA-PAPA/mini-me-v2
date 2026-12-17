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
  // Edited since the last load or versioned save, so closing records a version even after a
  // typing save.
  const dirty = useRef(false);
  const closed = useRef(false);

  /** Saves the source, recording a version when `recordVersion` is true; resolves false when the
   * save failed, which the view then reports. */
  const save = useCallback(
    async (recordVersion = false) => {
      if (pending.current !== null) {
        window.clearTimeout(pending.current);
        pending.current = null;
      }
      const editor = view.current;
      if (!editor || !editor.state.facet(EditorView.editable)) return true;
      const text = editor.state.doc.toString();
      const anchors = savedAnchors(editor.state);
      try {
        await api.saveDocument(projectId, assetId, text, anchors, recordVersion);
        if (recordVersion && (!view.current || view.current.state.doc.toString() === text)) {
          dirty.current = false;
        }
        setEditedAt(Date.now());
        setError(null);
        return true;
      } catch (e) {
        setError(`Not saved: ${errorMessage(e)}`);
        return false;
      }
    },
    [view, projectId, assetId, setError],
  );
  const saveRef = useRef(save);
  saveRef.current = save;

  const schedule = useCallback(() => {
    dirty.current = true;
    if (pending.current !== null) window.clearTimeout(pending.current);
    pending.current = window.setTimeout(() => void saveRef.current(), SAVE_DELAY_MS);
  }, []);

  const reset = useCallback(() => {
    if (pending.current !== null) {
      window.clearTimeout(pending.current);
      pending.current = null;
    }
    dirty.current = false;
  }, []);

  const markVersioned = useCallback(
    (savedText: string) => {
      if (view.current?.state.doc.toString() === savedText) dirty.current = false;
    },
    [view],
  );

  const saveIfDirty = useCallback(async () => {
    if (!dirty.current && pending.current === null) return true;
    return save(true);
  }, [save]);

  /** Resolves false when the document should stay open, because its save failed. */
  const saveOnClose = useCallback(async () => {
    if (closed.current) return false;
    closed.current = true;
    const saved = await saveIfDirty();
    if (!saved) closed.current = false;
    return saved;
  }, [saveIfDirty]);

  const flush = useCallback(() => {
    // `saveRef` reads editor state synchronously before its first await, so running before
    // `editor.destroy()` is safe.
    if (!closed.current && (pending.current !== null || dirty.current)) {
      void saveRef.current(true);
    }
  }, []);

  return {
    editedAt,
    setEditedAt,
    save,
    schedule,
    flush,
    reset,
    markVersioned,
    saveIfDirty,
    saveOnClose,
  };
}
